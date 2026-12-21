# Fork `isolated`: release, updater, instalador e versões

Especificação das mudanças do fork na área de **release / updater / instalador / versionamento**, para:
(1) reaplicar sobre o TypeScript novo do upstream (`dev` = 9605bd3eac, 2.6.6) e
(2) portar para as partes Rust (`packages/cli-rs`, `packages/desktop`; `packages/ai-rs` não é afetado).

Refs usadas: `isolated-backup` (fork antes do merge), base `45b5bd4694`, `dev` (upstream novo).
Tudo foi lido via objetos git; nada no working tree foi alterado além deste arquivo.

---

## 0. Visão geral (TL;DR)

| Tema | Fork (isolated-backup) | Upstream `dev` | Ação |
|---|---|---|---|
| Updater do CLI TS | Novo método `github`: consulta `api.github.com/repos/BrunoMoraes-Z/mycode/releases`, baixa asset `opencode-<platform>-<arch>[.exe]`, troca o executável (rename `.old`/`.new`). `curl` também passa a usar GitHub. | `packages/cli/src/services/updater.ts` continua existindo, bem parecido, mas ganhou Volta/mise (`installedOwner`), prefixo npm (`npmPrefix`) e checagem pós-instalação. Ainda consulta `opencode.ai/update` e usa o instalador `opencode.ai/v2/install`. | **Reaplicar** sobre o arquivo novo (detalhes na §3.1). Restringir a detecção de `github` para não pegar `opencode-cli.exe` (desktop) nem o `opencode.exe` que vem dentro do pacote do cli-rs. |
| Teste do updater | `packages/cli/test/updater-install.test.ts` adaptado | Mesmo arquivo existe (com testes novos de Volta/mise/prefixo) | Reaplicar os testes do fork. |
| Workflow de release | `.github/workflows/isolated-release.yml`: tag `vX.Y.Z` → build Windows x64/arm64 do CLI TS no Ubuntu → GitHub Release com `SHA256SUMS` | O workflow continua sendo exclusivo do fork. O build do CLI agora **embute o bundle Rune Web** (`OPENCODE_WEB_DIR` ou `--skip-web-ui`). | **Atualizar** o workflow (§3.3). Se quiser, adicionar jobs para `opencode-native` (cli-rs) e para o desktop Rust (§4). |
| Instalador | `install-isolated.ps1` (raiz) | não existe | Manter igual. Opcional: suportar também `opencode-native`. |
| README | Seção "Installation (isolated build)" | README do upstream mudou pouco nessa seção | Reaplicar (conflito trivial). |
| gui-plugins updater / whats-new | Sem check de update e sem changelog (`OPENCODE_ISOLATED`) — vem do commit 751fcbab34 | `packages/gui-plugins` **foi apagado**. Os equivalentes agora são `packages/desktop/features/updater` (Rust, feed `opencode.ai/update`) e `packages/desktop/plugins/updater/whatsnew.js` (`opencode.ai/changelog.json`) | **Portar para Rust/JS do desktop** (§4.2). |
| `services/update/package.json` | só bump de versão | ainda existe, versão 2.6.6 | Entra no bump geral. |
| `script/check-greys.ts` | removeu `services/site/src` dos ROOTS | ainda tem `services/site/src` | Rodar `bun script/check-greys.ts` no merge. Se passar, **descartar** a mudança do fork; se falhar, reaplicar. |
| Skill `sync-upstream` | `.opencode/skills/sync-upstream/SKILL.md` | não existe (só do fork) | Manter. Atualizar a lista de workflows a desativar (há workflows novos no upstream). |
| Versões | upstream + patch (2.3.1, 2.4.2, 2.4.3 sobre 2.3.0/2.4.1…) | 2.6.6 em 32 `package.json` + `bun.lock` | Bump para **2.6.7** em todos os `package.json` listados na §3.6. **Nenhum `Cargo.toml` deve ser bumpado** (as versões Rust são passadas por variável de ambiente no CI). |

---

## 1. Commits da área: resumo e motivação

| Hash | Título | O que faz / motivação |
|---|---|---|
| **987312e8a5** | feat(cli): update from GitHub releases tagged vX.Y.Z | Sem esta mudança, o build isolado não se atualizava (a isolação anterior, 751fcbab34, colocava `if (true) return undefined` em `inspect()`). Agora o CLI consulta as GitHub Releases do próprio fork, que tem um release por tag semver `vX.Y.Z`. Adiciona o método `github` e redireciona `curl` para ele. Cria `.github/workflows/isolated-release.yml` com build multiplataforma e adapta `packages/cli/test/updater-install.test.ts`. |
| **f99ef5f900** | chore: build isolated releases for Windows only | Reduz a matriz do workflow para `windows-x64` e `windows-arm64` (assets `opencode-win32-x64.exe` e `opencode-win32-arm64.exe`). |
| **2299e82eb6** | chore: add Windows installer for isolated releases | Novo `install-isolated.ps1` (uso: `irm …/install-isolated.ps1 \| iex`). |
| **0ffc579a4b** | docs: document isolated install and updates | O README troca as instruções de instalação do upstream pelas do fork e documenta updates e como publicar. |
| **2f385e9d5e** | chore: build desktop installers in isolated release | Adicionava jobs `build-desktop` (Electron NSIS sem assinatura, x64/arm64) e `publish` com artifacts. Também adicionou à skill sync-upstream o trecho "desativar workflows do upstream no fork". |
| **7a28e023db** | chore: drop desktop installers from isolated release | Reverte o workflow para o formato de job único (só o CLI). **O trecho da skill permanece.** Na soma, 2f385e9d5e + 7a28e023db = só a mudança na skill. |
| **73d16b7def** | chore: skip services/site in grey scale check | `script/check-greys.ts`: `ROOTS` deixa de incluir `services/site/src`, porque o CSS do site do upstream estava fora da escala de cinzas e quebrava `bun run lint`. |
| **d6239d3e17** | docs: add sync-upstream skill | Skill que documenta o modelo de branches (`dev` = espelho do upstream, `isolated` = fork), o merge (nunca rebase) e a resolução de conflitos. |
| **4837fc4107** | chore: bump version to 2.3.1 | Bump de todos os `package.json` de workspace + `bun.lock` (33 arquivos). Inclui também um ajuste de teste fora da área (`packages/app/src/usage/machine.test.ts`, `subscriptions: []`). |
| **3be1e33c45** | chore: bump version to 2.4.2 | Idem (33 arquivos). |
| **9ae7d3b566** | chore: bump version to 2.4.3 | Idem (33 arquivos). Esta é a versão atual do `isolated-backup`. |

Relacionado, mas fora desta área: **751fcbab34** (chore: isolate build from OpenCode servers). Ele introduziu os bloqueios em `packages/gui-plugins/src/updater/platform.ts` e `whats-new.tsx` que aparecem no diff desta área, e o `if (true) return undefined` no updater, removido depois por 987312e8a5.

---

## 2. Comportamento exato implementado

### 2.1 `packages/cli/src/services/updater.ts` (estado final em `isolated-backup`)

**Constantes e schemas novos (topo do módulo):**

