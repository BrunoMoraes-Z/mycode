# Isolamento dos servidores OpenCode / remoção de Console, Zen e Go

Especificação das mudanças do fork (`isolated-backup`) nesta área, do mapeamento para o upstream novo
(`dev` = 9605bd3eac, 2.6.6) e do plano de port para as partes Rust (`packages/cli-rs`, `packages/desktop`,
`packages/ai-rs`).

Objetivo do fork, em uma frase: **um build do fork não faz nenhuma requisição automática a servidores da
OpenCode/Anomaly** (opencode.ai, Console, Zen, Go, models.opencode.ai, update/changelog, Sentry). Os links que o
usuário só abre clicando são tolerados. Recursos que dependem desses servidores ficam escondidos.

---

## 1. Commits da área

| Commit | Título | Efeito |
|---|---|---|
| `751fcbab34` | chore: isolate build from OpenCode servers | Primeira versão: telemetria Sentry vira opt-in (`VITE_TELEMETRY=1`), o catálogo de modelos só é baixado se pedido, o updater da CLI e o da GUI nunca consultam servidores, "What's new" nunca baixa o changelog, o provider `opencode` (Zen) deixa de ganhar a chave `public` do free tier e passa a ser removido. |
| `8ce0995cf5` | chore: remove OpenCode Console integration and remote notification icon | Reescreve `packages/core/src/plugin/provider/opencode.ts` (de ~690 para ~15 linhas): remove o sign-in do Console (device OAuth), a config remota do Console, policies, instruções, skills, web search, watches/artifacts, polling, a lógica do Go e o free tier. O teste vira só "isolated". Remove o `icon: "https://opencode.ai/favicon-96x96-v3.png"` das notificações web e desktop (Electron). |
| `a8fd3e0e6b` | feat(core): restore OpenCode provider and Console sign-in | Restaurou integralmente o plugin e o teste do upstream (+2823 linhas). |
| `100f490f9e` | Revert "feat(core): restore OpenCode provider and Console sign-in" | Desfaz exatamente o `a8fd3e0e6b`. **Efeito líquido zero**: o par foi um experimento revertido; nada dele precisa ser portado. Só explica por que o histórico de `opencode.ts` tem dois diffs gigantes que se anulam. |
| `a5aa7c8eb3` | chore: hide OpenCode Zen and Go and never fetch the model catalog | Estende a remoção a `opencode-go` (lista `hidden`), remove também as **integrações** (`editor.remove`) e fixa `models.fetch: false` no `server-process.ts` (sem escape por env). O teste passa a cobrir `opencode` com e sem `OPENCODE_API_KEY` e `opencode-go`. |
| `aab7396874` | test(server): use GitHub Copilot where tests needed an available integration | Como `opencode` não existe mais, os testes de servidor que precisavam de "uma integração disponível" passam a usar `github-copilot`. |

Commits relacionados, de outras áreas, que tocam os mesmos arquivos (cite-os, mas a spec deles fica nos
documentos de cada área):

- `2e5adb6ff4` chore(tui): hide the Console-only /usage command — `enabled: false` no comando `usage.show`
  (`packages/tui/src/app.tsx`), `hidden: true` no atalho "Usage" do seletor de modelos
  (`packages/tui/src/component/dialog-model.tsx`) e corte do trecho correspondente de
  `packages/tui/test/usage-limits.test.tsx`. É consequência direta desta área (o `/usage` só mostra limites do Console).
- `84df5c7ed5` feat(tui): make MCP failure toasts opt-in through /settings (`mcp_failure_toast`) — também em
  `app.tsx`, **não** é isolamento.
- `987312e8a5` feat(cli): update from GitHub releases tagged vX.Y.Z — substituiu o `if (true as boolean) return undefined`
  do `751fcbab34` em `packages/cli/src/services/updater.ts` por um updater baseado nas GitHub Releases do próprio
  fork. É a área "updater"; aqui só importa que **o updater do fork não fala com opencode.ai**.
- `6f49e87061` (usage via fontes plugáveis) acrescentou `subscriptions: []` em `packages/server/test/usage.test.ts`; não é isolamento.

---

## 2. Comportamento implementado (estado final em `isolated-backup`)

### 2.1 Plugin `opencode.provider.opencode` (core)

Arquivo: `packages/core/src/plugin/provider/opencode.ts` (estado final completo):

```ts
import { Effect } from "effect"
import { define } from "@opencode/plugin/effect/plugin"
import { Provider } from "../../provider.js"

// Isolated build: no OpenCode Console sign-in and no OpenCode Zen or Go providers, so nothing reaches OpenCode servers.
const hidden = [Provider.ID.opencode, Provider.ID.make("opencode-go")]

export const OpencodePlugin = define({
  id: "opencode.provider.opencode",
  effect: Effect.fn(function* (ctx) {
    yield* ctx.integration.transform((editor) => {
      hidden.forEach((id) => editor.remove(id))
    })
    yield* ctx.provider.transform((providers) => {
      hidden.forEach((id) => {
        if (providers.get(id)) providers.remove(id)
      })
    })
  }),
})
```

