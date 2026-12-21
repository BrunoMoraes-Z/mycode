# Fork: uso e limites de assinatura (GitHub Copilot / ChatGPT)

Área: leitura do **uso das assinaturas dos providers** (GitHub Copilot: AI credits / premium requests; ChatGPT: janelas Codex de 5h e semanal) no core, exposição pelo endpoint existente `GET /api/experimental/usage/limits` e exibição na TUI (sidebar + rodapé do prompt). Também esconde o `/usage`, que só mostra limites do OpenCode Console.

Referências usadas: `45b5bd4694` (base do fork), `isolated-backup` (fork antes do merge), `dev` (upstream novo, 9605bd3eac).

---

## 1. Commits

Ordem cronológica. O estado final é o de `6f49e87061`, que substitui os formatos intermediários.

| Hash | Título | Resumo / motivação |
|---|---|---|
| `4c7d41f6ac` | feat(tui): show GitHub Copilot AI credit usage | Primeira versão. O core passa a ler `GET {api}/copilot_internal/user` com o token GitHub da conexão `github-copilot`. O schema ganha `Info.copilot` e `Info.workspace` vira **opcional** (o Info pode existir sem Console). Cria o plugin TUI `feature-plugins/copilot/usage.tsx` (sidebar + footer) e as chaves `copilot_usage.{enabled,sidebar,footer}`. Ajusta `info.workspace?.name` em `packages/app` e `packages/tui/src/component/usage.tsx`. |
| `4f42738fd3` | feat(tui): show ChatGPT subscription usage windows | Acrescenta a leitura de `GET https://chatgpt.com/backend-api/wham/usage` com o OAuth da conexão `openai` (só sign-in ChatGPT; API key não tem assinatura). Cria `Info.chatgpt`. Cada fonte passa a falhar sozinha (`Effect.result`), então uma fonte com erro não esconde as outras. Move os plugins para `feature-plugins/usage/{copilot,chatgpt,shared}`. Cria as chaves `chatgpt_usage.*`. |
| `2e5adb6ff4` | chore(tui): hide the Console-only /usage command | O build "isolated" não usa o OpenCode Console. O comando `/usage` ganha `enabled: false` em `app.tsx`, e o atalho de uso no seletor de modelos ganha `hidden: true` em `dialog-model.tsx`. Remove do teste `packages/tui/test/usage-limits.test.tsx` a parte que exercitava `/usage` e o picker. **Obs.:** em `isolated-backup` a mudança em `dialog-model.tsx` já não existe (foi perdida num merge anterior). Só sobrou a de `app.tsx`. |
| `6f49e87061` | refactor(core): read provider subscription usage through pluggable sources | Generaliza o mecanismo: `Info.copilot` e `Info.chatgpt` dão lugar a `Info.subscriptions: Subscription[]`, com `meters` genéricos. No core entram a lista `subscriptionSources` e as factories `subscriptionSource(...)` e `readSubscription`. Um único plugin TUI `feature-plugins/usage/subscription.tsx` serve qualquer provider. A config `subscription_usage.<providerID>.{enabled,sidebar,footer}` substitui as anteriores, que ficam deprecated com fallback. Fixtures de testes e stories ganham `subscriptions: []`. |

---

## 2. Comportamento exato (estado final, `isolated-backup`)

### 2.1 Schema: `packages/schema/src/usage-limits.ts`

Os campos novos ou alterados ficam no final de `UsageLimits.Info`:

```ts
/** One allowance of a provider subscription, such as a rate-limit window or a monthly quota. */
export const SubscriptionMeter = Schema.Struct({
  id: Schema.String,                       // ex. "premium_interactions", "primary", "secondary"
  label: Schema.String,                    // ex. "5h", "Week", "AI credits", "Premium requests"
  percent: Percent,                        // % usado (0..100)
  limited: Schema.Boolean,                 // provider recusa até o reset
  resetsAt: Instant.pipe(optional),        // epoch ms
  used: Schema.Finite.pipe(optional),      // quando o provider conta em unidades
  total: Schema.Finite.pipe(optional),
  unit: Schema.String.pipe(optional),      // "AI credits" | "premium requests"
  overage: Schema.Boolean,                 // uso acima do limite é cobrado em vez de recusado
}).annotate({ identifier: "UsageLimits.SubscriptionMeter" })

export const Subscription = Schema.Struct({
  providerID: Provider.ID,                 // "github-copilot" | "openai"
  name: Schema.String,                     // "GitHub Copilot" | "ChatGPT Plus" | "ChatGPT"
  plan: Schema.String,                     // valor cru do provider, "unknown" se ausente
  meters: Schema.Array(SubscriptionMeter),
}).annotate({ identifier: "UsageLimits.Subscription" })

export const Info = Schema.Struct({
  workspace: Schema.Struct({ id, name?, usageURL }).pipe(optional),   // <- antes obrigatório
  go: Go.pipe(optional),
  budgets: Schema.Array(Budget),
  subscriptions: Schema.Array(Subscription),                           // <- novo, obrigatório
})
```

(O schema importa `Provider` de `./provider`.) Tipos gerados no cliente (`packages/client/src/promise/generated/types.ts`): `UsageLimitsSubscriptionMeter` e `UsageLimitsSubscription`; em `UsageLimitsInfo`, `workspace?` e `subscriptions: Array<UsageLimitsSubscription>`.