```ts
export const methods = ["github", "curl", "npm", "pnpm", "bun", "yarn", "vp", "brew", "winget"] as const
// Isolated build: releases come from this repository's GitHub Releases, one per semver tag (vX.Y.Z).
const releaseRepository = "BrunoMoraes-Z/mycode"
const releaseAsset = `opencode-${process.platform}-${process.arch}${process.platform === "win32" ? ".exe" : ""}`
const GitHubRelease = Schema.Struct({
  tag_name: Schema.String, draft: Schema.Boolean, prerelease: Schema.Boolean,
  assets: Schema.Array(Schema.Struct({ name: Schema.String, url: Schema.String, browser_download_url: Schema.String })),
})
const decodeGitHubReleases = Schema.decodeUnknownOption(Schema.Array(GitHubRelease))
const decodeBrewFormula = Schema.decodeUnknownOption(Schema.Struct({ versions: Schema.Struct({ stable: Schema.String }) }))
```

- `"github"` é o **primeiro** item de `methods`. Isso aparece no flag `--method` de `opencode upgrade` (`packages/cli/src/commands/commands.ts`: `Flag.Literals("method", Updater.methods)`).
- `installNames.github = "GitHub Releases"`.
- `githubHeaders(accept = "application/vnd.github+json")` → `{ Accept, "User-Agent": "opencode-isolated-updater", Authorization: Bearer <token>? }`, com token de `OPENCODE_UPDATE_GITHUB_TOKEN ?? GITHUB_TOKEN`. Isso permite repositório privado e evita o rate limit anônimo de 60 req/h.
- `compareVersions(a, b)`: usa `parseReleaseVersion` (de `updater-action.ts`). Compara o core numericamente, parte por parte; uma versão sem prerelease vence uma com prerelease; entre prereleases usa `localeCompare` com `numeric: true`. Retorna 0 se alguma das duas não for parseável.

**Detecção do método (`method()`):** ordem: `curl` (executável === `~/.opencode/bin/opencode[.exe]`), `brew`, `winget` e então, **novo**:

```ts
if (!installedPackage && !OPENCODE_LOCAL && path.basename(executable).toLowerCase().startsWith("opencode")) return "github"
```

Ou seja: qualquer executável standalone cujo nome comece com "opencode", fora de um pacote npm e fora do checkout de source.

**`removalCommand`:** `github` retorna `undefined` (o uninstall não roda comando de gerenciador de pacotes).

**`release(method)`** (consulta a versão mais recente):
- Homebrew Core (`installedFormula === "opencode"`) continua em `https://formulae.brew.sh/api/formula/opencode.json`, decodificado com `decodeBrewFormula`.
- Todos os outros métodos (npm/pnpm/bun/yarn/vp/brew-tap/github/curl) consultam `GET https://api.github.com/repos/BrunoMoraes-Z/mycode/releases?per_page=100` com `githubHeaders()` e timeout de 10s.
- Filtra `!draft && !prerelease && parseReleaseVersion(tag_name)`, ordena em ordem decrescente por `compareVersions` e pega o primeiro.
- Retorna `{ package, version: tag sem "v", asset }`, com `package = method==="brew" && installedFormula ? "anomalyco/tap/<formula>" : (installedPackage ?? "@opencode/cli")` e `asset` = o asset cujo `name === releaseAsset`.
- Erros (`UpgradeError`, título "Could not check for OpenCode updates", retry "Check your network, then run opencode upgrade again."):
  - HTTP não-ok → detalhe `The update service returned HTTP <status>.`
  - nenhum release válido → `No published release with a vX.Y.Z tag was found in BrunoMoraes-Z/mycode.`
  - Homebrew sem versão estável → `Homebrew returned no stable version.`
- `channel` (OPENCODE_CHANNEL) e `OPENCODE_ARTIFACT` deixam de ser usados aqui. A variável `channel` foi removida.

**`githubUpgrade(version)`** (instalação):
1. `GET https://api.github.com/repos/BrunoMoraes-Z/mycode/releases/tags/v<version>` (timeout de 300s).
2. Acha o asset com `name === releaseAsset`. Se não existir, falha com `Release v<version> has no <asset> asset.`
3. Baixa `asset.url` (a URL da **API**, com `Accept: application/octet-stream`, o que funciona em repositório privado com token) para um `ArrayBuffer`.
4. Grava `<exe>.new`, faz `chmod 755` fora do Windows, remove `<exe>.old` se existir, no Windows renomeia `<exe>` → `<exe>.old` e por fim renomeia `<exe>.new` → `<exe>`.
5. Erros: `UpgradeError` com título "Could not install the OpenCode update from GitHub", detalhe `GitHub returned HTTP <s> for <url>.` ou o erro original, e retry "Check your network, then run opencode upgrade again.".

**`upgrade(method, input)`:** se `method === "github" || method === "curl"`, adquire o flock `"cli-upgrade"` (timeout de 15 min) e roda `githubUpgrade`. Erros que não são `UpgradeError` são embrulhados ("…Fix the issue above, then run opencode upgrade again."). O caminho antigo do `curl` (Git Bash + `https://opencode.ai/v2/install`, função `installerBash`) foi **removido**. Os outros métodos ficaram inalterados.

**`inspect()`:** o `if (true as boolean) return undefined` da isolação foi removido, então a política de config volta a valer: `"update": "notify" | "auto" | "disable"` (ou `autoupdate` legado) em `config.json` / `opencode.json(c)` de `global.config`. `OPENCODE_DISABLE_AUTOUPDATE=1|true` e builds locais continuam pulando o check.

**Edge cases cobertos:**
- tags drafts, prereleases e não-semver (`nightly`) são ignoradas;
- `v2.10.0` > `v2.3.4` (comparação numérica), mas só conta se não for draft;
- no Windows, o `.exe` em uso não pode ser sobrescrito, mas pode ser renomeado, daí o `.old`, que é limpo no próximo update;
- `curl` (instalação via script oficial) também passa a atualizar via GitHub.

### 2.2 `packages/cli/test/updater-install.test.ts` (mudanças)

- No fixture, `fetch` mockado responde:
  - `/releases/tags/` → `{tag_name:"v2.3.4", …assets}`;
  - `https://api.github.com/asset` → `"new-binary"`;
  - o resto → uma lista com `v2.3.4`, `v2.10.0` (draft), `v2.3.3`, `v3.0.0-beta.1` (prerelease) e `nightly`.
- Teste novo **"the latest version is the highest published vX.Y.Z GitHub release tag"**: `latest("github")` → `"2.3.4"`, com uma única request para `releasesUrl`.
- Teste novo, para `github` e para `curl`: **"replaces the executable with the GitHub release asset"**. Verifica que nenhum comando é executado, as requests para `…/releases/tags/v2.3.4` e para o asset, que o conteúdo do executável vira `"new-binary"`, que `.new` não existe ao final e que `.old` existe só no win32.
- Testes de Homebrew: as requests esperadas passam a ser `releasesUrl` em vez de `opencode.ai/update/...`.
- Removidos: o teste do vp com pacote renomeado (`@opencode/cli-node`), os testes do instalador curl V2 (`success/download/install`) e "windows links the curl binary before the installer replaces it".

