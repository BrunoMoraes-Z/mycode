# Fork: build e empacotamento do desktop Windows (OpenCode Rune) e do Rune Web

Guia para o workflow `.github/workflows/isolated-release.yml`. Tudo abaixo roda com `packages/desktop`
como diretório de trabalho (regra do `AGENTS.md`: nunca `--manifest-path`). Complementa
`.opencode/fork/release.md` (CLI TS, `SHA256SUMS`) e `.opencode/fork/isolation.md`.

## 1. O que o código do fork espera

| Peça | Comportamento no fork | Arquivo |
|---|---|---|
| Updater do app | `GitHubReleasesFeed::latest_download("BrunoMoraes-Z", "mycode")`: baixa `https://github.com/BrunoMoraes-Z/mycode/releases/latest/download/latest.json` (CDN, sem rate limit e sem token). Sem `opencode.ai/update` nem `anoma.ly`. | `features/updater/src/config.rs` |
| Assinatura | As builds do fork **não são assinadas**. Para esse feed, `WindowsPublisherPolicy::Disabled`: a integridade vem do HTTPS do GitHub mais o `sha256` + `size` de cada target do `latest.json`. Com a policy desligada o `rune-update` também trata a instalação como "owned" (atualiza in-place). | `features/updater/src/config.rs` |
| Canal | `OPENCODE_RUNE_BUILD_CHANNEL=stable` vira o feed channel `stable`. Qualquer outro canal vira `dev`, e o `latest.json` do fork só publica `stable`. | `features/updater/src/config.rs` |
| Desligar | `OPENCODE_DISABLE_AUTOUPDATE=1` (ou `true`) desliga o updater, como antes. Em build **debug**, `OPENCODE_RUNE_UPDATE_FEED=<url>` aponta para outro `latest.json` no mesmo formato (`StaticJsonFeed`). | `features/updater/src/config.rs` |
| What's New | `CHANGELOG_URL = ""`: nunca busca changelog. Depois de um update a versão só é marcada como vista. | `plugins/updater/whatsnew.js`, `plugins/updater/init.js` |
| Browser engine / Office engine | Sem índice padrão (`RELEASE_SOURCE = ""` em todos os canais). Os painéis de navegador e de preview Office mostram "engine não publicado" e **não fazem request**. Para reativá-los, veja a seção 6. | `crates/browser-pane/src/source.rs`, `features/office/src/engine/source.rs` |
| "View usage" (`/usage`) | Desabilitado (`enabled: false`): só mostra limites do OpenCode Console. | `plugins/usage/init.js` |
| Uso de assinaturas | Meters de GitHub Copilot e ChatGPT no cabeçalho do grupo do provider no seletor de modelos e um popover na linha do provider em Settings → Providers. A fonte é `GET /api/experimental/usage/limits` (`subscriptions`) do server TS embutido. | `crates/opencode-ui/src/subscription_meter.rs`, `crates/opencode-pickers/src/dialog.rs`, `apps/desktop/src/session/composer/pickers/subscriptions.rs`, `features/settings/src/pages/go_usage.rs` |

## 2. Toolchains

Runner do desktop: `windows-2025` (x64). O arm64 é cross-build no mesmo runner.

- **Rust**: `rustup toolchain install`, rodado em `packages/desktop`, instala a versão do `rust-toolchain.toml` (hoje `1.99.1`, com `clippy` e `rustfmt`).
  - x64: o target host `x86_64-pc-windows-msvc` já vem.
  - arm64 (opcional): `rustup target add aarch64-pc-windows-msvc`. O `package.ps1 -Arch arm64` faz cross-build e pula o smoke `--version`.
- **MSVC Build Tools + Windows SDK**: já vêm no `windows-2025`.
- **Bun ou Node ≥ 18** no PATH: o `package.ps1` chama `scripts/fetch-cli.mjs` para copiar o CLI.
- **pwsh** (PowerShell 7) e **bash** (Git Bash, que já vem no runner): `set-crate-version.sh` é sh.
- **`tar.exe` do Windows** (`%SystemRoot%\System32\tar.exe`, bsdtar com zstd): gera o `.tar.zst`. Já vem no Windows Server 2025.
- Primeiro build release: cerca de 25-45 min (o crate é grande; use `Swatinem/rust-cache` ou equivalente com `workspaces: packages/desktop`).

Rune Web (bundle embutido no CLI): runner `ubuntu-24.04`, como no upstream.

- `rustup toolchain install` + `rustup target add wasm32-unknown-unknown`.
- `wasm-bindgen-cli` **na versão exata do `Cargo.lock`**:
  `v=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p'); cargo install wasm-bindgen-cli --version "$v" --locked --force`.