### 2.2 Core: `packages/core/src/usage-limits.ts`

`UsageLimits.get()`:
1. Roda em paralelo (`concurrency: "unbounded"`), cada leitura dentro de `Effect.result`: `readConsole()` (lógica original do Console: budgets + Go) e `readSubscription(source)` para cada item de `subscriptionSources`.
2. `subscriptions` são os resultados com sucesso e diferentes de `undefined`. `failure` é a primeira falha, procurando primeiro no Console e depois nas fontes, na ordem da lista.
3. Sem Console e com `subscriptions` vazio: se houve falha, falha com ela (`UnavailableError`, que o handler transforma em 503); se não houve, retorna `undefined` (o endpoint responde `data: null`).
4. Com algum resultado: se houve falha, registra `Effect.logWarning("some usage limits are unavailable", { cause })`. Retorna `{ ...consoleLimits, budgets: consoleLimits?.budgets ?? [], subscriptions }`, sem `workspace` quando o Console não está conectado.

`readSubscription(source)`:
- Usa `integrations.connection.active(Integration.ID.make(source.integration))`. Sem conexão, retorna `undefined`.
- Faz `resolve(connection)`. Erro vira `UnavailableError(error.message)`. Credencial ausente ou diferente de `oauth` retorna `undefined` (API key não tem assinatura).
- Chama `source.read(http, credential)` com `Effect.scoped` e timeout de **15 s** (`new Error("timed out")`). Erros viram `UnavailableError({ message: \`${source.name} is unavailable: ${error.message}\` })`.

`subscriptionSource({ integration, name, request, body, subscription })` faz um GET com `acceptJson`, `filterStatusOk` e `schemaBodyJson(body)`, depois mapeia com `subscription`.

Fontes registradas (`subscriptionSources`):

**GitHub Copilot**: `integration: "github-copilot"`, `name: "GitHub Copilot usage"`
- URL: `https://api.${metadata.enterpriseUrl}/copilot_internal/user` quando `credential.metadata.enterpriseUrl` é string; senão `https://api.github.com/copilot_internal/user`.
- Headers: `Authorization: Bearer ${credential.refresh}` (o token GitHub fica em `refresh`), `User-Agent: opencode`, `X-GitHub-Api-Version: 2025-04-01`.
- Body decodificado (campos extras são ignorados):
  - `CopilotUser = { copilot_plan?, token_based_billing?, quota_reset_date_utc?, quota_reset_date?, quota_snapshots?: Record<string, CopilotSnapshot> }`
  - `CopilotSnapshot = { entitlement, remaining, quota_remaining?, percent_remaining, unlimited, overage_permitted? }`
- Mapeamento (`copilotSubscription`):
  - `reset = Date.parse(quota_reset_date_utc ?? quota_reset_date ?? "")`; entra só se for finito.
  - `unit = token_based_billing ? "AI credits" : "premium requests"`.
  - `providerID: "github-copilot"`, `name: "GitHub Copilot"`, `plan: copilot_plan ?? "unknown"`.
  - `meters`: quotas com `unlimited: true` são descartadas. A ordem põe `premium_interactions` primeiro (sort estável). Para cada quota:
    - `remaining = quota_remaining ?? remaining` (AI credits são fracionários; `remaining` vem arredondado para baixo)
    - `label`: para `premium_interactions`, a `unit` com inicial maiúscula ("AI credits" ou "Premium requests"); para as demais, o próprio `id`
    - `percent = clamp(100 - percent_remaining, 0, 100)`
    - `limited = !overage && remaining <= 0`
    - `resetsAt = reset` (se finito), `used = max(0, entitlement - remaining)`, `total = entitlement`
    - `unit` só em `premium_interactions`
    - `overage = overage_permitted ?? false`

**ChatGPT**: `integration: "openai"`, `name: "ChatGPT subscription usage"`
- URL: `https://chatgpt.com/backend-api/wham/usage`.
- Headers: `Authorization: Bearer ${credential.access}`, `User-Agent: opencode`, e `ChatGPT-Account-Id: ${metadata.accountID}` quando houver.
- Body: `CodexUsage = { plan_type?: string|null, rate_limit?: { limit_reached?, primary_window?: CodexWindow|null, secondary_window?: CodexWindow|null } | null }`, com `CodexWindow = { used_percent, limit_window_seconds, reset_at /* epoch s */ }`.
- Mapeamento (`chatgptSubscription`):
  - `plan = plan_type ?? "unknown"`.
  - `name = plan === "unknown" ? "ChatGPT" : "ChatGPT " + Capitalized(plan)` (ex.: "ChatGPT Plus").
  - `meters` vêm de `primary` e `secondary`, só das janelas presentes: `{ id, label: windowLabel(limit_window_seconds), percent: clamp(used_percent), limited: limit_reached && used_percent >= 100, resetsAt: reset_at*1000, overage: false }`.
  - `windowLabel(s)`: 604800 vira `"Week"`; múltiplo de 86400 vira `"${s/86400}d"`; o resto vira `"${round(s/3600)}h"` (18000 vira `"5h"`).

**Para acrescentar um provider:** inclua um `subscriptionSource(...)` na lista.

### 2.3 Server / Protocol

Não há código novo. O handler `packages/server/src/handlers/usage.ts` já devolve `info ?? null` e mapeia o erro para `ServiceUnavailableError`. O único ajuste foi `packages/server/test/usage.test.ts`, que ganhou `subscriptions: []` no fixture. A descrição OpenAPI do endpoint (protocol) continuou "Return the OpenCode Go allowance and Console budgets…", sem atualização.