Comportamento:

- O id do plugin continua `opencode.provider.opencode`. Isso importa: `packages/core/src/plugin/internal.ts` mantém
  esse id em `guarded` (config de repositório não consegue removê-lo), e a posição dele na cadeia de providers
  (`packages/core/src/plugin/provider.ts`) é a mesma. Assim a remoção acontece **depois** do plugin `models-dev`, que
  cria os providers/integrações `opencode` e `opencode-go` a partir do snapshot do catálogo.
- `ctx.integration.transform`: remove as integrações `opencode` (Console/Zen) e `opencode-go`. Consequências:
  `/connect` (TUI), `opencode auth login`, `GET /api/integration` e o diálogo Connect do desktop não oferecem mais
  "OpenCode"/"OpenCode Zen"/"OpenCode Go"; não existe método OAuth de device login nem "API key (service account)".
- `ctx.provider.transform`: remove os providers `opencode` e `opencode-go` com todos os modelos (o registro do provider
  guarda os modelos, então `models.get(...)` passa a retornar `undefined`). Isso vale **mesmo com `OPENCODE_API_KEY`
  definido** e mesmo que a config do usuário tenha `providers.opencode.settings.apiKey` — não há como reativar.
- O que deixou de existir (comparado ao upstream): device-login no Console (`/auth/device/code`, `/auth/device/token`,
  `/auth/oauth/revoke`, `/api/user`, `/api/orgs`); `GET /api/v2/config` (config/policies remotas da organização,
  merge como camada de integração `ConfigIntegration`), `/api/v2/instructions`, `/api/v2/skills` e download de skills;
  web search hospedada (`/api/websearch`); watches e artifacts do Console (`opencode-watches.ts`,
  `opencode-artifacts.ts` deixam de ser usados); polling de 5 min ± 1 min; refresh do Go após `FreeLimitGoActiveError`;
  reescrita de 401/403 com instruções de SSO; free tier anônimo (`apiKey: "public"`) e a desabilitação de modelos pagos
  sem chave.
- `OPENCODE_DISABLE_FREE_MODELS` vira irrelevante para esses providers (eles nem existem).

Teste: `packages/core/test/plugin/provider-opencode.test.ts`, `describe("OpencodePlugin (isolated)")`, três casos
parametrizados `[id, env]` = `["opencode", {OPENCODE_API_KEY: undefined}]`, `["opencode", {OPENCODE_API_KEY: "secret"}]`,
`["opencode-go", {OPENCODE_API_KEY: undefined}]`. Cada caso:
1. registra um método `env` (`OPENCODE_API_KEY`) na integração `id`;
2. cria o provider `id` com `settings.apiKey = "configured"`, `activation = "enabled"` e dois modelos (`free` custo 0,
   `paid` custo 1);
3. aplica o plugin (`PluginHost.make(plugin, "test")` + `OpencodePlugin.effect(host)`);
4. espera `catalog.get(id) === undefined`, `id` fora de `catalog.available()`, `models.get(id, free|paid) === undefined`
   e `integrations.get(id) === undefined`.

### 2.2 Catálogo de modelos nunca é baixado

`packages/cli/src/server-process.ts`, opções do `start(...)`:

```ts
models: {
  url: process.env.OPENCODE_MODELS_URL,
  file: process.env.OPENCODE_MODELS_PATH,
  // Isolated build: the catalog always comes from the snapshot bundled at build time, never from models.opencode.ai.
  fetch: false,
},
```

- O catálogo vem do snapshot embutido no build (`packages/core/src/models-dev/snapshot.txt`, que o build da CLI injeta
  via `packages/core/script/models-snapshot.ts`) ou de `OPENCODE_MODELS_PATH` (arquivo local).
- `OPENCODE_MODELS_URL` continua sendo repassado, mas com `fetch: false` não é usado em runtime.
- A versão intermediária do `751fcbab34` (`OPENCODE_ENABLE_MODELS_FETCH`) foi descartada no `a5aa7c8eb3`: **não existe
  env para reativar** o fetch.
- Build-time: `packages/core/script/models-snapshot.ts` (`fetchModelsSnapshot`) e o workflow de release ainda baixam
  de `https://models.opencode.ai` (ou `OPENCODE_MODELS_URL`) para atualizar o snapshot. Isso é aceito pelo fork (só
  na máquina de build, por comando explícito `bun run update-models-snapshot`).

### 2.3 Telemetria Sentry (apps web/Electron — removidos no upstream)

- `packages/app/src/entry.tsx`: `init(...)` do Sentry só se `VITE_SENTRY_DSN` **e** `VITE_TELEMETRY === "1"`.
- `packages/desktop/src/renderer/startup/sentry.ts`: `initializeSentry` retorna cedo se faltar o DSN ou se
  `VITE_TELEMETRY !== "1"`.