### 2.3 `.github/workflows/isolated-release.yml` (estado final)

- `on: push: tags: ["v*.*.*"]`, com `permissions: contents: write`.
- Job único `release` em `ubuntu-24.04`:
  1. `checkout` com `fetch-depth: 0`;
  2. exige que a tag esteja na branch `isolated` (`git merge-base --is-ancestor "$GITHUB_SHA" origin/isolated`), senão `::error::`;
  3. `oven-sh/setup-bun@v2` com `bun-version-file: package.json` e depois `bun install`;
  4. build com `OPENCODE_CHANNEL=latest`, `OPENCODE_VERSION=${GITHUB_REF_NAME#v}`, para os pares `windows-x64:win32-x64` e `windows-arm64:win32-arm64`: `OPENCODE_TARGET=$target bun run --cwd packages/cli build --outdir=dist-$target`, copiando `packages/cli/dist-$target/cli-$target/bin/opencode.exe` para `release/opencode-$asset.exe`;
  5. gera `release/SHA256SUMS`;
  6. `gh release create "$GITHUB_REF_NAME" release/* --title … --generate-notes --target "$GITHUB_SHA"`.
- Contrato com o updater: o nome do asset tem que ser `opencode-${process.platform}-${process.arch}.exe`.

### 2.4 `install-isolated.ps1`

- `$repo="BrunoMoraes-Z/mycode"`; arch: `ARM64` se `$env:PROCESSOR_ARCHITECTURE -eq "ARM64"`, senão `x64`. Asset: `opencode-win32-$arch.exe`.
- Destino: `%LOCALAPPDATA%\Programs\opencode\opencode.exe`.
- Lê `https://api.github.com/repos/$repo/releases/latest` (User-Agent `opencode-isolated-installer`). Se o asset não existir, falha com `throw "Release <tag> has no <asset> asset."`.
- Baixa `browser_download_url` para `$exe.new`; se `$exe` existe, remove `$exe.old` e move `$exe` → `$exe.old`; depois move `$exe.new` → `$exe`.
- Adiciona o diretório ao `Path` do **usuário** se ainda não estiver lá (mensagem "Added … Open a new terminal to use it."), atualiza `$env:Path` da sessão e imprime `Installed $(& $exe --version) at $exe`.

### 2.5 README.md

Troca "### Installation" e "### Desktop App (BETA)" por "### Installation (isolated build)". O conteúdo novo diz que o build é Windows-only, sem telemetria e sem servidores OpenCode (sem Zen/Go, sem Console), e traz:
- o comando `irm https://raw.githubusercontent.com/BrunoMoraes-Z/mycode/isolated/install-isolated.ps1 | iex`;
- o caminho de instalação;
- a dica para desinstalar `opencode-ai` do npm se ele estiver no PATH;
- a subseção "#### Updates": como o check funciona, `opencode upgrade`, `"update": "auto"` / `"disable"` e como publicar (`git tag vX.Y.Z && git push origin vX.Y.Z`).

### 2.6 gui-plugins (vindo de 751fcbab34, mostrado no diff da área)

- `packages/gui-plugins/src/updater/platform.ts`: `checkForUpdate` retorna `undefined` a menos que `OPENCODE_ISOLATED === "0"`.
- `packages/gui-plugins/src/updater/whats-new.tsx`: `loadWhatsNewHighlights` retorna `[]` (nunca busca `CHANGELOG_URL`).

### 2.7 `script/check-greys.ts`

`const ROOTS = ["packages/nav-menus/src", "packages/data/app/src"]` (sem `services/site/src`). O comentário diz que o fork "não distribui services/site", mas o diretório continua no fork.

### 2.8 Skill `sync-upstream` (`.opencode/skills/sync-upstream/SKILL.md`)

- Fluxo: preflight → sync do `dev` (`gh repo sync BrunoMoraes-Z/mycode --branch dev`, ou remote `upstream`, ou manual) → `git merge --ff-only origin/dev`.
- Em seguida, **desativa no GitHub** todos os workflows ativos exceto `.github/workflows/isolated-release.yml` (`gh workflow disable`) e cancela runs pendentes em `dev`.
- Depois: preview (`git log isolated..dev`), `git branch -f isolated-backup isolated`, `git merge --no-ff dev`, resolução de conflitos (lockfile: pegar o do upstream e rodar `bun install`; client gerado: regenerar), verificação (`bun install`, `bun run check`, testes por pacote) e push só com confirmação.

### 2.9 Versionamento

O fork usa a versão do upstream com patch próprio: o upstream 2.3.0 virou 2.3.1 no fork, e assim por diante. Os bumps alteram o campo `"version"` de **todos** os `package.json` de workspace e as entradas correspondentes em `bun.lock`. A tag `vX.Y.Z` correspondente é criada na branch `isolated` e dispara o workflow.

---

## 3. Mapeamento para o upstream TS novo (`dev`)

### 3.1 `packages/cli/src/services/updater.ts`: **existe e a mudança ainda se aplica**

Diferenças relevantes do `dev` em relação à base do fork:
- `installedOwner` (Volta: `tools/image/packages`; mise: `installs/npm-<name>`) e `managed()` / `managedError()` / `managedMessage()`, que chamam `release("npm")` e usam `data.package` e `data.version`;
- `npmPrefix`, `npmPrefixArgs`, `prefixNpm`, `npm`: os comandos npm usam `npm` (variável), não a string `"npm"`;
- `method()` retorna `undefined` se `!installedPackage || installedOwner`;
- `check()` trata `!detected && installedOwner`;
- depois do `upgrade`, verifica `package.json` instalado (`decodeManifestVersion`) para npm/bun/yarn;
- o teste do vp com pacote renomeado voltou a existir (`vp install -g --force` quando `packageName !== installedPackage`).

Como reaplicar (adaptações):
1. `methods`: prefixar `"github"`; `installNames.github = "GitHub Releases"`.
2. Adicionar `releaseRepository`, `releaseAsset`, `GitHubRelease`, `decodeGitHubReleases`, `decodeBrewFormula`, `githubHeaders` e `compareVersions` como no fork.
3. `method()`: inserir a checagem `github` **antes** de `if (!installedPackage || installedOwner) return`, mas **mais restrita** que no fork:
   - basename exatamente `opencode` / `opencode.exe` (não `startsWith`), porque no `dev` o desktop Rust instala o CLI como **`opencode-cli.exe`** e o updater do desktop é que deve cuidar dele;
   - **e** sem `opencode.version` nem `opencode-native[.exe]` na mesma pasta, porque o pacote do `opencode-native` (cli-rs) traz `opencode[.exe]` + `opencode.version` e quem atualiza é o `opencode-native upgrade` (`packages/cli-rs/crates/cli/src/commands/upgrade/install.rs`, `SERVER_VERSION = "opencode.version"`). Senão o TS trocaria o `opencode.exe` dentro do bundle e desalinharia `opencode.version`;
   - manter `!OPENCODE_LOCAL`.