### 2.4 TUI: `packages/tui/src/feature-plugins/usage/subscription.tsx` (plugin `opencode.subscription.usage`)

Registrado em `packages/tui/src/plugin/builtins.ts` logo após `SidebarLimit`:
```ts
import SubscriptionUsage from "../feature-plugins/usage/subscription"
… SidebarLimit, SubscriptionUsage, SidebarMcp, …
```

Lógica (`useSubscription(display: "sidebar" | "footer")`):
- `providerID` é o de `local.model.current()?.providerID`.
- `enabled`: com `settings = config.data.subscription_usage?.[id] ?? legacy[id]` (`legacy` mapeia `github-copilot` para `config.data.copilot_usage` e `openai` para `config.data.chatgpt_usage`), vale `(settings?.enabled ?? true) && (settings?.[display] ?? true)`. **Padrão ligado.**
- `createEffect`: se está habilitado e `limits.info() === undefined`, chama `limits.load()` (`useUsageLimits` de `component/usage.tsx`).
- `data.on("session.execution.succeeded")`: se está habilitado e o throttle permite, chama `limits.load(true)`. O throttle é de **1 s**, compartilhado entre sidebar e footer, porque cada resposta gasta da assinatura.
- O memo encontra `limits.info()?.subscriptions.find(s => s.providerID === providerID())`. Sem assinatura, ou com `meters` vazio, não renderiza nada.
- Nível por meter: `danger` se `limited || percent >= 90`; `warning` se `percent >= 75`; senão `ok`. O nível agregado é o pior dos meters.
- Cores: `danger` usa `theme.text.feedback.error.base`, `warning` usa `theme.text.feedback.warning.base`, `ok` usa `theme.text.muted`.

UI:
- Slot `sidebar.content`: título em negrito `{subscription.name}` (`text.base`). Depois, uma linha por meter:
  `"{label}: {round(percent)}% used"` + (se `used` e `total`) `" · {used} / {total}{ unit}"` (Intl `en-US`, 0 casas decimais) + (se `resetsAt`) `" · resets {formatReset(at)}"` em `text.muted`.
  Se `overage && percent >= 100`, mostra também a linha `"Billing overage"` em `text.feedback.warning.base`.
- Slot `prompt.footer` (só com `props.mode === "normal"`): `"{name} {label} {round(percent)}% · {label} {pct}%"`, com `wrapMode="none"`, `flexShrink={0}` e a cor do nível agregado.
  Exemplos: `GitHub Copilot AI credits 3%`, `ChatGPT Plus 5h 3% · Week 17%`.

### 2.5 Config TUI: `packages/tui/src/config/index.tsx`

```ts
subscription_usage: Schema.optional(Schema.Record(Schema.String, Schema.Struct({
  enabled: optional(Boolean) // "Show the subscription's usage while one of the provider's models is selected"
  sidebar: optional(Boolean) // "Show the usage in the sidebar"
  footer:  optional(Boolean) // "Show the usage in the prompt footer"
}))) // "Subscription usage display settings by provider ID, such as `github-copilot` or `openai`"
copilot_usage: { enabled?, sidebar?, footer? }  // "Deprecated: use `subscription_usage.github-copilot`. Removed in the next minor."
chatgpt_usage: { enabled?, sidebar?, footer? }  // "Deprecated: use `subscription_usage.openai`. Removed in the next minor."
```
(As duas chaves deprecated só existiram dentro do fork. No re-port dá para omiti-las; veja a seção 5.)

### 2.6 `/settings` TUI: `packages/tui/src/component/dialog-config.tsx`

Seis linhas novas no array `settings`, inseridas antes de "Window title" (categoria Terminal). Todas com `default: true`, `values: [false, true]` e `labels: ["off","on"]`:

| title | category | path | description | keywords |
|---|---|---|---|---|
| Usage | GitHub Copilot | `subscription_usage.github-copilot.enabled` | Whether AI credit usage shows while a GitHub Copilot model is selected | copilot, credits, premium requests, quota |
| Sidebar | GitHub Copilot | `subscription_usage.github-copilot.sidebar` | Whether Copilot usage shows in the sidebar | copilot, credits, side panel |
| Prompt footer | GitHub Copilot | `subscription_usage.github-copilot.footer` | Whether Copilot usage shows below the prompt | copilot, credits, status line |
| Usage | ChatGPT | `subscription_usage.openai.enabled` | Whether subscription usage (5-hour and weekly) shows while an OpenAI model is selected | openai, codex, chatgpt, rate limit, plus, pro |
| Sidebar | ChatGPT | `subscription_usage.openai.sidebar` | Whether ChatGPT usage shows in the sidebar | openai, codex, side panel |
| Prompt footer | ChatGPT | `subscription_usage.openai.footer` | Whether ChatGPT usage shows below the prompt | openai, codex, status line |

### 2.7 Ocultar `/usage` (Console-only)

`packages/tui/src/app.tsx`, comando `usage.show` ("View usage", slash `usage`), ganha `enabled: false` com o comentário `// Isolated build: /usage shows only OpenCode Console limits, which this build does not offer.`
O teste `packages/tui/test/usage-limits.test.tsx` perdeu o trecho de `/usage` e `/models`+`usage ctrl+u` e ficou com o comentário `// Isolated build: /usage and the model picker's usage shortcut are hidden…`.