### 2.4 Ícone remoto em notificações (apps web/Electron — removidos no upstream)

- `packages/app/src/runtime/platform/web.ts` e `packages/desktop/src/renderer/platform/notifications.ts`: removida a
  linha `icon: "https://opencode.ai/favicon-96x96-v3.png"` do `new Notification(...)`. Motivo: o browser baixa o
  ícone de opencode.ai a cada notificação.

### 2.5 Updaters e changelog (GUI Electron — removidos no upstream; CLI — área updater)

- `packages/gui-plugins/src/updater/platform.ts`: `checkForUpdate` retorna `undefined` a menos que
  `OPENCODE_ISOLATED === "0"`.
- `packages/gui-plugins/src/updater/whats-new.tsx`: `showWhatsNew` chama `input.markSeen()` e retorna sem buscar
  `CHANGELOG_URL`.
- `packages/cli/src/services/updater.ts`: no `751fcbab34`, `inspect()` sempre retornava `undefined`; depois o
  `987312e8a5` trocou por GitHub Releases do fork (ver documento da área updater).

### 2.6 Testes de servidor (`aab7396874`)

- `packages/server/test/integration-policy.test.ts`: as policies passam a ser
  `{ action: "integration.connect", resource: "github-copilot", effect: "allow" }` e
  `{ action: "integration.use", resource: "github-copilot#org_01M3CAP8H43Z49CER6NT0Y3ZF1", effect: "allow" }`;
  a lista não-MCP esperada em `GET /api/integration` é `["github-copilot"]`; o comentário final vira
  "The authored provider is denied." (não há mais free tier deslogado).
- `packages/server/test/provider.test.ts`: o teste de descoberta esperava uma integração `id: "opencode"`; passou a
  esperar `id: "github-copilot"`.

### 2.7 TUI (`2e5adb6ff4`, relacionado)

- `packages/tui/src/app.tsx`: comando `usage.show` (slash `/usage`) com `enabled: false`.
- `packages/tui/src/component/dialog-model.tsx`: opção `model.dialog.usage` (ctrl+u) com `hidden: true`.
- `packages/tui/test/usage-limits.test.tsx`: removidas as asserções de `/usage` e do atalho do seletor.

---

## 3. Mapeamento para o upstream TS novo (`dev`)