4. `removalCommand`: incluir `method === "github"` no retorno `undefined`.
5. `release()`: trocar a URL `opencode.ai/update/api/...` pela da GitHub API, como no fork. Manter o Homebrew Core. **Remover** a variável `channel` (fica sem uso). `managed()` continua funcionando porque `release` devolve `package` (`installedPackage ?? "@opencode/cli"`).
6. `upgrade()`: inserir o branch `github || curl`, com flock e `githubUpgrade`, **antes** do cálculo de `packageName` (que chama `release`). Remover `installerBash` e o branch `curl` antigo. Atualizar o tipo `commands: Record<Exclude<Method, "github" | "bun" | "curl" | "brew" | "winget">, string[]>`. O comentário "curl runs two 5-minute commands" deixa de ser verdade e pode ser ajustado.
7. `retaining()`: hoje usa `method === "curl" ? executable === curlBinary : …`. Para `github` não é chamado (o fork usa rename). Não precisa de mudança.
8. Verificação pós-upgrade: o early return `installedPackage !== packageName || !(npm|bun|yarn)` não roda para `github` porque o branch retorna antes. OK.
9. `inspect()`: no `dev` não há `if (true) return` (a isolação era do fork). Se o merge reintroduzir 751fcbab34, **não** reintroduzir esse early return.
10. Strings de UI: "Could not check for OpenCode updates", "Could not install the OpenCode update from GitHub", "Release v<v> has no <asset> asset.", "No published release with a vX.Y.Z tag was found in BrunoMoraes-Z/mycode.", "Homebrew returned no stable version.", "GitHub returned HTTP <s> for <url>."
11. Ainda no `dev`, em `packages/cli/src/services/updater.ts`, a referência a `https://opencode.ai/v2/install` precisa sumir (é ela que o fork remove).

Outros consumidores do Updater no `dev` (sem mudança obrigatória): `packages/cli/src/commands/commands.ts` (flag `--method`), `commands/handlers/upgrade.ts`, `commands/handlers/uninstall.ts`, `commands/handlers/default.ts`, `framework/runtime.ts`, `index.ts`. Há também `packages/cli/src/services/update-preflight.tsx` (já existia na base): conferir que não faz fetch próprio a `opencode.ai`.

### 3.2 `packages/cli/test/updater-install.test.ts`: existe

- Reaplicar o fixture (`fetch` respondendo à GitHub API), os dois testes novos e a troca das URLs esperadas nos testes de Homebrew (hoje linhas ~483 e ~496 no `dev` ainda esperam `opencode.ai/update/api/local/cli/...`).
- Remover o teste do instalador curl V2 (linha ~385 do `dev`) e o teste Windows "links the curl binary…".
- O teste do vp com pacote renomeado: o fork o removeu porque com GitHub o `package` vem de `installedPackage ?? "@opencode/cli"` e não do servidor de update (que antes mandava `@opencode/cli-node`). Avaliar se faz sentido manter, simulando `installedPackage` diferente. Recomendação: remover, como no fork.
- Adicionar testes para a restrição nova: `opencode-cli.exe` → método `undefined`; `opencode.exe` com `opencode.version` ao lado → `undefined`.
- Também existe `packages/cli/src/services/updater.test.ts` (testes de `decodePolicy` / `action`): sem mudanças.
- Rodar a partir de `packages/cli`: `bun test test/updater-install.test.ts` (ver a skill `unit-tests`).

### 3.3 `.github/workflows/isolated-release.yml`: só existe no fork; **precisa mudar**

Diferenças no build do upstream novo (`release.yml`, job `build-cli`, e `packages/cli/script/build.ts`):
- `build.ts` chama `buildAppArchive(...)` (`packages/cli/script/app-assets.ts`), que **exige** o bundle Rune Web em `packages/desktop/target/web` ou em `OPENCODE_WEB_DIR` (arquivos `index.html`, `boot.js`, `app.js`, `app_bg.wasm`). A alternativa é passar `--skip-web-ui` (CLI headless, sem Web UI embutida). **Sem isso, o build atual do fork quebra.**
- O nome do alvo continua `OPENCODE_TARGET=windows-x64|windows-arm64|windows-x64-baseline`, com saída em `<outdir>/cli-<target>/bin/opencode.exe`. A cópia do fork continua válida.
- `build.ts` roda `bun install --os=* --cpu=* --libc=* @opentui/core… @opencode/pty…` a menos que receba `--skip-install`. Ele faz `rm` do `outdir` (ok com `--outdir=dist-$target`).
- O snapshot de modelos é embutido a partir do arquivo commitado (`OPENCODE_MODELS_SNAPSHOT` é opcional).
- Os helpers Windows (`rg.exe`, `opencode-pty.exe`) são baixados por `resolveRipgrep` / `resolveOpencodePty`. `OPENCODE_SIGNED_HELPERS_DIR` é opcional (no upstream eles são assinados; no fork não).
- Os highlights de "What's new" só entram se `OPENCODE_RELEASE_NOTES` tiver uma seção `### Highlights` (`packages/script/src/highlights.ts`). Opcional.
- `BUN_COMPILE_RELEASE` é opcional.
- `packages/script/src/index.ts`: com `OPENCODE_VERSION` não-`0.0.0-` e sem `OPENCODE_CHANNEL`, o canal vira `latest`. O fork passa `OPENCODE_CHANNEL=latest` explicitamente, o que está ok.

Workflow proposto (só Windows, só o CLI TS, com Web UI):

```yaml
name: isolated-release
on:
  push:
    tags: ["v*.*.*"]
permissions:
  contents: write
defaults:
  run:
    shell: bash
env:
  OPENCODE_CHANNEL: latest
jobs:
  check:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
        with: { fetch-depth: 0 }
      - name: Require the tag to be on the isolated branch
        run: |
          git fetch origin isolated
          git merge-base --is-ancestor "$GITHUB_SHA" origin/isolated || { echo "::error::Tag $GITHUB_REF_NAME is not on the isolated branch"; exit 1; }

  # Rune Web, embutido no CLI (o mesmo que release.yml/build-web faz).
  build-web:
    needs: check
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

  build-cli:
    needs: build-web
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - uses: oven-sh/setup-bun@v2
        with: { bun-version-file: package.json }
      - run: bun install
      - uses: actions/download-artifact@v4
        with: { name: web, path: "${{ runner.temp }}/web" }
      - name: Build binaries
        env:
          OPENCODE_WEB_DIR: ${{ runner.temp }}/web
          GH_TOKEN: ${{ github.token }}
        run: |
          export OPENCODE_VERSION="${GITHUB_REF_NAME#v}"
          mkdir -p release
          # build target -> updater asset (process.platform-process.arch); Windows only
          for pair in windows-x64:win32-x64 windows-arm64:win32-arm64; do
            target="${pair%%:*}"; asset="opencode-${pair##*:}"
            OPENCODE_TARGET="$target" bun run --cwd packages/cli build "--outdir=dist-$target"
            cp "packages/cli/dist-$target/cli-$target/bin/opencode.exe" "release/$asset.exe"
          done
      - uses: actions/upload-artifact@v4
        with: { name: release-cli, path: release/*, if-no-files-found: error }

  publish:
    needs: [build-cli]   # + build-native / build-desktop, se habilitados (§4)
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/download-artifact@v4
        with: { pattern: release-*, path: release, merge-multiple: true }
      - run: cd release && sha256sum * > SHA256SUMS
      - env: { GH_TOKEN: "${{ github.token }}" }
        run: gh release create "$GITHUB_REF_NAME" release/* --title "$GITHUB_REF_NAME" --generate-notes --target "$GITHUB_SHA" -R "$GITHUB_REPOSITORY"
```