### 2.8 `workspace` opcional nos consumidores TS

- `packages/tui/src/component/usage.tsx`: três usos de `info().workspace.name` viram `info().workspace?.name` (descrição "Workspace: …" no `DialogUsage`, `workspace()` em `DialogUsageModel` e o título "… is out of credits" em `useLimitNotice`).
- `packages/app/src/usage/dialog.tsx` (`props.info.workspace && platform.openExternal(...)`) e `limits.ts` (`info.workspace?.name`). Os fixtures em `dialog.stories.tsx`, `dialog.standalone.stories.tsx`, `limits.test.ts` e `machine.test.ts` ganharam `subscriptions: []`.

### 2.9 Testes do fork

`packages/core/test/usage-limits.test.ts`: o helper `read(credential, respond, requests, copilot?, chatgpt?)` faz mock de `Integration.Service`, resolvendo credenciais por `integrationID` (`opencode`, `github-copilot`, `openai`), e de `HttpClient`. Casos:
1. Console: Go + budgets (pré-existente; agora com `subscriptions: []`).
2. Console recusa (403), sem Go nem budgets (`subscriptions: []`).
3. Sem Console: `undefined`.
4. Console falha: `UsageLimits.UnavailableError`.
5. **"reads the GitHub Copilot plan's AI credits with the stored GitHub token"**: verifica o request `https://api.github.com/copilot_internal/user` com `Bearer gho_copilot`; a quota `chat` unlimited é descartada; o meter `premium_interactions` sai como `{label:"AI credits", percent≈3.2, used≈795.7, total:25000, unit:"AI credits", overage:true, limited:false, resetsAt}`.
6. **"asks a GitHub Enterprise Copilot sign-in's own API host"**: `metadata.enterpriseUrl: "ghe.example.com"` gera a URL `https://api.ghe.example.com/copilot_internal/user`.
7. **"reports a GitHub Copilot quota lookup that fails as unavailable"**: 401 e nenhuma outra fonte resultam em falha `UnavailableError`.
8. **"reads the ChatGPT subscription's 5-hour and weekly Codex windows"**: verifica a URL, `Bearer chatgpt-access` e `chatgpt-account-id: acct_1`; resultado `{name:"ChatGPT Plus", plan:"plus", meters:[{id:"primary",label:"5h",percent:3,…resetsAt:1793731306000},{id:"secondary",label:"Week",percent:17,…}]}`.
9. **"has no ChatGPT subscription usage for an OpenAI API key"**: credencial `key` dá `undefined` e **nenhum request**.
10. **"keeps the subscriptions that answer when another one fails"**: ChatGPT 401 e Copilot ok resultam em `{budgets:[], subscriptions:[{github-copilot, "GitHub Copilot", "individual", meters:[]}]}`.

Não há testes para o plugin TUI `subscription.tsx`.

---

## 3. Mapeamento para o upstream TS (`dev`)