| Arquivo do fork | Em `dev` | A mudança se aplica? | Adaptação |
|---|---|---|---|
| `packages/core/src/plugin/provider/opencode.ts` | Existe, e **cresceu** (~880 linhas): agora importa `ConsoleAccess` (`packages/core/src/console-access.ts`), `OpencodeWatches`, `OpencodeArtifacts`, `ProviderRefresh` (`./refresh.js`), `Flag` (`console_watches`), `SharedCache`, `InstructionDiscovery`, `Skill`, `WebSearch`, `ConfigIntegration`. Mantém `disableFree`/`apiKey: "public"` e a lógica do Go (`refreshGoActive`, `FreeLimitGoActiveError`). | Sim, integralmente. | Substituir o arquivo inteiro pela versão do fork (2.1). A API usada continua válida em `dev`: `IntegrationEditor.remove(id)` (`packages/core/src/integration.ts:182`) e `ProviderEditor.remove(id)` (`packages/core/src/provider.ts:173`, apaga o registro com os modelos). `define` sem parâmetros de tipo funciona. Manter o id `opencode.provider.opencode` (está em `guarded`, `packages/core/src/plugin/internal.ts:303`). |
| `packages/core/src/plugin/provider/opencode-watches.ts`, `opencode-artifacts.ts` | Existem (o fork também os manteve, sem uso). | — | Ficam sem import. Recomendo mantê-los para reduzir conflitos em merges futuros, **ou** apagá-los junto com seus testes. Decidir e documentar. |
| `packages/core/test/plugin/provider-opencode.test.ts` | Existe (versão upstream gigante). | Sim. | Substituir pela versão "isolated" do fork (2.1). Conferir que `PluginTestLayer` (`./fixture`), `withEnv` (`../fixture/env`) e `Money.USDPerMillionTokens` ainda existem em `dev` (existem no mesmo caminho). |
| `packages/core/test/plugin/provider-opencode-watches.test.ts`, `provider-opencode-artifacts.test.ts` | Existem e chamam `OpencodePlugin` esperando o comportamento do Console. | — | Já estavam quebrados/irrelevantes no fork. Apagar, ou reescrever para testar só os módulos (`OpencodeWatches.make`, `OpencodeArtifacts.make`) sem o plugin. |
| `packages/core/test/plugin/go-refresh.test.ts` (**novo** em `dev`, `370a9937da`) | Testa o refresh do Go quando surge assinatura (UsageLimits → `ProviderRefresh` → plugin). | Vai falhar com o plugin isolado. | Apagar (comportamento intencionalmente removido) ou marcar `skip` com comentário "Isolated build". |
| `packages/core/test/model-free.test.ts` | Testa `OPENCODE_DISABLE_FREE_MODELS` em `model.ts` (`packages/core/src/model.ts:150,281`) para `opencode`/`opencode-go`. | Provavelmente continua passando (não usa o plugin), mas confirmar. | Nada, se passar. |
| `packages/cli/src/server-process.ts` | Existe; linha 121 idêntica à base: `fetch: !truthy(process.env.OPENCODE_DISABLE_MODELS_FETCH)`. | Sim. | Reaplicar literalmente `fetch: false` com o comentário. |
| `packages/core/src/models-dev.ts` | `defaultSource = "https://models.opencode.ai"`; `const fetch = options?.fetch ?? true`. | Novo ponto. | Defesa em profundidade recomendada: mudar o default para `options?.fetch ?? false`, para que embeddings via `@opencode/sdk` / `createRoutes` sem `models` também não busquem. `packages/server/src/workerd.ts:166` já usa `false` por default. |
| `packages/app/src/entry.tsx`, `packages/app/src/runtime/platform/web.ts` | **Apagados** (pacote `packages/app` removido; a UI web agora é o bundle Rune/WASM em `packages/desktop/apps/web`). | Não. | Nada a refazer em TS. Verificado: `packages/desktop/apps/web/sw.js` e `index.html` não usam ícone remoto; não há Sentry em `dev` (único "sentry" é nome de MCP em fixtures de paridade). |
| `packages/desktop/src/renderer/platform/notifications.ts`, `packages/desktop/src/renderer/startup/sentry.ts` | **Apagados** (desktop agora é Rust). | Não. | Nenhum Sentry no desktop Rust; notificações nativas sem ícone remoto (`packages/desktop/apps/desktop/src/workspace/system/notifications.rs`). Telemetria do desktop (`packages/desktop/crates/opencode-platform/src/telemetry.rs`) é OTLP **só para loopback** (`127.0.0.1:27686`, `OPENCODE_RUNE_OTEL`), aceitável. |
| `packages/gui-plugins/src/updater/platform.ts`, `whats-new.tsx` | **Apagados**. Equivalentes: `packages/desktop/features/updater/` (Rust) e `packages/desktop/plugins/updater/{init.js,whatsnew.js}` (plugin JS do desktop). | Sim, nos equivalentes. | Ver seção 4.2. |
| `packages/cli/src/services/updater.ts` | Existe; ainda usa `https://opencode.ai/update/api/...` e `https://opencode.ai/v2/install`. | Sim (área updater). | Reaplicar o updater de GitHub Releases do fork (`987312e8a5`). |
| `packages/tui/src/app.tsx` | Existe; `usage.show` em ~linha 1013 (`slash: { name: "usage" }`). | Sim. | Reaplicar `enabled: false` (2e5adb6ff4). |
| `packages/tui/src/component/dialog-model.tsx` | Existe, mas `model.dialog.usage` não aparece mais nele por grep em `dev` (keybind ainda existe em `packages/tui/src/config/keybind.ts:168`). | Verificar onde o atalho "usage" do seletor foi parar (procurar `DialogUsage` / `limits.info()` em `packages/tui/src/component/`). | Esconder no novo local. |
| `packages/server/test/integration-policy.test.ts` | Existe; ainda usa `opencode` nas linhas 33, 35 e 68 e o comentário "signed-out free tier". | Sim. | Reaplicar `aab7396874` literalmente (o arquivo é praticamente igual). |
| `packages/server/test/provider.test.ts` | Existe; o `objectContaining({ id: "opencode" })` **não existe mais** em `dev`. | Não. | Nada. |
| `packages/tui/test/usage-limits.test.tsx`, `packages/tui/test/util/usage-limits.test.ts`, `packages/tui/test/component/dialog-model.test.tsx`, `packages/cli/test/auth*.test.ts`, `packages/tui/test/cli/cmd/tui/integration-options.test.ts` | Referenciam `opencode`/`opencode-go` como dados de fixture. | Depende. | Rodar e ajustar só os que dependem do plugin real (os que montam o servidor completo). Os que usam dados fixos de integração continuam válidos. |

### 3.1 Inventário de acesso a servidores OpenCode/Anomaly em `dev` (TS) e o que desligar

Legenda: **[auto]** = requisição automática (tem que desligar); **[opt-in]** = só com ação/config explícita do
usuário; **[link]** = só abre no navegador ao clicar; **[build]** = só na máquina de build.

