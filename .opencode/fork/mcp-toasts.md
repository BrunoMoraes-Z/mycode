# Fork: toasts de falha de MCP opt-in via `/settings`

Commit de origem: `84df5c7ed5` — `feat(tui): make MCP failure toasts opt-in through /settings`
(o único commit em `dev..isolated-backup` que toca `mcp_failure_toast`; `git log -S mcp_failure_toast`).

Arquivos tocados (3 arquivos, +15/−1):

- `packages/tui/src/app.tsx`
- `packages/tui/src/component/dialog-config.tsx`
- `packages/tui/src/config/index.tsx`

Nenhum teste foi adicionado ou alterado pelo commit.

---

## 1. Resumo e motivação

O upstream mostra um toast sempre que um servidor MCP da location padrão entra no estado `failed` ou `needs_auth`.
Com um servidor MCP quebrado de forma permanente (binário ausente, `spawn ENOENT` etc.), o toast de erro
`MCP server failed: <nome>` aparece **a cada inicialização** da TUI e incomoda.

O fork mantém o toast de `needs_auth`, porque o usuário pode agir sobre ele, mas passa a mostrar o toast de
`failed` **apenas se o usuário ligar a opção**. Essa opção é a nova chave booleana `mcp_failure_toast` do
`cli.json` (config da TUI), exposta no diálogo `/settings`, categoria **Alerts**, com o título **"MCP failures"** e
**desligada por padrão**.

---

## 2. Comportamento exato implementado

### 2.1 Schema da config — `packages/tui/src/config/index.tsx`

Campo novo em `export const Info = Schema.Struct({...})`, inserido logo **depois de `mouse`** (no fork, antes do
`subscription_usage`, que é de outra feature do fork):

```ts
  mouse: Schema.optional(Schema.Boolean).annotate({ description: "Enable terminal mouse capture" }),
  mcp_failure_toast: Schema.optional(Schema.Boolean).annotate({
    description: "Show a toast when an MCP server fails to start or connect. Off by default",
  }),
```

- Chave JSON: `mcp_failure_toast`, no nível raiz do `cli.json` (`https://opencode.ai/v2/cli.json`).
- Tipo: `boolean`, opcional. Ausente equivale a `false`.
- O `Resolved` não foi alterado. A chave passa por `Omit<Info, ...>`, então `config.data.mcp_failure_toast` tem o
  tipo `boolean | undefined`.
- `packages/cli/src/config/schema.ts` faz spread de `Config.Info.fields`, então o JSON Schema publicado de
  `cli.json` herda a chave automaticamente.

### 2.2 Linha no `/settings` — `packages/tui/src/component/dialog-config.tsx`

Entrada nova no array `export const settings: Setting[]`, logo **depois de "Release highlights"** (último item da
categoria Alerts):

```ts
  {
    title: "MCP failures",
    category: "Alerts",
    path: ["mcp_failure_toast"],
    description: "Whether a toast is shown when an MCP server fails",
    default: false,
    values: [false, true],
    labels: ["off", "on"],
    keywords: ["mcp", "server error", "notification", "toast"],
  },
```

- Os textos de UI são exatamente: título `MCP failures`, categoria `Alerts`, descrição
  `Whether a toast is shown when an MCP server fails` e rótulos `off`/`on`.
- A busca no diálogo e na paleta acha a linha por `mcp`, `server error`, `notification` e `toast`, além do título.
- O mecanismo genérico do diálogo persiste a escolha em `cli.json` pelo `path`, sem código adicional.

### 2.3 Gate do toast — `packages/tui/src/app.tsx`