| Arquivo do fork | Em `dev` | Situação / adaptação |
|---|---|---|
| `packages/schema/src/usage-limits.ts` | Existe, **idêntico à base** | Reaplicar 2.1 sem mudanças. |
| `packages/core/src/usage-limits.ts` | Existe e foi **alterado** | `dev` acrescentou `ProviderRefresh.Service` (o `announce(workspaceID)` pede reload do provider `opencode` quando aparece Go, no máximo 1×/min) e trocou `readBudgets` para `ConsoleAccess.request(...)`; `node.deps` agora inclui `ProviderRefresh.node`. **Adaptação:** mover o corpo atual de `get` para `readConsole` sem mudar nada (manter o `announce`, o timeout de 15 s do Console e `credential.type === "external"`), e criar o novo `get` agregador, `readSubscription`, `subscriptionSource` e `subscriptionSources` como em 2.2. Atualizar o docstring de `Interface.get`. Importar `Result` e `Scope` de `effect`. |
| `packages/core/test/usage-limits.test.ts` | Existe; helper renomeado para `withLimits(credential, respond, { requests, refreshes }, body)` com mock de `ProviderRefresh` | Estender `withLimits` com `copilot?` e `chatgpt?` em `input`, e um mapa `credentials` por `integrationID` em `active`/`resolve`. Portar os casos 5–10 e acrescentar `subscriptions: []` nos `toEqual` existentes. |
| Copilot: URL / enterprise | `dev` tem `packages/core/src/plugin/provider/github-copilot.ts` com `userURL(enterprise)` (não exportado, usa `normalizeDomain`) e grava `metadata.enterpriseUrl` já normalizado; token GitHub em `refresh` (`refresh: access`) | Preferir **exportar e reutilizar `userURL`** em vez de duplicar a URL. O comportamento (`api.<domínio>`) é o mesmo. |
| ChatGPT: credencial | `dev` `plugin/provider/openai.ts` considera ChatGPT só se `credential.type==="oauth"` e `methodID ∈ {browser, headless}`; `metadata.accountID` mantido | Recomendado filtrar também por `methodID` (browser/headless), para alinhar com o plugin. Verificar se `connection.resolve` renova o `access` expirado (ver Riscos). |
| `packages/server/src/handlers/usage.ts` | Existe, igual | Nada a fazer. |
| `packages/server/test/usage.test.ts` | Existe | Acrescentar `subscriptions: []` no fixture `limits`. |
| `packages/protocol/src/groups/usage.ts` | Existe | Opcional: atualizar a `description` para mencionar as provider subscriptions. Depois rodar `bun run generate` em `packages/client`, que regenera `packages/client/src/promise/generated/types.ts`, o OpenAPI e os tipos Rust do `cli-rs` (`crates/api-types/src/types.rs`, `crates/api/src/generated/methods.rs`). **Não editar arquivos gerados à mão.** |
| `packages/client/src/promise/generated/types.ts` | Gerado | Via `bun run generate`. |
| `packages/tui/src/feature-plugins/usage/subscription.tsx` | **Não existe** | Recriar como em 2.4. As APIs usadas continuam em `dev`: `Plugin.define`/`context.ui.slot` com `append: "sidebar.content"` / `"prompt.footer"` (veja `feature-plugins/sidebar/limit.tsx`), `useUsageLimits()` com `info()`/`load(refresh)` em `component/usage.tsx`, `useData().on("session.execution.succeeded")`, `useLocal().model.current()`, `useConfig().data`, `formatReset` em `util/usage-limits.ts:86`. |
| `packages/tui/src/plugin/builtins.ts` | Existe (lista mudou: tem `Latex`, `Merman`, `Storybook` condicional, `DiffViewer`) | Inserir `SubscriptionUsage` após `SidebarLimit`. |
| `packages/tui/src/config/index.tsx` | Existe (campos `highlights`, `mouse`, `cursor` no fim) | Acrescentar `subscription_usage` antes de `cursor`. Sugestão: **não** recriar `copilot_usage`/`chatgpt_usage` (só existiram no fork); se quiser manter compatibilidade com configs existentes, recriar com a descrição "Deprecated…". |
| `packages/tui/src/component/dialog-config.tsx` | Existe (`export const settings: Setting[]` na linha 30) | Acrescentar as 6 linhas de 2.6. Também é preciso acrescentá-las ao `SETTINGS` do `cli-rs`, porque um teste de paridade compara as duas tabelas (ver 4.1). |
| `packages/tui/src/component/usage.tsx` | Existe, reescrito (Go windows, alerts) | Trocar `workspace.name` por `workspace?.name` nas linhas 112, 177 e 320 de `dev`. Atenção: `useUsageAlerts` (l. 254) recarrega em `session.execution.succeeded` sempre que `limits.info()` é truthy, o que agora inclui o caso "só assinaturas". É inofensivo (vira um reload duplicado; o throttle do plugin não o cobre). |
| `packages/tui/src/component/prompt/index.tsx:1767` | `if (selected && limits.served(...) && info()===undefined) load()` | Não precisa mexer. |
| `packages/tui/src/app.tsx` | Comando `usage.show` nas linhas ~1012–1020 | Reaplicar `enabled: false` com o comentário (decisão do build isolated). |
| `packages/tui/src/component/dialog-model.tsx` | Não tem mais nenhuma referência a usage/`model.dialog.usage` (a keybind continua em `config/keybind.ts:168`, mas nenhum comando a usa no TS) | A parte `hidden: true` de `2e5adb6ff4` **não se aplica mais**. |
| `packages/tui/test/usage-limits.test.tsx` | Existe | Remover o trecho de `/usage` (se ainda existir no formato novo) e manter o comentário. |
| `packages/tui/test/util/usage-limits.test.ts` | Existe | Acrescentar `subscriptions: []` ao helper `info`. |
| `packages/app/src/usage/*` | **Apagado** no upstream (o desktop agora é Rust) | Não se aplica. O equivalente está em `packages/desktop/plugins/usage/*.js` (ver 4.2). |

Outros consumidores de `info.workspace` em `dev` que quebram com `workspace` opcional: `packages/desktop/plugins/usage/limits.js:324` (mas `parseInfo` já devolve `null` sem workspace, então é seguro) e os três pontos Rust da seção 4.1.

---

## 4. Plano de port para Rust

### 4.0 O que **não** se aplica ao Rust

- A leitura das APIs do GitHub e do ChatGPT e a agregação ficam **só no server TS** (`packages/core`). Tanto `cli-rs` quanto o desktop Rust consomem `GET /api/experimental/usage/limits` via HTTP. Não há nada a portar para lá.
- `packages/ai-rs`: não se aplica. O port do `@opencode/ai` não participa de usage limits.

### 4.1 `packages/cli-rs` (TUI nativa)