Variante mínima (sem Rust no CI): remover `build-web`, não setar `OPENCODE_WEB_DIR` e usar `bun run --cwd packages/cli build -- "--outdir=dist-$target" --skip-web-ui`. O resultado é um CLI sem a Web UI embutida (`opencode web` / UI no browser deixam de funcionar). **Decisão do usuário.**

Notas:
- O primeiro `bun install` + o build de cada alvo reinstala os nativos (`bun install --os=*`). Dá para passar `--skip-install` a partir do segundo alvo.
- Cada alvo recomprime o app archive (brotli 11 no canal `latest`, cerca de 1–2 min). Aceitável.
- x64: o upstream usa `windows-x64-baseline` para o desktop e o cli-rs (CPUs sem AVX2). O fork usa `windows-x64` (AVX2). Manter ou trocar é uma decisão em aberto (§5).
- A lista de workflows que a skill sync-upstream manda desativar deve cobrir os novos: `release-cli-rs.yml`, `release-ai-rs.yml`, `release-process-daemon.yml`, `check-*.yml`, `_build-*.yml`, `deploy-*.yml`, `bot-*.yml` e `triage-*.yml`. Os `release*.yml` já têm `if: github.repository == 'anomalyco/opencode'` no job `plan`, mas os `check-*` não.

### 3.4 `install-isolated.ps1`: não existe no upstream; manter sem mudança

O contrato (nome do asset e `releases/latest`) continua válido com o workflow novo. Se o release também passar a ter os assets `opencode-native-*` / desktop, `releases/latest` continua trazendo o `.exe` do CLI, então nada quebra.

### 3.5 README.md

O `dev` ainda tem `### Installation` (YOLO curl, package managers), `### Desktop App (BETA)` e `#### Installation Directory`. É só reaplicar o bloco do fork (§2.5). Ajustes:
- se o release passar a ter `opencode-native` / desktop, documentar;
- atualizar o exemplo de tag (`v2.2.7` → `v2.6.7`).

### 3.6 Versões: lista completa no `dev` (todas em `2.6.6`)

`package.json` com `"version": "2.6.6"` (**bumpar todos para 2.6.7**):

```
package.json
packages/ai/package.json
packages/cli/package.json
packages/client/package.json
packages/codemode/package.json
packages/core/package.json
packages/data/app/package.json
packages/data/core/package.json
packages/data/server/package.json
packages/http-recorder/package.json
packages/httpapi-codegen/package.json
packages/latex/package.json
packages/locale/package.json                 (novo em relação ao fork)
packages/merman/package.json
packages/nav-menus/package.json
packages/plugin-browser/package.json
packages/plugin/package.json
packages/plugins/cloudflare-artifacts/package.json   (novo)
packages/plugins/figma/package.json
packages/plugins/s3-artifacts/package.json           (novo)
packages/plugins/vercel-artifacts/package.json       (novo)
packages/protocol/package.json
packages/schema/package.json
packages/sdk/package.json
packages/server/package.json
packages/simulation/package.json
packages/theme/package.json
packages/tui/package.json
packages/ui/package.json
packages/util/package.json
sdks/vscode/package.json                      (novo na lista; o upstream também o bumpa)
services/update/package.json
bun.lock                                      (entradas "version" dos workspaces)
```

Os que o fork bumpava e que **não existem mais** no `dev`: `packages/app`, `packages/desktop/package.json` (o desktop agora é Rust), `packages/gui-plugins`, `packages/session-ui`, `packages/patchmark`.

**Não bumpar:**
- `packages/process-daemon/npm/package.json` (0.6.1): `@opencode/pty`, versionado à parte (`process-daemon-v*`). O `tag-release.sh` o exclui explicitamente.
- `packages/cli-rs/package.json`, `packages/desktop/perf/package.json`: não têm `version`.
- `Cargo.toml`:
  - `packages/cli-rs/Cargo.toml` (`[workspace.package] version = "0.1.0"`, herdado pelos crates): a versão exibida vem de `OPENCODE_VERSION` em tempo de build (`crates/cli/src/help.rs`, `crates/tui/src/dialogs/debug.rs`); o upstream não bumpa o Cargo.
  - `packages/ai-rs/Cargo.toml` (0.1.1) e `packages/ai-rs/fuzz` (0.0.0): versionamento próprio (`release-ai-rs.yml`).
  - `packages/desktop/apps/desktop/Cargo.toml` (0.0.1): carimbado **só no CI** por `apps/desktop/scripts/set-crate-version.sh <root> <version>` ("never committed"), assim como `installer`, `desktop-thin`, `desktop-library`, `web` (0.0.1), `browser-engine` (0.1.0) e `office-engine` (0.5.1, versão própria de engine).
  - `packages/process-daemon/Cargo.toml` (0.6.1) e os crates de teste (0.0.0).

Comando equivalente ao que o upstream usa (`.github/release/tag-release.sh`):

```bash
V=2.6.7
git ls-files -z -- '*package.json' bun.lock ':!packages/process-daemon/**' ':!packages/desktop/**' \
  | xargs -0 sed -i -E "s/\"version\": \"[^\"]+\"/\"version\": \"$V\"/g"
```

(No Windows/pwsh, usar Git Bash ou um script Bun equivalente.) Depois: `bun install` para validar o lock, `git commit -m "chore: bump version to $V"`, `git tag v$V` e `git push origin isolated v$V`.

Regra de versão do fork: `fork = upstream.major.minor.(upstream.patch + 1)`. Se o fork publicar duas vezes sobre o mesmo upstream, segue incrementando o patch (2.6.8…). Risco de colisão conceitual quando o upstream lançar 2.6.7; ver §5.

### 3.7 `packages/gui-plugins/src/updater/*`: **apagado no `dev`**

Não há destino TS. Os equivalentes funcionais (desktop Rust) estão na §4.2.

### 3.8 `services/update/package.json`: existe

Só entra no bump. O serviço em si (Cloudflare Worker de `opencode.ai/update`) não é publicado pelo fork.

### 3.9 `script/check-greys.ts`: existe, ainda com `services/site/src`

O script está em `package.json` → `lint`. Ação: após o merge, rodar `bun script/check-greys.ts`. Se passar (o upstream pode ter corrigido o CSS do site), descartar a mudança; se falhar, reaplicar o `ROOTS` sem `services/site/src`, com o comentário. Não se aplica ao Rust.

### 3.10 `.opencode/skills/sync-upstream/SKILL.md`: só do fork

Manter. Atualizar os pontos citados em 3.3 e acrescentar à seção de verificação:
- "build do CLI precisa do Rune Web (`cd packages/desktop && pwsh scripts/web.ps1 -NoServe`) ou de `--skip-web-ui`";
- "cargo só em `packages/desktop` / `packages/cli-rs` como cwd" (AGENTS.md novo).