Dentro do `createEffect` que percorre `data.location.mcp.server.list()` (bloco "Toast once when an MCP server
enters a failed or needs-auth state"):

```ts
      if (status.status === "needs_auth")
        toast.show({ variant: "warning", title: "MCP server needs authentication", ... })
      // Isolated build: failure toasts are opt-in through /settings, since a broken MCP server repeats them on every start.
      else if (config.data.mcp_failure_toast === true)
        toast.show({
          variant: "error",
          title: `MCP server failed: ${server.name}`,
          message: "Run /mcps to view details.",
          action: { label: "Open MCP servers", run: () => keymap.dispatch("mcp.list") },
        })
```

Semântica e edge cases, que precisam ser preservados no port:

1. **O padrão é desligado.** Só `=== true` liga o toast. `undefined`, `false` ou config inválida não mostram nada.
2. **`needs_auth` não muda.** O toast de warning continua sempre ligado e não depende da chave.
3. **A deduplicação continua sendo marcada mesmo quando o toast é suprimido.** `mcpAlerted[server.name] = status.status`
   roda **antes** do `if/else`. Consequências:
   - Se o usuário liga a opção com um servidor que já está `failed`, **nenhum toast retroativo** aparece. O
     `createEffect` roda de novo, porque passa a rastrear `config.data`, mas encontra `mcpAlerted[name] === "failed"`
     e faz `continue`.
   - O toast aparece na próxima transição para `failed`: depois que o servidor sai de `failed`/`needs_auth` (a
     entrada é apagada) ou passa de `needs_auth` para `failed`, ou na próxima inicialização da TUI.
   - Desligar a opção não afeta toasts que já estão na tela.
4. **Reatividade.** No Solid, `config.data.mcp_failure_toast` só vira dependência do effect quando o ramo `else` é
   avaliado. Isso não muda o resultado por causa do item 3.
5. **Escopo.** Só a location padrão (`data.location`) gera toasts. As outras locations nunca geraram.
6. A sidebar (`plugins/sidebar_mcp`), o diálogo `/mcps` e o `/status` continuam mostrando o estado `failed`. Só o
   toast foi alterado.

### 2.4 Testes

O commit não tem testes. Para refazer a mudança, convém adicionar estes testes (ver §3 e §4):

- Com `mcp_failure_toast` ausente, um servidor `failed` não mostra `MCP server failed: <nome>`.
- Com `mcp_failure_toast: true`, o toast aparece com o título, a mensagem e a ação acima.
- `needs_auth` mostra o toast nos dois casos.

---

## 3. Mapeamento para o upstream TS novo (`dev`, 9605bd3eac)

Os três arquivos existem com o mesmo caminho, e o código afetado está praticamente **idêntico**, então o patch
reaplica quase literalmente.

| Arquivo (fork) | Em `dev` | Adaptação |
|---|---|---|
| `packages/tui/src/config/index.tsx` | Existe. `Info` termina em `animations`, `highlights`, `mouse`, `cursor` (linhas ~257-263). | Inserir `mcp_failure_toast` entre `mouse` e `cursor`. Manter essa ordem, porque o Rust copia a ordem do schema (ver §4.1). |
| `packages/tui/src/component/dialog-config.tsx` | Existe. A categoria Alerts tem `Notifications`, `Sounds`, `Volume` e `Release highlights`, seguida de `Window title` (Terminal). | Inserir a entrada depois de `Release highlights` e antes de `Window title`. Em `dev` não existe a linha "Usage / GitHub Copilot" do fork, então o vizinho seguinte agora é `Window title`. |
| `packages/tui/src/app.tsx` | Existe. O bloco `mcpAlerted` está nas linhas ~575-604, com o `else` sem condição na linha ~597. | Trocar `else` por `else if (config.data.mcp_failure_toast === true)` e manter o comentário `// Isolated build: ...`. `config` já está em escopo (é usado logo abaixo em `copyOnSelectEnabled`). |

Também precisam de ajuste por causa da paridade TS↔Rust (ver §4.3):

- `packages/cli-rs/parity/scenarios/E.1/mcp-toast.app.ts` espera `until: "MCP server failed: github"` com a config
  padrão. Com a mudança, esse toast deixa de aparecer nos **dois** lados, e o cenário trava até dar timeout. É preciso
  adicionar `config: { mcp_failure_toast: true }` ao `defineApp` (o campo existe em `parity/lib/app.ts:88`) e
  regravar `parity/fixtures/E.1/mcp-toast.app.json` (a gravação inclui o bloco `"config"`).
- `packages/cli-rs/parity/oracle/E.18a-settings.ts` importa o array `settings` do TS. O teste Rust
  `settings_table_matches_the_typescript_table` exige que a tabela Rust tenha a mesma linha, na mesma posição.
- Fixtures visuais do diálogo de settings (`settings_dialog_matches_typescript`, `parity/component/E.18*`) podem
  mudar se o recorte gravado incluir a categoria Alerts. Nesse caso, regravar com `bun run fixtures` (em
  `packages/cli-rs`).
- Documentação (opcional): `services/site/src/docs/content/cli/config.mdx`, se o fork quiser documentar a chave. O
  JSON Schema publicado vem de `packages/cli/src/config/schema.ts`.

Não há equivalente em `packages/app`, `gui-plugins` ou `session-ui`, que foram removidos. O commit nunca os tocou.

---

## 4. Plano de port para Rust

### 4.1 `packages/cli-rs` (TUI nativo "opencode-native") — **necessário**

O cli-rs já tem um equivalente 1:1 do comportamento do upstream:

- Toast: `packages/cli-rs/crates/tui/src/features/events.rs`, `fn mcp_toasts(tui: &Tui)` (linha ~261), chamada por
  `pub fn sync` quando a location padrão muda. A deduplicação usa `Events::alerted: RefCell<HashMap<String, &'static str>>`.
  O código atual:
  ```rust
  if tui.events.alerted.borrow_mut().insert(name.clone(), status) == Some(status) { continue; }
  let toast = if status == "needs_auth" {
      ToastOptions::new(Variant::Warning, format!("Connect \"{name}\" to use its tools."))
          .title("MCP server needs authentication")
  } else {
      ToastOptions::new(Variant::Error, "Run /mcps to view details.").title(format!("MCP server failed: {name}"))
  };
  tui.toasts.show(toast.action("Open MCP servers", ...));
  ```
- Config: `packages/cli-rs/crates/local/src/cli_config.rs`, macro `section!(Info { ... animations: bool, highlights: bool, mouse: bool, cursor: Cursor })`.
  O cabeçalho do arquivo diz que **chaves desconhecidas são ignoradas** e que é preciso **preservar a ordem dos
  campos do schema**.
- Settings: `packages/cli-rs/crates/tui/src/dialogs/settings.rs`, `pub const SETTINGS: &[Setting]`, com os helpers
  `toggle(title, category, path, description, default, keywords)`.
- Exemplo de leitura de uma flag booleana: `features/highlights.rs:46`
  `tui.settings.info().highlights.unwrap_or(true)`.

Passo a passo:

1. **Config (`crates/local/src/cli_config.rs`).** Adicionar `mcp_failure_toast: bool` ao `section!(Info {...})` entre
   `mouse` e `cursor`:
   ```rust
       mouse: bool,
       mcp_failure_toast: bool,
       cursor: Cursor,
   ```
   Isso é **obrigatório**. `CliConfig::update_value` decodifica a config para `Info` e depois faz `to_value()`.
   Sem o campo, a chave seria descartada no decode. A escrita no texto JSONC ainda poderia acontecer, mas o `Info`
   devolvido e o `tui.settings` nunca veriam `true`.
   *Critério de aceite:* `Info::decode(&json!({"mcp_failure_toast": true}))` devolve `Some` com o campo `Some(true)`,
   e `{"mcp_failure_toast": "yes"}` devolve `None`, como no TS, em que um valor inválido invalida o documento.
2. **Teste de interop (`crates/local/tests/all/config_interop.rs`).** No corpus do teste de decode, junto da linha
   `{"animations": false, "highlights": true, "mouse": false, ...}`, adicionar `{"mcp_failure_toast": true}` e
   `{"mcp_failure_toast": 1}`. O oráculo TS precisa produzir a mesma saída que o Rust.
3. **Linha de settings (`crates/tui/src/dialogs/settings.rs`).** Logo depois de `toggle("Release highlights", ...)`:
   ```rust
       toggle(
           "MCP failures",
           "Alerts",
           &["mcp_failure_toast"],
           "Whether a toast is shown when an MCP server fails",
           false,
           &["mcp", "server error", "notification", "toast"],
       ),
   ```
   *Critério de aceite:* `cargo test -p opencode-tui --test all settings::settings_table_matches_the_typescript_table`
   passa, depois de aplicar também a mudança TS do §3. As linhas exclusivas do Rust (`session.footer_cost`,
   `terminal.spinner`) continuam filtradas.
4. **Gate (`crates/tui/src/features/events.rs`, `mcp_toasts`).** Manter a deduplicação antes do gate, como no TS:
   ```rust
   if tui.events.alerted.borrow_mut().insert(name.clone(), status) == Some(status) { continue; }
   // Isolated build: failure toasts are opt-in through /settings, since a broken MCP server repeats them on every start.
   if status == "failed" && !tui.settings.info().mcp_failure_toast.unwrap_or(false) { continue; }
   ```
   Para evitar clonar `Info` a cada servidor, ler a flag uma vez antes do loop, por exemplo com
   `tui.settings.config().info.mcp_failure_toast == Some(true)`.
   *Critérios de aceite:*
   - Sem a chave, um servidor `failed` não mostra toast e continua aparecendo na sidebar e em `/mcps`.
   - Com `true`, mostra `MCP server failed: <nome>`, a mensagem `Run /mcps to view details.` e a ação `Open MCP servers`.
   - `needs_auth` mostra o toast nos dois casos.
   - Ligar a opção com um servidor já `failed` não gera toast retroativo (mesma semântica do TS, §2.3 item 3).
5. **Testes Rust.**
   - `crates/tui/tests/all/sidebar.rs`: `servers()` tem `linear` em `failed` e `sentry` em `needs_auth`. O helper
     espera e dispensa só o toast de autenticação. Com o toast de falha desligado, o comportamento fica mais simples.
     Confirmar que o teste continua passando.
   - Adicionar um teste em `crates/tui/tests/all/` (por exemplo em `mcp.rs` ou `sidebar.rs`) que monta um `Fake`
     com `/api/mcp` retornando um servidor `failed`. O teste deve verificar a ausência do toast com config padrão e a
     presença dele com `{"mcp_failure_toast": true}`, usando `support::config(support::decode(...))`, como em
     `sidebar.rs::mount`.
6. **Paridade.** Atualizar `parity/scenarios/E.1/mcp-toast.app.ts` com `config: { mcp_failure_toast: true }` e criar,
   de preferência, um cenário irmão `E.1/mcp-toast-off.app.ts` que verifique a ausência do toast. Regravar com
   `bun run fixtures` e conferir com `bun run cargo test` em `packages/cli-rs`.
   *Critério de aceite:* `cargo test` em `packages/cli-rs` passa, inclusive os testes de paridade de
   settings e do E.1.
7. **Desvio (opcional).** Se a paridade com o upstream puro for uma preocupação, registrar um desvio em
   `packages/cli-rs/parity/deviations/`. Mas, como o TS do fork muda junto, não há desvio entre TS e Rust *dentro*
   do fork.

### 4.2 `packages/desktop` (Rust/Rune) — **não se aplica diretamente**

- O desktop **não tem** um toast automático para "servidor MCP entrou em `failed`". `grep` por MCP com
  toast/notify em `packages/desktop/apps/desktop/src` só encontra
  `dialogs/connect/pending.rs::toast_mcp_failure`, que reporta falha de uma **ação do usuário** (toggle de servidor
  MCP cujo módulo não carregou, ou versão stale). Esse toast responde a uma ação explícita, não se repete a cada
  inicialização e **não deve** ser silenciado pela chave.
- O desktop também não lê o `cli.json` da TUI. As settings dele ficam em
  `apps/desktop/src/dialogs/settings/` e as flags por servidor vêm de `session::meta::flags`.
- **Recomendação:** não portar. Se no futuro o desktop ganhar toasts automáticos de status MCP, replicar a regra
  (`failed` opt-in, `needs_auth` sempre) com uma setting própria do desktop.

### 4.3 Ordem sugerida de execução

1. Aplicar o TS (§3): 3 arquivos.
2. Aplicar o Rust (§4.1, passos 1–4).
3. Ajustar o cenário de paridade E.1 e regravar as fixtures.
4. Adicionar os testes (§4.1, passo 5).
5. Rodar `bun typecheck` em `packages/tui` e `bun run cargo test` em `packages/cli-rs`.

---

## 5. Riscos e dúvidas em aberto

- **Paridade E.1/mcp-toast.** Esquecer de passar a config no cenário faz o teste travar ou falhar nos dois lados. É a
  principal quebra esperada.
- **Fixtures visuais do `/settings`.** A linha nova pode deslocar o recorte gravado. Regravar se o teste falhar.
- **A ordem dos campos importa no Rust.** `cli_config.rs` pede a mesma ordem do schema TS para que edições no
  arquivo concordem entre clientes. Inserir `mcp_failure_toast` em lugares diferentes nos dois lados pode gerar
  diffs no `cli.json` ao alternar entre a TUI TS e a nativa.
- **Interação com o `subscription_usage` do fork.** No fork, `mcp_failure_toast` vinha antes de `subscription_usage`
  no `Info`, e a linha de settings vinha antes de "Usage / GitHub Copilot". Se essa outra feature também for
  reaplicada, manter a ordem `mouse` → `mcp_failure_toast` → `subscription_usage` → `cursor` nos dois lados.
- **Comportamento sem toast retroativo.** Ligar a opção não mostra falhas já existentes até a próxima transição ou
  reinicialização. É o comportamento original. Se quiserem um toast imediato ao ligar, é preciso limpar as entradas
  `failed` de `mcpAlerted`/`alerted` quando a setting mudar (`tui.settings.on_change` no Rust). Isso seria uma
  mudança de comportamento e precisa de decisão.
- **Desktop.** Confirmar com o usuário que o toast de falha de *toggle* (`pending.rs`) deve continuar sempre
  visível. A suposição deste documento é que sim.
- **Docs e JSON Schema publicados.** A chave aparece no schema gerado do `cli.json`. Decidir se ela entra nos `.mdx`
  do site, que no fork provavelmente não importam.