| Onde | O que | Tipo | Ação no fork |
|---|---|---|---|
| `packages/core/src/plugin/provider/opencode.ts` | Console (`opencode.ai/console`): device login, `/api/v2/config`, instructions, skills, websearch, watches, artifacts, polling | [auto] quando há credencial; free tier Zen sempre | **Substituir** pela versão isolada (2.1). |
| `packages/core/src/usage-limits.ts` (+ `ConsoleAccess.request`) | Limites de uso do Console | [auto] só com credencial `opencode` | Inerte sem a integração. Opcional: retornar vazio para `opencode` explicitamente. |
| `packages/core/src/voice.ts` | Vozes hospedadas do Console (`opencode/<id>`, `live-inference.opencode.ai`) | [auto] só com Console/provider `opencode` | Inerte (provider removido). |
| `packages/ai/src/providers/opencode.ts` | Base URLs `https://opencode.ai/inference/*` (Zen/Go) | usado só pelo provider `opencode` | Inerte (provider removido). |
| `packages/core/src/models-dev.ts` | `https://models.opencode.ai` + `catalogPath` | [auto] por default | `fetch: false` em `server-process.ts` (obrigatório) e default `false` no core (recomendado). |
| `packages/core/script/models-snapshot.ts`, `update-models-snapshot.ts`, `.github/workflows/release.yml:220`, `packages/ui/vite.config.ts:48` | Snapshot do catálogo | [build] | Aceito. |
| `packages/cli/src/services/updater.ts` | `opencode.ai/update/api/...`, `opencode.ai/v2/install`, `formulae.brew.sh` | [auto] checagem de update | Área updater: GitHub Releases do fork. |
| `packages/server/src/cors.ts` | `opencodeOrigin = /^https:\/\/([a-z0-9-]+\.)*opencode\.ai$/` aceito como origem CORS | entrada (não é saída) | O fork **manteve** isso (ver `isolated-backup:packages/server/src/cors.ts`). Recomendo remover a regra: permite que páginas em `*.opencode.ai` chamem o servidor local pelo navegador. Ajustar `packages/server/src/workerd.ts:76` (comentário) e testes de CORS. Decisão em aberto (seção 5). |
| `packages/core/src/mcp/oauth.ts:38` | `CLIENT_METADATA_URL = https://opencode.ai/oauth/opencode/client.json` (CIMD) | indireto: o *authorization server* do MCP de terceiros busca esse documento | Opcional: desabilitar CIMD (forçar DCR) para não depender de opencode.ai. Ver seção 5. |
| `packages/core/src/plugin/provider/attribution.ts` | Header `HTTP-Referer: https://opencode.ai/` para OpenRouter etc. | só cabeçalho | Aceito (não contata OpenCode). Opcional trocar. |
| `packages/cli/src/services/remote-tunnel.ts` (`@opentunnel/client`) | Túnel remoto do `opencode pair --remote` / `service set remote true` | [opt-in] | Aceito (opt-in). Documentar que fala com o serviço OpenTunnel. |
| `packages/core/src/machine/iroh.ts` | Relays públicos n0 | [opt-in] (machines) | Aceito; `relays: false` desliga. |
| `packages/cli/src/index.ts` (OTEL) | `OTEL_EXPORTER_OTLP_ENDPOINT` | [opt-in] | Aceito. |
| `packages/core/src/config/plugin/identity.ts` (`53dcaef96d` "ship identity sign-in status") | Sign-in OIDC de **identidades configuradas pelo usuário** (Azure, Vertex, etc.) | [opt-in] | **Não é servidor OpenCode**; nada a desligar. `packages/identity/` em `dev` contém só PNG/SVG da marca. |
| `packages/tui/src/component/dialog-go-upsell.tsx`, `routes/session/index.tsx` (Go upsell), `usage.tsx` | UI de Go/Console | só aparece com erro de free-limit do Zen ou limites do Console | Inerte; esconder `/usage` (2e5adb6ff4). |
| `packages/tui/src/component/dialog-integration.tsx`, `model-options.tsx`, `packages/cli/src/commands/handlers/auth/*.ts` | Ordenação/filtro de `opencode-go` | só UI | Nada (a lista vem do servidor). |
| `packages/cli/src/config/schema.ts`, `$schema` em configs | `https://opencode.ai/v2/cli.json` | [link] (editor pode buscar) | Aceito; opcional apontar para schema local. |
| `packages/ui/src/data-display/project-avatar/project-avatar.tsx:83` | `https://opencode.ai/favicon.svg` como avatar do próprio repositório opencode | [auto] em quem renderiza `packages/ui` | `packages/ui` não é usado pelos binários (só sites/stories). Opcional. |
| `packages/data`, `packages/nav-menus` | Sites (opencode.ai/data) | não distribuído | Nada. |
| `packages/cli/src/commands/handlers/stats.ts`, `packages/tui/src/feature-plugins/system/stats.tsx` | Texto "opencode.ai" no rodapé | só texto | Opcional. |

---

## 4. Plano de port para Rust

Princípio: `cli-rs` e o desktop são **clientes HTTP do servidor TS**. Tudo que é provider, integração, catálogo,
Console e policy vive no servidor TS; ao aplicar 2.1 e 2.2 no core/CLI TS, as listas de integrações/providers/modelos
que o Rust recebe (`GET /api/integration`, `/api/provider`, `/api/model`...) já chegam sem `opencode`/`opencode-go`.
Portanto **o plugin, o catálogo e os testes de servidor não têm port em Rust**. O que resta são acessos de rede que o
próprio cliente Rust faz e UI que só faz sentido com Console/Zen/Go.