Estado atual em `dev`:
- Tipos gerados: `crates/api-types/src/types.rs:13792-13885` (`UsageLimitsInfo { workspace: UsageLimitsInfoWorkspace, go: Option<..>, budgets }`). Endpoint: `client.experimental_usage_limits`.
- Store: `crates/store/src/location.rs` (`Catalog::UsageLimits`, `usage_limits: Option<Option<UsageLimitsInfo>>`) já invalida em `CredentialUpdated`, `CredentialSwitched` e `IntegrationUpdated`; `crates/store/src/driver/requests.rs:1035`.
- `crates/tui/src/local.rs`: `load_usage(refresh)` (l. 290), `usage()` (l. 434), `load_served_usage()` (l. ~461, carrega só quando o Console serve o modelo).
- `crates/tui/src/features/events.rs:213-219`: em `SessionExecutionSucceeded` da sessão aberta, com `usage()` igual a `Some(Some(_))`, chama `load_usage(true)`.
- Plugins nativos: `crates/tui/src/plugins/sidebar_limit.rs` (modelo de surface `slot::SIDEBAR_CONTENT`), `plugins/prompt_footer.rs` (footer interno do upstream, complexo), registro em `plugins/host.rs::builtins()` (l. ~1366). A ABI `abi::Read` (`crates/plugin-abi/src/lib.rs:2676`) expõe `limits()`, `model()`, `providers()` e `setting(name)`; o host responde nomes conhecidos em `plugins/host.rs:1097+` (ex.: `session.footer_cost`).
- Config: `crates/local/src/cli_config.rs` (macros `section!`, `Info { … experimental: IndexMap<String,bool>, mouse, cursor }`).
- Settings: `crates/tui/src/dialogs/settings.rs` (`SETTINGS`, `toggle(title, category, path, description, default, keywords)`), com o teste de paridade `crates/tui/tests/all/settings.rs::settings_table_matches_the_typescript_table` (compara com o oracle TS `parity/oracle/E.18a-settings.ts`).
- `/usage`: `crates/tui/src/dialogs/model.rs:768` registra `command("usage.show", …).palette().slash(slash("usage", &[]))`; o toast "Running low" em `model.rs:861` tem a ação "View usage".

Passo a passo:

1. **Regenerar os tipos.** Depois de mudar o schema TS, rodar `bun run generate` em `packages/client`, o que regenera `api-types`. Resultado esperado: `UsageLimitsInfo.workspace: Option<UsageLimitsInfoWorkspace>`, `subscriptions: Vec<UsageLimitsSubscription>`, e as structs `UsageLimitsSubscription` e `UsageLimitsSubscriptionMeter`. Verificar também `crates/plugin/src/script/opencode-plugin.d.ts` e `crates/plugin-abi/schema/v2.json` (referenciam `UsageLimits.Info`) e regenerá-los pelo script correspondente, se forem gerados.
2. **Corrigir os usos de `workspace`:**
   - `crates/tui/src/dialogs/usage.rs:274`: `info.workspace.as_ref().and_then(|w| w.name.as_ref())`
   - `crates/tui/src/dialogs/usage_model.rs:25` e `crates/tui/src/routes/session/messages/errors.rs:313`: `.and_then(|info| info.workspace.and_then(|w| w.name))`
   - Fixtures/testes que constroem `UsageLimitsInfo` (`crates/tui/tests/all/*.rs`, `crates/store/tests/all/*.rs`, `parity/fixtures/E.16/usage*.json`): acrescentar `subscriptions: vec![]` e `workspace: Some(..)`.
3. **Config:** em `crates/local/src/cli_config.rs`, criar `section!(SubscriptionUsage { enabled: bool, sidebar: bool, footer: bool })` e acrescentar `subscription_usage: IndexMap<String, SubscriptionUsage>` em `Info`, no mesmo lugar do TS. Se a compatibilidade for mantida, acrescentar também `copilot_usage` e `chatgpt_usage` (opcional).
4. **Settings:** em `crates/tui/src/dialogs/settings.rs`, acrescentar as 6 `toggle(...)` de 2.6 na **mesma posição** do TS (antes de "Window title"), com default `true`. Confirmar que a escrita de paths com chave dinâmica (`["subscription_usage","github-copilot","enabled"]`) funciona no writer do `cli.json`. Critério: o teste de paridade de settings passa.
5. **Leitura do setting pelo plugin:** em `crates/tui/src/plugins/host.rs::setting(name)`, responder `subscription_usage.<provider>.<display>` com `Value::Bool(enabled && display)` a partir de `self.tui.config().info` (com fallback legacy, se mantido). Como alternativa, o plugin pode ser um builtin com acesso direto ao `Tui`. Seguir o padrão de `FOOTER_COST` (constante, por causa do teste `api-types/tests/event_names.rs`).
6. **Carregamento:** em `crates/tui/src/local.rs`, generalizar `load_served_usage()` para também carregar (`load_usage(false)` quando `usage().is_none()`) se o provider selecionado for `github-copilot` ou `openai` e o setting estiver habilitado. Uma forma é perguntar "o provider tem assinatura conhecida": manter uma lista `SUBSCRIPTION_PROVIDERS = ["github-copilot","openai"]`, ou carregar sempre e decidir pela presença em `subscriptions`. O reload pós-resposta já existe em `features/events.rs:213` (exige `Some(Some(_))`, o que vale também com só assinaturas). Não é preciso throttle: há um único ponto de reload.
7. **Novo plugin** `crates/tui/src/plugins/subscription_usage.rs`, id `"opencode.subscription.usage"`. Declarar em `plugins/mod.rs` e registrar em `host.rs::builtins()` logo após `sidebar_limit`.
   - Helper `fn subscription(read) -> Option<(UsageLimitsSubscription, Level)>`: `read.limits()?` e `read.model()?`, depois `subscriptions.iter().find(|s| s.provider_id == model.provider_id)`, ignorando `meters` vazios. Nível: `Danger` se `limited || percent >= 90`; `Warning` se `>= 75`; senão `Ok`.
   - Surface `Place::Slot(Placement::append(slot::SIDEBAR_CONTENT))`, com o mesmo gating de `changed` que `sidebar_limit.rs`: `Node::column` com `Span::new(name).fg("text.base").bold()` e uma linha por meter, com o mesmo texto de 2.4 (`"{label}: {pct}% used · {used} / {total} {unit} · resets {format_reset}"`, o trecho de reset em `"text.muted"`) e a linha `"Billing overage"` em `"text.feedback.warning.base"`. Cores: `"text.feedback.error.base"`, `"text.feedback.warning.base"`, `"text.muted"`. `format_reset` já existe em `crates/tui/src/dialogs/usage.rs` (usado em `model.rs:851`). Formatar números com separador de milhar `en-US` e sem decimais (`1,234`).
   - Surface `Place::Slot(Placement::append(slot::PROMPT_FOOTER))`: só em modo normal (ver como `SlotInput`/`PromptInput` informam o modo em `prompt_footer.rs`), uma linha `Wrap::None`: `"{name} {label} {pct}% · …"`. Atenção à largura: o `prompt_footer.rs` do upstream calcula a largura disponível (`NARROW = 60`). Verificar se o slot `prompt.footer` aceita um segundo append sem quebrar o layout; se não, integrar como segmento no `prompt_footer.rs`.
   - Ler os settings via `read.setting("subscription_usage.<id>.sidebar|footer")`. Ausente equivale a `true`.