- Node (já vem no runner) ou Bun, para os passos `scripts/web-*.mjs`.
- `wasm-opt` (Binaryen) é opcional. Em Linux x86_64 ele é baixado automaticamente para `~/.cache/binaryen`.
- **pwsh**: já vem no `ubuntu-24.04`.

## 3. Job `build-web` (Rune Web)

```yaml
build-web:
  runs-on: ubuntu-24.04
  steps:
    - uses: actions/checkout@v4
    - name: Rust + wasm
      working-directory: packages/desktop
      run: |
        rustup toolchain install
        rustup target add wasm32-unknown-unknown
        v=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
        cargo install wasm-bindgen-cli --version "$v" --locked --force
    - name: Build Rune Web
      working-directory: packages/desktop
      shell: pwsh
      env: { CARGO_INCREMENTAL: "0" }
      run: scripts/web.ps1 -NoServe -Out "$env:RUNNER_TEMP/web"
    - uses: actions/upload-artifact@v4
      with: { name: web, path: "${{ runner.temp }}/web", if-no-files-found: error }
```

- Saída: a pasta `-Out`, com `index.html`, `boot.js`, `app.js`, `app_bg.wasm` e os demais assets. O build do CLI (`packages/cli`) consome essa pasta via `OPENCODE_WEB_DIR=<pasta>`.
- `OPENCODE_WEB_FAST=1` deixa o build mais rápido e o bundle maior. Para release, não defina.
- O Rune Web também roda o updater? Não: `features/updater` é `cfg(not(wasm32))`. O bundle web não contata nada além do server que o serve.

## 4. Job `build-desktop` (Windows)

Depende do job que produz o CLI TS do fork (`opencode-win32-x64.exe`; ver `release.md`). Esse CLI **é o server
embutido** no desktop: `fetch-cli.mjs` copia o binário para `opencode-cli.exe` e grava `opencode-cli.version`. Sem
`OPENCODE_RUNE_CLI_BIN`, o script baixaria `@opencode/cli-windows-x64-baseline` do **npm**, que é o CLI do
upstream, sem as mudanças do fork. Nunca use `OPENCODE_RUNE_BUNDLE_CLI=0` no release: o app ficaria sem server.

```yaml
build-desktop:
  needs: [build-cli]            # o job que gera release/opencode-win32-x64.exe
  runs-on: windows-2025
  defaults: { run: { working-directory: packages/desktop } }
  steps:
    - uses: actions/checkout@v4
    - uses: oven-sh/setup-bun@v2   # ou actions/setup-node; o fetch-cli.mjs só precisa de um dos dois
      with: { bun-version-file: package.json }
    - uses: actions/download-artifact@v4
      with: { name: release-cli, path: "${{ runner.temp }}/cli" }
    - name: Rust
      shell: bash
      run: rustup toolchain install
    - name: Stamp version
      shell: bash
      run: apps/desktop/scripts/set-crate-version.sh "$PWD" "${GITHUB_REF_NAME#v}"
    - name: Package
      shell: pwsh
      run: |
        $env:OPENCODE_RUNE_VERSION = $env:GITHUB_REF_NAME.TrimStart('v')
        $env:OPENCODE_RUNE_BUILD_CHANNEL = 'stable'
        $env:OPENCODE_RUNE_CLI_BIN = "$env:RUNNER_TEMP/cli/opencode-win32-x64.exe"
        apps/installer/scripts/package.ps1 -Out "$env:RUNNER_TEMP/raw" -Arch x64 -NoPgo
```

Notas:
- `set-crate-version.sh` só altera `apps/desktop/Cargo.toml` e `Cargo.lock` no runner (nunca commitar). Sem ele, o smoke do `package.ps1` falha: `opencode-desktop --version` precisa responder exatamente `opencode-rune <V> (stable)`.
- `-NoPgo`: o perfil `apps/desktop/pgo/x86_64-pc-windows-msvc.profdata` é do upstream e fica "stale" com o código do fork. O `release.ps1` recusa um perfil stale fora do CI de release do upstream. A alternativa é `-StaleProfileOk`, mas `-NoPgo` é o caminho previsível.
- O `package.ps1` copia `LICENSE` e `THIRD_PARTY_NOTICES.md` de `packages/desktop/` (já versionados), o ícone de notificação e os locales (`i18n/`).
- Não defina `OPENCODE_BROWSER_ENGINE_*` / `OPENCODE_OFFICE_ENGINE_*`. Sem índice próprio, os engines ficam desligados (seção 6).
- O `package.ps1` gera em `-Out`:
  - `OpenCode-Rune-<V>-windows-x64.tar.zst`: pasta de instalação (`opencode-desktop.exe` thin + `opencode-desktop.dll` + `opencode-cli.exe` + `opencode-cli.version` + `i18n/` + licenças). É o payload do updater.
  - `OpenCode-Rune-<V>-windows-x64.zip`: mesma pasta em zip (fallback do updater).
  - `OpenCode-Rune-<V>-windows-x64-setup.exe`: instalador per-user, com o `.tar.zst` embutido.