### 4.1 `packages/cli-rs`

Verificação em `dev`: nenhum `https://` de produção para opencode.ai em `crates/` além de links e testes. Pontos:

| Comportamento | Onde | Situação | Ação |
|---|---|---|---|
| Catálogo de modelos | servidor TS | — | Não se aplica ao Rust. O cliente sobe o servidor de `OPENCODE_TS_BIN` / `opencode` ao lado / `PATH` (README); o `fetch: false` do `server-process.ts` vale para ele. |
| Esconder `/usage` | `crates/tui/src/dialogs/model.rs:768` (`command("usage.show", crate::dialogs::usage::show)...slash(slash("usage", &[]))`) e lista de nomes em `crates/tui/src/app.rs:989` | existe | Não registrar o comando (ou registrar sem `.palette()`/`.slash(...)`), com comentário `// Isolated build: /usage shows only OpenCode Console limits`. Esconder também o atalho `model.dialog.usage` (ctrl+u) do seletor de modelos (procurar o uso em `crates/tui/src/dialogs/model.rs`; o keybind está em `crates/ui/src/keymap/generated.rs:129` e `crates/local/src/generated/config.rs:121`, que são **gerados** — não editar, só não oferecer a ação). Aceite: `/usage` não aparece no autocomplete nem na paleta; ctrl+u no seletor não faz nada; testes de paridade correspondentes ajustados/skipped. |
| Go upsell | `crates/tui/src/dialogs/go_upsell.rs` (`GO_URL`, usa integração `opencode`) | dispara só com erro de free-limit do Zen | Inerte sem o provider. Opcional: não instalar o gatilho. Aceite: nenhum caminho abre o diálogo sem provider `opencode`. |
| Links Go/Console em erros | `crates/tui/src/routes/session/messages/errors.rs:288,502` | só formata links vindos do erro do provider | Inerte. Nada. |
| Login/Connect | `crates/cli/src/commands/auth.rs:122,577,660` e `crates/tui/src/dialogs/integration/mod.rs:30,166` | ordenação/filtros por id | Nada: a lista vem do servidor. Opcional: tirar `opencode`/`opencode-go` dos arrays de prioridade para limpeza. |
| Upgrade | `crates/cli/src/commands/upgrade.rs:38-39` (`github.com/anomalyco/opencode` releases `cli-rs-v*`) | [opt-in] comando explícito | Área updater: apontar `RELEASES`/`TAGS` para o repositório do fork, ou desabilitar até existirem releases `cli-rs-v*` no fork. |
| Highlights ("what's new") | `crates/tui/src/features/highlights.rs` | embutido via `OPENCODE_RELEASE_HIGHLIGHTS` em build time | Sem rede. Nada. |
| Telemetria | `crates/cli/src/telemetry.rs` | OTLP só com `OTEL_*` | [opt-in]. Nada. |
| Ícone de notificação / Sentry | — | não existe | Não se aplica. |

### 4.2 `packages/desktop` (Rune, Rust)

