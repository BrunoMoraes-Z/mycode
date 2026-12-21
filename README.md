<p align="center">
  <a href="https://opencode.ai">
    <picture>
      <source srcset=".github/assets/logo-ornate-dark.svg" media="(prefers-color-scheme: dark)">
      <source srcset=".github/assets/logo-ornate-light.svg" media="(prefers-color-scheme: light)">
      <img src=".github/assets/logo-ornate-light.svg" alt="OpenCode logo">
    </picture>
  </a>
</p>
<p align="center">The open source AI coding agent.</p>
<p align="center">
  <a href="https://opencode.ai/discord"><img alt="Discord" src="https://img.shields.io/discord/1391832426048651334?style=flat-square&label=discord" /></a>
  <a href="https://www.npmjs.com/package/@opencode/cli"><img alt="npm" src="https://img.shields.io/npm/v/@opencode/cli?style=flat-square" /></a>
  <a href="https://github.com/anomalyco/opencode/actions/workflows/release.yml"><img alt="Build status" src="https://img.shields.io/github/actions/workflow/status/anomalyco/opencode/release.yml?style=flat-square&branch=dev" /></a>
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.zh.md">简体中文</a> |
  <a href="README.zht.md">繁體中文</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.it.md">Italiano</a> |
  <a href="README.da.md">Dansk</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.pl.md">Polski</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.bs.md">Bosanski</a> |
  <a href="README.ar.md">العربية</a> |
  <a href="README.no.md">Norsk</a> |
  <a href="README.br.md">Português (Brasil)</a> |
  <a href="README.th.md">ไทย</a> |
  <a href="README.tr.md">Türkçe</a> |
  <a href="README.uk.md">Українська</a> |
  <a href="README.bn.md">বাংলা</a> |
  <a href="README.gr.md">Ελληνικά</a> |
  <a href="README.vi.md">Tiếng Việt</a>
</p>

[![OpenCode Terminal UI](services/site/public/v1/docs/assets/lander/screenshot.png)](https://opencode.ai)

---

### Installation (isolated build)

This fork (`isolated` branch) ships Windows-only builds with no telemetry and no calls to OpenCode servers: no update checks against opencode.ai, no model catalog download, no OpenCode Zen/Go provider and no OpenCode Console sign-in.

Install it from PowerShell:

```powershell
irm https://raw.githubusercontent.com/BrunoMoraes-Z/mycode/isolated/install-isolated.ps1 | iex
```

The script downloads the latest [release](https://github.com/BrunoMoraes-Z/mycode/releases) for your machine (x64 or ARM64), installs it to `%LOCALAPPDATA%\Programs\opencode\opencode.exe` and adds that folder to your user `PATH`. Open a new terminal and run `opencode`.

> [!TIP]
> If another OpenCode is installed (for example with `npm i -g opencode-ai`), uninstall it first so it does not shadow this one in `PATH`. Check with `opencode --version`.

#### Desktop app and native CLI

Each release also carries:

- `opencode-desktop-windows-x64-setup.exe`: the desktop app (OpenCode Rune). It updates itself from this repository's releases. It is unsigned, so SmartScreen warns on install, and it installs under the same identity as the official desktop app, so do not install both.
- `opencode-native-<version>-x86_64-pc-windows-msvc.tar.gz`: the Rust CLI preview with this fork's `opencode` as its server. Extract it to its own folder (not next to the standalone `opencode.exe`) and update it with `opencode-native upgrade`.

The desktop's embedded browser pane and Office preview stay off: their engines are only published by OpenCode.

#### Updates

Releases are published from `vX.Y.Z` tags on the `isolated` branch. OpenCode checks this repository's GitHub Releases and notifies you when a newer version exists; run `opencode upgrade` to install it, or set `"update": "auto"` in your config to update automatically (`"disable"` turns the check off).

To publish a new version:

```bash
git tag v2.6.7
git push origin v2.6.7
```

### Agents

OpenCode includes two built-in agents you can switch between with the `Tab` key.

- **build** - Default, full-access agent for development work
- **plan** - Read-only agent for analysis and code exploration
  - Denies file edits by default
  - Asks permission before running bash commands
  - Ideal for exploring unfamiliar codebases or planning changes

Also included is a **general** subagent for complex searches and multistep tasks.
This is used internally and can be invoked using `@general` in messages.

Learn more about [agents](https://opencode.ai/docs/agents).

### Documentation

For more info on how to configure OpenCode, [**head over to our docs**](https://opencode.ai/docs).

### Contributing

If you're interested in contributing to OpenCode, please read our [contributing docs](./CONTRIBUTING.md) before submitting a pull request.

### Building on OpenCode

If you are working on a project that's related to OpenCode and is using "opencode" as part of its name, for example "opencode-dashboard" or "opencode-mobile", please add a note to your README to clarify that it is not built by the OpenCode team and is not affiliated with us in any way.

---

**Join our community** [Discord](https://discord.gg/opencode) | [X.com](https://x.com/opencode)