8. **Ocultar `/usage` (build isolated):** em `crates/tui/src/dialogs/model.rs:768`, remover `.palette().slash(slash("usage", &[]))` do `usage.show`, ou deixar o comando fora da lista. Avaliar também a ação "View usage" do toast em `model.rs:861` (só aparece com budgets do Console, então pode ficar). Atenção aos testes de paridade `parity/fixtures/E.16/usage*.json` e aos testes que abrem `/usage`.
9. **Testes** (`crates/tui/tests/all/`): um teste novo com `UsageLimitsInfo` sem workspace e com uma assinatura `github-copilot` e outra `openai`, verificando:
   - com modelo `github-copilot` selecionado, a sidebar mostra "GitHub Copilot" e "AI credits: 3% used · 796 / 25,000 AI credits · resets …";
   - o footer mostra "GitHub Copilot AI credits 3%";
   - trocando para `openai`, aparece "ChatGPT Plus 5h 3% · Week 17%";
   - com `subscription_usage.openai.footer=false`, o footer some e a sidebar continua;
   - um modelo de outro provider não mostra nada.

Critérios de aceite (cli-rs): compila com os tipos regenerados; `/usage` continua funcionando quando há workspace e não quebra sem ele; o teste de paridade de settings passa; os testes novos passam; nenhuma regressão nos fixtures E.16.

### 4.2 `packages/desktop` (Rune)

Estado atual em `dev`:
- `plugins/usage/` (plugin JS em VM: `init.js`, `limits.js`, `machine.js`, `view.js`): diálogo "Usage" (Go + budgets) e publicação do Go meter no model picker via `Models.SetGoUsage(go)`. `limits.parseInfo` devolve `null` sem `workspace`, o que equivale a "não conectado".
- `crates/opencode-ui/src/go_meter.rs`: parser em streaming do campo `go` (`parse_go_usage_bytes`), mais trigger e popover do Go meter.
- `crates/opencode-pickers/src/workspace.rs` (~l. 340-352): Go meter no header do grupo OpenCode do seletor de modelos. Publicação em `apps/desktop/src/plugin_host/bridge/cx.rs:184` (`Request::SetGoUsage`) e `bridge/requests/dispatch.rs:504`.
- `features/settings/src/pages/go_usage.rs` + `jobs.rs:469` (`LoadGoUsage`): popover do Go na linha do provider em Settings → Providers (`pages/providers.rs`).
- `features/connect/src/usage_limit.rs`: diálogo **reativo** do upstream para "ChatGPT usage limit" (aberto em `session.step.failed` com `provider.chatgpt-limit`). Não mostra percentuais; complementa, mas não substitui.

Sem TUI sidebar e sem prompt footer, os equivalentes naturais são: (a) meter no header do grupo do provider no model picker, (b) popover na linha do provider em Settings → Providers.

Passo a passo:
1. **Robustez com o schema novo:** confirmar que `limits.parseInfo` (JS) e `go_meter::parse_go_usage_bytes` toleram `workspace` ausente e o campo `subscriptions`. O primeiro devolve `null`, então o diálogo diz "não conectado", o que é correto para o build isolated. O segundo só lê `go`. Nenhuma mudança obrigatória.
2. **Parser:** criar `crates/opencode-ui/src/subscription_meter.rs`, irmão de `go_meter.rs`, com `SubscriptionUsage { provider_id, name, plan, meters: Vec<Meter{ id, label, percent, limited, resets_at: Option<i64>, used, total, unit, overage }> }` e `parse_subscriptions_bytes(&[u8]) -> Vec<SubscriptionUsage>` (serde a partir de `data.subscriptions`). Nível com as mesmas regras (≥90 ou `limited` é danger, ≥75 é warning).
3. **Model picker:** em `crates/opencode-pickers/src/workspace.rs`, renderizar no header dos grupos `github-copilot` e `openai` um trigger compacto (reutilizar o visual de `go_meter::trigger`: barra com o maior percentual) e um popover com uma linha por meter: `"{label}: {pct}% used · {used} / {total} {unit} · resets {…}"`, mais "Billing overage". A publicação dos dados pode seguir o padrão do Go:
   - **Opção A** (alinhada ao upstream): no plugin JS `plugins/usage/init.js`, depois do fetch, chamar um novo serviço `Models.SetSubscriptionUsage(list)`, o que exige acrescentar `Request::SetSubscriptionUsage` em `apps/desktop/src/plugin_host/bridge/cx.rs` e `requests/dispatch.rs` e o estado em `plugin_host/mod.rs` (como `SetGoUsage` nas l. 196/343). Atenção: hoje `init.js` só busca limites quando o Console serve algum modelo (`servedProviders`), então é preciso ampliar a condição para os providers `github-copilot`/`openai` conectados. Também é preciso parsear `subscriptions` em `limits.js` **antes** do `return null` por falta de workspace.
   - **Opção B:** job nativo Rust no app que busca `/api/experimental/usage/limits` ao abrir o picker.