| Comportamento | Onde | Situação em `dev` | Ação / passo a passo | Aceite |
|---|---|---|---|---|
| Updater do app | `features/updater/src/config.rs` (`DEFAULT_SERVICE_URL = "https://opencode.ai/update"`, feed `AnomalyFeed` também `anoma.ly/release`) e `features/updater/src/host.rs` (`eval_host_gate`) | checagem automática | Equivalente ao `gui-plugins/src/updater/platform.ts` do fork. Em `eval_host_gate`, retornar um gate "isolated" (novo `HostGate::Isolated` com texto "disabled in isolated builds", ou reutilizar `EnvDisabled`) a menos que `OPENCODE_ISOLATED=0` — mesma semântica do fork. Alternativa equivalente: `env_autoupdate_disabled()` retornar `true` por padrão. A troca para releases do fork é tema da área updater. | Com env limpo, nenhum request a `opencode.ai/update` nem `anoma.ly` (verificar com proxy/log); Settings › About mostra o motivo do updater desligado. |
| What's New / changelog | `plugins/updater/init.js` (~linha 412-470, `Http.FetchAsync({ url: wn.CHANGELOG_URL })`) e `plugins/updater/whatsnew.js:12` (`CHANGELOG_URL = "https://opencode.ai/changelog.json"`) | busca após update | Equivalente ao `whats-new.tsx` do fork: no ramo que decide `whatsState`, tratar como "mark-seen" sempre (igual ao ramo `!notesEnabled`), sem chamar `getWhatsNew().init`. Comentário `// Isolated build: never fetch the changelog from OpenCode servers.` | Após trocar de versão, nenhum GET a `opencode.ai/changelog.json`; a versão é marcada como vista. |
| Browser engine (painel de navegador) | `crates/browser-pane/src/source.rs` (`RELEASE_SOURCE = https://opencode.ai/update/api/{latest,dev}/browser-engine/opencode`; `SOURCE` vem de `OPENCODE_BROWSER_ENGINE_SOURCE` em **build time**) | baixa o engine sob demanda | **Novo em relação ao fork.** Opções: (a) build do fork define `OPENCODE_BROWSER_ENGINE_SOURCE` para um índice próprio (GitHub Releases do fork/`file:`) e `OPENCODE_BROWSER_ENGINE_TRUST` adequado; (b) `RELEASE_SOURCE = ""` para builds release do fork (o código já trata `""` como "sem fonte", como no canal `beta`). | Abrir o painel de navegador não gera request a opencode.ai; com (b), a UI informa engine indisponível sem travar. |
| Office engine | `features/office/src/engine/source.rs` (mesma estrutura, `office-engine`) | idem | Mesmas opções (`OPENCODE_OFFICE_ENGINE_SOURCE`/`_TRUST`, conferir nomes exatos no arquivo). | idem para preview de Office. |
| Connect / Console sign-in | `features/connect/src/run.rs` (`CONSOLE`, `append_console_desktop_params`, poll), `features/connect/src/steps/mod.rs:33` (`CONSOLE_URL`) | dirigido pela lista de integrações do servidor | Não se aplica: sem integração `opencode` no servidor, o fluxo nunca é oferecido. Opcional: remover o atalho que abre Connect em `opencode` em `apps/desktop/src/session/composer/free_limit.rs:135`. | Diálogo Connect não lista OpenCode/Zen/Go. |
| Console extensions (MCP/skills do Console) | `crates/opencode-kit/src/model/console_extensions.rs` | lê `/api/config` do servidor | Inerte (o servidor não recebe mais config do Console). Nada. | — |
| Go/free limit | `crates/opencode-kit/src/model/go_refusal.rs`, `apps/desktop/src/session/composer/free_limit.rs`, `go_limit/` | dispara com erros do Zen/Go | Inerte. Nada. | — |
| Usage (limites do Console) | `apps/desktop/src/stories/usage.rs` e telas de uso | dados do servidor | Esconder a entrada de uso do Console, espelhando `/usage` da TUI, se houver ponto de entrada visível. Procurar o comando/ação de "usage" em `apps/desktop/src/shell/commands/mod.rs`. | Nenhum ponto de entrada visível para uso do Console. |
| Notificação com ícone remoto | `apps/desktop/src/workspace/system/notifications.rs` | sem ícone remoto | Não se aplica (equivalente do `8ce0995cf5` já é verdade). | — |
| Sentry | — | inexistente | Não se aplica (equivalente do `751fcbab34` já é verdade). | — |
| Telemetria | `crates/opencode-platform/src/telemetry.rs` | só loopback | Aceito. Opcional: default `OPENCODE_RUNE_OTEL=0`. | — |
| Links | `features/tips/src/queue.rs:69` (tip Mobile), `features/settings/src/pages/general.rs:302` (`desktop-feedback`), `pages/about.rs:108`, locales `settings.about.website` | [link] | Opcional: remover a tip "Mobile" e o botão de feedback (apontam para produtos OpenCode); trocar o site do About pelo repositório do fork. | — |

### 4.3 `packages/ai-rs`

- `crates/opencode-ai/src/catalog.rs`: catálogos **embutidos** (`catalog/openai.json`, `opencode.json`,
  `anthropic.json`), sincronizados só por `script/sync-catalog.ts` ([build]). Sem rede em runtime. Nada a fazer.
- `crates/opencode-ai/src/providers/opencode.rs`: base URLs `https://opencode.ai/inference/*`. Está atrás da feature
  `opencode`, que **não** está no `default` do `Cargo.toml` (só em bundles como `full`/`all-providers`).
  `opencode-ai` não é dependência de `cli-rs` nem do desktop em `dev` (só de `opencode-ai-bench` e `fuzz`).
  Nada a fazer agora; se um dia for usado pelos binários, não habilitar a feature `opencode`.
- Regra do repositório: `packages/ai` e `packages/ai-rs` devem ficar em sincronia. O fork **não** mexe em
  `packages/ai/src/providers/opencode.ts`, então não há nada a espelhar.

### 4.4 Passo a passo consolidado

1. Core TS: substituir `packages/core/src/plugin/provider/opencode.ts` e
   `packages/core/test/plugin/provider-opencode.test.ts` pelas versões do fork. Rodar `bun test test/plugin/provider-opencode.test.ts` em `packages/core`.
2. Decidir o destino de `provider-opencode-watches.test.ts`, `provider-opencode-artifacts.test.ts` e `go-refresh.test.ts`
   (apagar ou `skip` com comentário "Isolated build").