- arm64: repetir com `rustup target add aarch64-pc-windows-msvc`, `-Arch arm64` e `OPENCODE_RUNE_CLI_BIN` apontando para `opencode-win32-arm64.exe`.

### 4.1 Nomes dos assets no release

Renomear (os nomes não importam para o updater, só as URLs do `latest.json`):

| Saída do `package.ps1` | Asset do release |
|---|---|
| `OpenCode-Rune-<V>-windows-x64.tar.zst` | `opencode-desktop-windows-x64.tar.zst` |
| `OpenCode-Rune-<V>-windows-x64.zip` | `opencode-desktop-windows-x64.zip` |
| `OpenCode-Rune-<V>-windows-x64-setup.exe` | `opencode-desktop-windows-x64-setup.exe` |
| (arm64, opcional) | `opencode-desktop-windows-arm64.{tar.zst,zip}`, `opencode-desktop-windows-arm64-setup.exe` |

Nenhum desses nomes coincide com `opencode-win32-<arch>.exe` (o asset que o updater do CLI TS baixa).

### 4.2 `latest.json` (asset obrigatório do release)

Formato `schema: 1` do `rune-update` (`rune-update/src/feed/static_json.rs::parse_schema_v1`, rev `c906ec6a`):

```json
{
  "schema": 1,
  "app": "opencode",
  "artifact": "desktop",
  "channel": "stable",
  "sequence": 1734787200,
  "release": {
    "version": "2.6.8",
    "notes": "https://github.com/BrunoMoraes-Z/mycode/releases/tag/v2.6.8",
    "targets": {
      "windows-x64-zst":   { "url": "https://github.com/BrunoMoraes-Z/mycode/releases/download/v2.6.8/opencode-desktop-windows-x64.tar.zst", "sha256": "<hex>", "size": 123 },
      "windows-x64":       { "url": "https://github.com/BrunoMoraes-Z/mycode/releases/download/v2.6.8/opencode-desktop-windows-x64.zip",     "sha256": "<hex>", "size": 123 },
      "windows-x64-setup": { "url": "https://github.com/BrunoMoraes-Z/mycode/releases/download/v2.6.8/opencode-desktop-windows-x64-setup.exe", "sha256": "<hex>", "size": 123 }
    }
  }
}
```

Regras, validadas contra o código do `rune-update`:
- `schema` (=1), `app`, `artifact`, `channel` e `sequence` (inteiro u64) são obrigatórios. O feed não confere `app`/`artifact`, mas mantenha os valores acima. `sequence` pode ser `date +%s` ou `GITHUB_RUN_NUMBER`.
- `release.version` sem `v`. O app só aceita uma versão **semver maior** que a própria (`VersionPolicy::SemverNewer`).
- Cada target precisa de `url` (https absoluto; URL relativa também funciona, mas resolve contra `releases/latest/download/`), `sha256` (hex minúsculo de 64 chars) e `size` (> 0, em bytes).
- O updater do Windows tenta os targets nesta ordem: `windows-x64-zst`, depois `windows-x64` (`features/updater/src/windows.rs`). O formato vem do sufixo `-zst` ou da extensão (`.tar.zst` / `.zip`). `windows-x64-setup` não é baixado pelo updater; fica para download manual. No arm64, as chaves equivalentes são `windows-arm64-zst`, `windows-arm64` e `windows-arm64-setup`.
- `rollout_percent` (0-100) e `required` (bool) são opcionais. Sem `rollout_percent`, vale 100.
- `notes` é texto ou URL, mostrado na oferta de update.

Gerar (bash, no job `publish`, depois de baixar os artifacts em `release/`):