---

## 4. Port para Rust

### 4.1 `packages/cli-rs` (`opencode-native`): **o updater já existe e já usa GitHub Releases**

Estado no `dev`: `packages/cli-rs/crates/cli/src/commands/upgrade.rs` (+ `upgrade/install.rs`, `upgrade/version.rs`).
- Constantes:
  - `RELEASES = "https://github.com/anomalyco/opencode/releases/download"`
  - `TAGS = "https://api.github.com/repos/anomalyco/opencode/git/matching-refs/tags/cli-rs-v"`
  - `TARGET = env!("OPENCODE_NATIVE_TARGET")` (definido em `crates/cli/build.rs`)
  - `TARGETS` = 5 triples; no Windows só `x86_64-pc-windows-msvc`.
- Fluxo:
  1. lista as tags (com cache ETag em `paths.cache/native-upgrade-tags.json`; token em `GITHUB_TOKEN` / `GH_TOKEN`);
  2. ordena por semver (`version.rs` aceita os prefixos `cli-rs-v` e `v`);
  3. para cada versão, procura `…/cli-rs-v<v>/SHA256SUMS` (404 → pula);
  4. baixa `opencode-native-<v>-<TARGET>.tar.gz`, confere o SHA-256 e descompacta;
  5. faz o swap atômico da pasta (`install::replace`), parando o serviço de fundo no Windows se ele estiver segurando o `opencode.exe`;
  6. faz `sweep` dos restos.
- `opencode-native upgrade [--check] [<versão>]`; `--method` é recusado.
- O release (`release-cli-rs.yml`) empacota `opencode-native[.exe]` + o `opencode[.exe]` TS **baixado do npm** (`@opencode/cli-<npm>@<opencode>`) + `opencode.version` + LICENSE/notices. O `check_dir` (`install.rs`) exige `opencode` e `opencode.version` na pasta.
- **Não há** notificação de update na TUI Rust (nada em `crates/tui` consulta updates). O check é só manual.

Passo a passo do port (para o cli-rs atualizar a partir do fork):
1. **`upgrade.rs`**: trocar as constantes para o fork. Recomendação: **mesma tag `vX.Y.Z` do CLI TS** (um release por versão do fork):
   ```rust
   const RELEASES: &str = "https://github.com/BrunoMoraes-Z/mycode/releases/download";
   const TAGS: &str = "https://api.github.com/repos/BrunoMoraes-Z/mycode/git/matching-refs/tags/v";
   ```
   e em `release()` / `release_sums()` trocar `format!("{RELEASES}/cli-rs-v{version}/…")` por `format!("{RELEASES}/v{version}/…")`. `Version::parse` já remove o `v`; `refs/tags/` é removido antes. Atenção: com `matching-refs/tags/v`, tags como `vscode-v…` também casariam, mas são filtradas porque não parseiam como semver.
   - Alternativa: manter um prefixo separado `native-v` caso a versão do opencode-native seja diferente da do fork. Não recomendado: dobra o trabalho de release.
2. **`TARGETS`**: o fork é Windows-only. Manter a lista (os outros targets apenas não terão asset e darão "Release … has no archive for …"). Opcional: adicionar `aarch64-pc-windows-msvc` se o CI do fork buildar arm64. Hoje nem o upstream builda arm64 Windows para o cli-rs.
3. **Token**: o cli-rs aceita `GITHUB_TOKEN` / `GH_TOKEN`; o TS do fork aceita `OPENCODE_UPDATE_GITHUB_TOKEN` / `GITHUB_TOKEN`. Para paridade, incluir `OPENCODE_UPDATE_GITHUB_TOKEN` na lista de `latest()`: `["OPENCODE_UPDATE_GITHUB_TOKEN", "GITHUB_TOKEN", "GH_TOKEN"]`.
   - Repositório privado: `release_sums` e `download` usam `github.com/.../releases/download` sem token, o que não funciona em repo privado. Se `BrunoMoraes-Z/mycode` for privado, o download teria que ir pela API (`/releases/tags/v<v>` → `assets[].url` com `Accept: application/octet-stream`), como o TS do fork faz. Se for público (o README e o `install-isolated.ps1` usam `raw.githubusercontent` sem token, o que sugere público), nada muda.
4. **Mensagens/textos**: `"opencode-native {VERSION} is up to date"`, `"… is available …; `opencode-native upgrade {version}` installs it"`, erros de rate limit ("Set GITHUB_TOKEN…"). Não mudam.
5. **Teste**: `upgrade.rs` tem só `checksum_takes_the_exact_name`; `version.rs` tem testes de precedência (o prefixo `v` já é coberto). Adicionar um teste unitário que garanta que a URL montada para a versão `2.6.7` é `…/BrunoMoraes-Z/mycode/releases/download/v2.6.7/opencode-native-2.6.7-x86_64-pc-windows-msvc.tar.gz`. Para isso, extrair `fn archive_url(version, name)`, já que hoje é um `format!` inline.
6. **Não se aplica / não fazer**: o método `github` do TS e o `install-isolated.ps1` não têm equivalente direto; o cli-rs troca a **pasta inteira**, não um `.exe` isolado.
7. **Interação TS × Rust** (crítico): no bundle do opencode-native, o `opencode.exe` TS não pode se auto-atualizar (§3.1, item 3). Critério de aceite: com `opencode.version` ao lado, `opencode upgrade` no TS reporta "Could not detect the installation method…" (comportamento do `dev`) e `opencode-native upgrade` atualiza a pasta inteira.

**Workflow** (job opcional `build-native` no `isolated-release.yml`, Windows x64):
```yaml
  build-native:
    needs: build-cli
    runs-on: windows-2025
    defaults: { run: { shell: bash, working-directory: packages/cli-rs } }
    env:
      CARGO_PROFILE_DIST_STRIP: symbols
      CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS: -C target-feature=+crt-static
    steps:
      - uses: actions/checkout@v4
      - uses: oven-sh/setup-bun@v2
        with: { bun-version-file: package.json }
      - run: bun install
        working-directory: .
      - uses: actions/download-artifact@v4
        with: { name: release-cli, path: ${{ runner.temp }}/cli }
      - run: rustup toolchain install
      - name: Server do fork (não do npm)
        run: |
          V="${GITHUB_REF_NAME#v}"
          mkdir server
          cp "$RUNNER_TEMP/cli/opencode-win32-x64.exe" server/opencode.exe
          echo "$V" > server/opencode.version
      - run: bun run script/notices.ts x86_64-pc-windows-msvc target/notices
      - run: OPENCODE_VERSION="${GITHUB_REF_NAME#v}" OPENCODE_NATIVE_COMMIT="$GITHUB_SHA" bun run cargo build --locked --profile dist --bin opencode-native
      - name: Package
        run: |
          V="${GITHUB_REF_NAME#v}"; name=opencode-native-$V-x86_64-pc-windows-msvc
          mkdir -p "dist/$name" out
          cp target/dist/opencode-native.exe server/* "dist/$name/"
          cp ../../LICENSE target/notices/* "dist/$name/"
          cp -r .opentui/*/host/licenses "dist/$name/"
          tar -C dist -czf "out/$name.tar.gz" "$name"
      - uses: actions/upload-artifact@v4
        with: { name: release-native, path: packages/cli-rs/out/*, if-no-files-found: error }
```
- Sem assinatura Authenticode (o upstream assina no `sign-windows`). O SmartScreen pode avisar.
- O `SHA256SUMS` gerado no `publish` (via `sha256sum *`) já tem o formato `<hex>  <nome>` que `checksum()` espera. Ele precisa incluir o `.tar.gz` (inclui, porque todos os assets estão em `release/`).
- Verificação opcional (como no `verify` upstream): `diff <(opencode-native --version; opencode --version) <(printf 'opencode-native v%s\nopencode v%s\n' "$V" "$V")`.
- O `opencode.version` precisa ser exatamente a versão do TS embutido (o `discover.rs` usa esse arquivo para evitar subir o server só para saber a versão).