3. CLI TS: `fetch: false` em `packages/cli/src/server-process.ts`; opcional `options?.fetch ?? false` em
   `packages/core/src/models-dev.ts` (ajustar testes do core que assumem fetch por default, ex.
   `packages/core/test/plugin/models-dev.test.ts`).
4. Servidor: reaplicar `aab7396874` em `packages/server/test/integration-policy.test.ts`. Decidir sobre
   `opencodeOrigin` em `packages/server/src/cors.ts`.
5. TUI TS: reaplicar `2e5adb6ff4` (`usage.show` `enabled: false` e esconder o atalho do seletor no local novo).
6. cli-rs: esconder `usage.show` e o atalho de uso (4.1). Ajustar paridade (`packages/cli-rs/parity`) se algum cenário
   abrir `/usage`.
7. Desktop: updater desligado por padrão, What's New sem fetch, fontes do browser/office engine (4.2).
8. `bun run check` na raiz; `pwsh scripts/guardrails.ps1` em `packages/desktop`; `bun run cargo test` em
   `packages/cli-rs` para os crates tocados.
9. Validação de isolamento: subir `opencode` + TUI + desktop com um proxy de saída (ou firewall de log) e confirmar
   **zero** conexões a `*.opencode.ai`, `models.dev`/`models.opencode.ai`, `anoma.ly` sem ação do usuário. Conferir
   `GET /api/integration` e `GET /api/provider` sem `opencode`/`opencode-go`, inclusive com `OPENCODE_API_KEY` definido.

---

## 5. Riscos e dúvidas em aberto

1. **Testes upstream que exercitam Console/Zen/Go** (`provider-opencode-watches`, `provider-opencode-artifacts`,
   `go-refresh`, partes de `usage-limits` na TUI) vão falhar com o plugin isolado. No fork, os de watches/artifacts já
   referenciavam `OpencodePlugin` e ficaram incoerentes. Precisa de decisão explícita: apagar ou skip.
2. **Conflitos recorrentes**: o upstream mexe muito em `opencode.ts`. Substituir o arquivo inteiro gera conflito a
   cada sync. Alternativa mais estável: deixar o arquivo upstream intacto e **não registrar** `OpencodePlugin` em
   `packages/core/src/plugin/provider.ts`, registrando um `IsolationPlugin` novo e pequeno com o mesmo id e a mesma
   posição. Mas o id em `guarded` e imports em `internal.ts` também precisariam ser mantidos. Avaliar.
3. **Default de `ModelsDev`**: só `server-process.ts` está protegido. Outros pontos de entrada (`@opencode/sdk`
   embutindo `createRoutes` sem `models`, testes, `packages/core/src/plugin/host.ts:256`) ainda usam `fetch ?? true`.
   Recomendo mudar o default no core.
4. **CORS para `*.opencode.ai`** (`packages/server/src/cors.ts`): continua no fork. Não é tráfego de saída, mas permite
   que o web app hospedado em opencode.ai fale com o servidor local pelo navegador (com a senha). Decidir se remove.
5. **MCP OAuth CIMD** (`CLIENT_METADATA_URL` em opencode.ai): servidores MCP compatíveis vão buscar esse documento em
   opencode.ai e identificar o cliente como "opencode". Não é requisição do fork, mas é dependência externa. Opção:
   forçar DCR (registro dinâmico).
6. **Browser/Office engine do desktop** vêm de `opencode.ai/update`. Desligar quebra esses painéis, a menos que o
   fork publique os próprios artefatos (com trust policy própria: publisher/sha256). Isso depende da estratégia de
   distribuição do desktop do fork.
7. **Snapshot do catálogo fica velho**: com `fetch: false` fixo, os modelos novos só chegam por
   `bun run update-models-snapshot` + rebuild, ou por `OPENCODE_MODELS_PATH`. Opcional: reintroduzir um opt-in
   explícito (`OPENCODE_ENABLE_MODELS_FETCH`), descartado no `a5aa7c8eb3`.
8. **Credenciais legadas**: usuários que já tinham credencial `opencode` salva continuam com o registro no banco. Sem a
   integração, a credencial não é usada nem revogada (o `revoke` remoto também sumiu). Aceitável, mas `opencode auth
   logout`/`DELETE /api/credential` precisam continuar funcionando para limpar o registro. Verificar.
9. **Snapshot ainda traz providers `opencode`/`opencode-go`**: eles são criados e removidos a cada reload pelo
   transform. Se o upstream mudar a ordem dos plugins (por exemplo, `models-dev` depois do `opencode`), a remoção pode
   deixar de valer. O teste do fork cobre o plugin isolado, mas não a ordem no pipeline real. Sugiro um teste de
   servidor: `GET /api/provider` e `GET /api/integration` sem `opencode*` com `OPENCODE_API_KEY` definido.
10. `dialog-model.tsx` em `dev` não tem mais `model.dialog.usage` por grep. É preciso localizar onde o atalho "usage" do
    seletor foi parar antes de reaplicar `2e5adb6ff4`.