4. **Settings → Providers:** em `features/settings/src/pages/`, criar `subscription_usage.rs` (cópia adaptada de `go_usage.rs`: estado por servidor com geração, `load`, `invalidate`, `apply_loaded`, overlay id próprio) e um request `LoadSubscriptionUsage` em `jobs.rs`, ao lado de `LoadGoUsage` e reutilizando a mesma URL. Mostrar o trigger na linha do provider conectado em `pages/providers.rs`.
5. **Toggles:** o desktop tem settings próprios. Se quiser paridade com `subscription_usage.<provider>.enabled`, acrescentar um toggle em `pages/general.rs` ou `providers.rs`. Opcional: a config da TUI (`cli.json`) não é a mesma do desktop.
6. **Refresh:** reler após `session.execution.succeeded` / `session.step.finished` (o plugin JS já observa sessões via `Sessions.RoutedChanged`) e ao abrir o picker. Invalidar em `credential.*` / `integration.updated` (mesma lógica do Go em `jobs.rs:634/646`).
7. **"/usage" no desktop:** o comando de paleta "View usage" (`plugins/usage/init.js`, `PALETTE_ORDER = 560`) é Console-only. Para o build isolated, desabilitar o plugin `usage` por padrão, ou não registrar o comando quando `parseInfo` der `null`.

Critérios de aceite (desktop): com o server retornando `{budgets:[], subscriptions:[copilot, chatgpt]}`, o picker mostra os meters nos grupos GitHub Copilot e OpenAI com as cores corretas; Settings → Providers mostra o popover; nada quebra no caso Console/Go; os guardrails (`pwsh scripts/guardrails.ps1` em `packages/desktop`) passam.

---

## 5. Riscos e dúvidas em aberto

1. **Endpoints não documentados.** `copilot_internal/user` e `chatgpt.com/backend-api/wham/usage` são internos e podem mudar sem aviso. Os schemas são tolerantes (campos opcionais, extras ignorados), mas uma mudança estrutural faz a fonte falhar (o 503 só ocorre se nenhuma outra fonte responder).
2. **Token ChatGPT expirado.** O fork usa `credential.access` direto. É preciso confirmar se `Integration.connection.resolve` em `dev` renova o OAuth do `openai` (o refresh fica em `plugin/provider/openai.ts`). Se não renovar, a leitura volta 401 depois que o token expira, até o provider renová-lo por outro caminho.
3. **Filtro do método ChatGPT.** O fork aceita qualquer credencial `oauth` do `openai`. O upstream considera ChatGPT só com `methodID` browser/headless. Recomendo alinhar.
4. **`workspace` opcional é breaking no schema público.** Afeta o cliente TS gerado, o `cli-rs` (`api-types`), o plugin ABI (`UsageLimitsInfo` em `opencode-plugin.d.ts`/`v2.json`) e plugins de terceiros. Como o endpoint é `/api/experimental`, é permitido, mas todos os consumidores Rust precisam ser regenerados e ajustados juntos.
5. **Semântica de `info()`.** Antes, "`info` truthy" significava "conectado ao Console". Agora pode ser truthy só com assinaturas. Revisar `useUsageAlerts`, `DialogUsage` ("No limits apply…" apareceria sem Console), o `unlimited()` de `useUsageLimits` (exige `servedByConsole`, então ok) e, no Rust, `features/events.rs` e `dialogs/usage.rs`. Ocultar `/usage` mitiga no build isolated.
6. **Config legacy `copilot_usage`/`chatgpt_usage`.** Só existiram no fork. Decidir se vale manter o fallback (o usuário do fork pode tê-las no `tui.json`/`cli.json`) ou migrar e remover.
7. **Footer no cli-rs.** O `prompt_footer.rs` nativo ocupa a linha com cálculo de largura. Um segundo `append` no slot pode competir por espaço; talvez seja preciso integrar como segmento do footer existente.
8. **Paridade de settings.** Acrescentar as 6 linhas em só um dos lados quebra `settings_table_matches_the_typescript_table`. Os dois devem mudar juntos.
9. **`hidden: true` no picker** (`2e5adb6ff4`): a parte em `dialog-model.tsx` já tinha sido perdida em `isolated-backup`, e o TS de `dev` não tem mais esse atalho. No `cli-rs`, o equivalente seria a ação "View usage" do toast de limite (Console-only; aparece só com budgets).
10. **Throttle de 1 s** (TS): existe porque sidebar e footer escutam o mesmo evento. No Rust, com um único reload em `events.rs`, não é necessário. No TS, `useUsageAlerts` faz um reload a mais, o que é aceitável.