```bash
V="${GITHUB_REF_NAME#v}"; base="https://github.com/$GITHUB_REPOSITORY/releases/download/$GITHUB_REF_NAME"
t() { f="release/$2"; printf '"%s":{"url":"%s/%s","sha256":"%s","size":%s}' "$1" "$base" "$2" \
      "$(sha256sum "$f" | cut -d' ' -f1)" "$(stat -c %s "$f")"; }
{
  printf '{"schema":1,"app":"opencode","artifact":"desktop","channel":"stable","sequence":%s,' "$(date +%s)"
  printf '"release":{"version":"%s","notes":"https://github.com/%s/releases/tag/%s","targets":{' "$V" "$GITHUB_REPOSITORY" "$GITHUB_REF_NAME"
  t windows-x64-zst opencode-desktop-windows-x64.tar.zst; printf ','
  t windows-x64 opencode-desktop-windows-x64.zip; printf ','
  t windows-x64-setup opencode-desktop-windows-x64-setup.exe
  printf '}}}\n'
} > release/latest.json
jq . release/latest.json >/dev/null   # valida o JSON
```

### 4.3 Publicação

- O `latest.json` tem de estar no release marcado **Latest**: `gh release create` sem `--prerelease` e sem `--draft`. O feed lê `releases/latest/download/latest.json`.
- O repositório precisa ser **público**: o feed `latest_download` não manda token. Num repo privado, o check falha com 404 e o app fica sem oferta de update; nada quebra.
- O `SHA256SUMS` do `release.md` (`sha256sum *`) pode incluir os assets do desktop e o `latest.json`. Ele não interfere.
- Sem `latest.json` no release Latest: nenhuma oferta (o 404 é tratado como erro de check e o app segue normalmente).

## 5. Verificação manual

1. Instalar `opencode-desktop-windows-x64-setup.exe` de um release `v2.6.7` (o SmartScreen avisa: o binário não é assinado).
2. Publicar `v2.6.8` com `latest.json`. Em Settings → About → "Check for updates", ou após o check automático (delay inicial padrão do `rune-update`), o app oferece 2.6.8, baixa o `.tar.zst`, confere tamanho e SHA-256 e reinicia em 2.6.8.
3. `OPENCODE_DISABLE_AUTOUPDATE=1`: o updater fica desligado.
4. Com um proxy de saída: zero conexões a `*.opencode.ai` e `anoma.ly` ao abrir o app, ao abrir o painel de navegador ou um preview Office, e depois de um update (What's New).

## 6. Browser engine e Office engine (decisão)

O upstream baixa esses sidecars de `opencode.ai/update/api/latest/{browser-engine,office-engine}/opencode`, com
trust `publisher:Anomaly Innovations, Inc` no Windows. Opções avaliadas:

- (a) **Escolhida: sem índice padrão.** O build do fork não contata servidores OpenCode, e o resto do app funciona. Só o painel de navegador embutido e o preview de documentos Office ficam indisponíveis, com o estado "engine não publicado", sem travar.
- (b) Apontar para os engines do upstream: viola o isolamento e falharia de qualquer forma, porque são assinados pela Anomaly e o trust de publisher exige isso.
- (c) Publicar engines próprios: possível sem mudar código, mas caro no CI. É preciso buildar `apps/browser-engine` (CEF, workspace próprio, `scripts` em `apps/browser-engine/scripts`) e/ou `apps/office-engine`, publicar um índice JSON no formato "legacy" (`{ "release": { "version": "<cef>-<ENGINE_REVISION>", "targets": { "windows-x64": { "url", "size", "sha256" } } } }`) e buildar o desktop com:
  - `OPENCODE_BROWSER_ENGINE_SOURCE=<url https do índice>` e `OPENCODE_BROWSER_ENGINE_TRUST=sha256:<hex do archive>` (o hash precisa ser conhecido **antes** do build do desktop, então o engine é buildado antes no mesmo workflow; ver `.github/workflows/_build-engines.yml` e `_build-desktop.yml` linhas ~170-176 do upstream);
  - para o Office, `OPENCODE_OFFICE_ENGINE_SOURCE` e `OPENCODE_OFFICE_ENGINE_TRUST=sha256:<hex>`.

  Isso fica como pendência opcional.

## 7. Pendências conhecidas

- **Identidade do produto**: o setup do fork instala como `ai.opencode.desktop` / publisher "OpenCode" (`crates/win-install/src/product.rs`), a mesma identidade do desktop oficial. Instalar os dois na mesma máquina faz um sobrescrever o outro. Mudar isso exige editar `win-install` (ids, pastas, registro) e não foi feito.
- **Sem assinatura**: o SmartScreen avisa no setup. A autenticidade do update depende do HTTPS do GitHub e do SHA-256 do `latest.json`. O `rune-update` suporta manifesto assinado (Ed25519, `SignatureMode`), mas a chave e a assinatura no CI não foram implementadas.
- **Plugin SSH** (`plugins/ssh/command.js`): ao conectar um host remoto, a pedido do usuário, baixa `@opencode/cli-<target>` do npm (CLI do upstream). Não é automático, mas também não é o CLI do fork.