**Instalador para o opencode-native** (opcional): estender `install-isolated.ps1` com um parâmetro `-Native` que baixa `opencode-native-<v>-x86_64-pc-windows-msvc.tar.gz` de `releases/latest`, extrai (`tar -xzf`, que já vem no Windows 10+) em `%LOCALAPPDATA%\Programs\opencode-native\` e põe no PATH. Não colocar o `opencode-native` na mesma pasta do `opencode.exe` standalone.

Critérios de aceite (cli-rs):
- `opencode-native upgrade --check` em uma build `2.6.7` com um release `v2.6.8` publicado → "opencode-native 2.6.8 is available (this is 2.6.7)…".
- `opencode-native upgrade` baixa de `github.com/BrunoMoraes-Z/mycode/releases/download/v2.6.8/…`, valida o SHA e troca a pasta. `opencode --version` (o TS do bundle) passa a reportar 2.6.8.
- Sem release com `SHA256SUMS` → "opencode-native has no published release".
- Build local (`VERSION == "local"`) → recusa com "development build".

### 4.2 `packages/desktop` (Rust/Rune): updater e What's New

Estado no `dev`:
- `packages/desktop/features/updater/src/config.rs`:
  - `DEFAULT_SERVICE_URL = "https://opencode.ai/update"`;
  - `build_feed()` → `AnomalyFeed::new(service, "opencode", "desktop"|"desktop-rune", channel)`;
  - `build_updater_config()` define `TrustPolicy` com `mac_team = TeamId("5NZ4Q7NXJ4")` e `windows_publisher = AnyOf(ACCEPTED_PUBLISHERS)` (Anomaly Innovations);
  - `OPENCODE_DISABLE_AUTOUPDATE` já desliga (`HostGate::EnvDisabled` em `host.rs`);
  - em debug, `OPENCODE_RUNE_UPDATE_FEED` sobrescreve o feed.
- `rune-update` (dep git `anomalyco/rune` rev `c906ec6a…`, declarada em `packages/desktop/Cargo.toml:152`) **já tem** `rune_update::feed::{GitHubReleasesFeed, GitHubMode, StaticJsonFeed}`:
  - `GitHubReleasesFeed::latest_download(owner, repo)` lê `https://github.com/{owner}/{repo}/releases/latest/download/latest.json` (CDN, sem rate limit);
  - `GitHubReleasesFeed::rest_api(owner, repo).with_token(..)` usa `GET /repos/{o}/{r}/releases/latest` com ETag. Se o release tiver o asset `latest.json`, ele é parseado como `StaticJsonFeed`; senão, o resultado é `ExternalDownload { url: html_url }` (abre o navegador);
  - formato do `latest.json` (`schema: 1`): `{ schema:1, app, artifact, channel, sequence, release:{ version, rollout_percent?, required?, notes?, targets:{ "<target_key>": { url, sha256, size?, … } } } }`. Também aceita o formato "flat" estilo Tauri (`{version, notes, platforms:{…}}`). As chaves de target usadas pelo upstream no Windows são `windows-x64-zst` (tar.zst in-app), `windows-x64` (zip), `windows-x64-setup` (setup.exe) e os equivalentes `arm64` (ver `.github/release/publish-desktop.sh`). O `target_key()` base do Windows é `windows-x86_64` / `windows-aarch64`. O casamento exato depende de `ctx.preferred_targets` / `InstallKind`: **validar** contra `rune-update/src/feed/static_json.rs::parse_target_payload_with` e contra o JSON que `publish-desktop.sh` monta.
- Build Windows: `packages/desktop/apps/installer/scripts/package.ps1 -Out <dir> -Arch x64|arm64` gera `OpenCode-Rune-<v>-windows-<arch>.tar.zst`, `.zip` e `-setup.exe`. Requer `OPENCODE_RUNE_VERSION` e `OPENCODE_RUNE_BUILD_CHANNEL` (`stable`). O CLI é empacotado como `opencode-cli.exe` via `scripts/fetch-cli.mjs`, que baixa do **npm**, a menos que `OPENCODE_RUNE_CLI_BIN=<caminho>` aponte para o binário local; esse é o caminho a usar com o `.exe` do fork. Antes, carimbar a versão com `apps/desktop/scripts/set-crate-version.sh "$PWD" "$V"`.
- What's New: `packages/desktop/plugins/updater/whatsnew.js` (`CHANGELOG_URL = "https://opencode.ai/changelog.json"`), consumido em `plugins/updater/init.js:462`. Equivale ao `gui-plugins/src/updater/whats-new.tsx`.

Passo a passo (o que portar, conforme a decisão sobre o desktop):

**A. Mínimo (paridade com o fork atual, que não distribui desktop):** desligar o updater e o What's New do desktop para não contatar `opencode.ai`.
1. `features/updater/src/config.rs` / `host.rs`: adicionar um gate de build "isolado" (por exemplo `option_env!("OPENCODE_ISOLATED")`, ou incondicional no fork) que faz `host_gate()` retornar desabilitado, reaproveitando `HostGate::EnvDisabled` ou criando `HostGate::Isolated`, com log `updater: off (isolated build)`. `disabled_view()` já tem `ISOLATED = "isolated"` como erro de estado.
2. `plugins/updater/whatsnew.js`: retornar sem highlights (sem fetch) no build isolado, espelhando `if (CHANGELOG_URL) return []`.
3. Aceite: com o desktop rodando, nenhuma request para `opencode.ai/update` nem para `opencode.ai/changelog.json`; a tela de configurações do updater (`apps/desktop/src/dialogs/settings/updater_fallback.rs`) mostra o estado "disabled".

**B. Completo (desktop distribuído pelo fork, com updates via GitHub):**
1. `config.rs`: trocar `build_feed()` por
   ```rust
   Arc::new(GitHubReleasesFeed::latest_download("BrunoMoraes-Z", "mycode"))
   ```
   (ou `rest_api(...).with_token(env("OPENCODE_UPDATE_GITHUB_TOKEN").or_else(|| env("GITHUB_TOKEN")))` para repo privado). Remover `DEFAULT_SERVICE_URL` e `is_unified_service` (ou fazê-los apontar para o GitHub); `feed_channel_for` deve retornar `"stable"`.
2. `TrustPolicy`: as builds do fork **não são assinadas**. `windows_publisher` deve virar `WindowsPublisherPolicy::Disabled` (senão o apply rejeita o payload) e `mac_team` é irrelevante (só Windows). A integridade passa a depender do `sha256` do `latest.json` servido por HTTPS do GitHub. Opcional e mais seguro: habilitar `ed25519_public_keys` com uma chave do fork e assinar o manifesto no CI (`SignatureMode`), se o rune-update suportar a assinatura do `latest.json` (verificar em `rune-update/src/crypto.rs` / `trust.rs`).
3. `features/updater/src/windows.rs` (`EXPECTED_PUBLISHER`) e `crates/authenticode` (`ACCEPTED_PUBLISHERS`): sem mudança se o publisher policy estiver `Disabled`.
4. `user_agent`: hoje `opencode/<wire_channel>/<v>/desktop`. Pode ficar.
5. `whatsnew.js`: apontar para um `changelog.json` do fork, por exemplo como asset do release (`https://github.com/BrunoMoraes-Z/mycode/releases/latest/download/changelog.json`), ou desligar como em A.2.
6. CI: job `build-desktop` em `windows-2025`, rodando em `packages/desktop`:
   ```bash
   V="${GITHUB_REF_NAME#v}"
   rustup toolchain install   # + rustup target add aarch64-pc-windows-msvc para arm64
   apps/desktop/scripts/set-crate-version.sh "$PWD" "$V"
   OPENCODE_RUNE_VERSION=$V OPENCODE_RUNE_BUILD_CHANNEL=stable \
   OPENCODE_RUNE_CLI_BIN="$RUNNER_TEMP/cli/opencode-win32-x64.exe" \
     pwsh apps/installer/scripts/package.ps1 -Out "$RUNNER_TEMP/raw" -Arch x64
   ```
   Renomear as saídas para `opencode-desktop-win-x64.{tar.zst,zip,exe}`, gerar `latest.json` (com `sha256` e `size` de cada um e as URLs `https://github.com/BrunoMoraes-Z/mycode/releases/download/v$V/<arquivo>`) e anexar tudo ao release. `-NoPgo` provavelmente é necessário (sem perfil PGO no fork; ver `package.ps1` / `release.ps1`).
   - Atenção: o `latest.json` precisa estar no **mesmo release marcado como Latest**. `GitHubReleasesFeed::latest_download` usa `releases/latest/download/latest.json`; publicar sem `--prerelease`.
7. Aceite:
   - build `2.6.7` instalada via setup; release `v2.6.8` publicado com `latest.json`; o desktop detecta, baixa o `.tar.zst`, verifica o SHA e reinicia em 2.6.8;
   - `OPENCODE_DISABLE_AUTOUPDATE=1` desliga;
   - sem `latest.json` no release → nenhuma oferta de update (ou `ExternalDownload`, no modo REST).
8. **Não se aplica**: deltas (`update-delta`, `desktop-deltas`), engines (browser/office: `crates/browser-pane/src/source.rs` e `features/office/src/engine/source.rs` usam `opencode.ai/update/api/.../browser-engine|office-engine`). Essas engines também contatam `opencode.ai` e pertencem à área de "isolamento de servidores", não a esta, mas precisam ser tratadas se o desktop for distribuído.

### 4.3 `packages/ai-rs`

Não se aplica: nenhuma lógica de update, release ou versão do fork toca o `ai-rs`. A versão (0.1.1) é independente e **não** deve ser bumpada.

---

## 5. Riscos e dúvidas em aberto

1. **Web UI no build do CLI**: buildar o Rune Web no CI (Rust + wasm-bindgen, +5–15 min) ou publicar com `--skip-web-ui` (sem UI web)? O workflow atual do fork **quebra** no `dev` sem uma das duas opções.
2. **Detecção `github` × desktop/cli-rs**: o `startsWith("opencode")` do fork casaria com `opencode-cli.exe` (desktop) e com o `opencode.exe` do bundle do opencode-native. É preciso restringir (§3.1, item 3). Sem isso, dois updaters disputam o mesmo binário.
3. **Baseline x64**: o fork publica `windows-x64` (AVX2), enquanto o upstream usa `-baseline` para o desktop e o cli-rs. Em CPUs sem AVX2, o `.exe` do fork não roda. Considerar trocar para `windows-x64-baseline`, mantendo o nome do asset `opencode-win32-x64.exe`.
4. **Colisão de versões com o upstream**: o fork publica 2.6.7 sobre o upstream 2.6.6. Quando o upstream lançar 2.6.7, o fork fica "atrás" no número sem estar. Isso só afeta quem compara com o upstream; o updater só olha o repo do fork. Alternativa sem ambiguidade: sufixo de build (`2.6.6+fork.1` é ignorado na precedência, então não serve) ou prerelease (`2.6.6-fork.1`, mas a API do fork filtra `prerelease` só pela flag do GitHub, não pela string; `parseReleaseVersion` aceita a string). Decisão do usuário. A regra atual (patch + 1) funciona com o código existente.
5. **Repo privado ou público**: o TS do fork baixa pela URL da API (funciona em privado com token). O cli-rs baixa por `releases/download` (só funciona em público). O desktop `latest_download` também só funciona em público. Confirmar a visibilidade de `BrunoMoraes-Z/mycode`.
6. **Rate limit anônimo** (60 req/h por IP) do check do TS (`/releases?per_page=100` a cada start): mitigado por token opcional. O cli-rs usa cache por ETag; o TS não. Considerar ETag/cache no TS.
7. **Binários sem assinatura**: o SmartScreen avisa no `.exe` do CLI, no `opencode-native.exe` e no setup do desktop. O updater do desktop exige `WindowsPublisherPolicy::Disabled`, o que reduz a garantia de autenticidade (fica só o HTTPS + SHA256 do manifesto). Avaliar assinatura do manifesto via ed25519 do rune-update.
8. **`.old` no Windows**: o TS deixa `opencode.exe.old` até o próximo update. O `dev` tem `RetainedImage` (hard link no cache) para o caso npm/winget; o fork não o usa para `github`. Funciona, mas poderia reaproveitar a lógica para limpar o `.old` no start.
9. **Skill sync-upstream**: a lista de workflows a desativar cresceu (`check-*`, `release-cli-rs`, `release-ai-rs`, `release-process-daemon`, `deploy-*`, `bot-*`, `triage-*`). O script da skill desativa "todos exceto `isolated-release`", então já cobre, mas é preciso rodá-lo após cada sync.
10. **check-greys**: não foi verificado se o CSS de `services/site` no `dev` já passa. É preciso rodar no merge.
11. **Formato exato do `latest.json`** para o rune-update (chaves de target no Windows, `InstallKind` de uma instalação via setup, campos obrigatórios de payload): é preciso validar no código do rune-update na rev fixada antes de implementar a opção 4.2-B.
12. **`packages/app/src/usage/machine.test.ts`** (ajuste de teste no bump 4837fc4107): o pacote `packages/app` foi apagado no `dev`, então descartar.
