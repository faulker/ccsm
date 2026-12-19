<div align="center">

# ccsm

**Browse, resume, and schedule your Claude Code and Cursor Agent sessions from the terminal.**

[![Release](https://img.shields.io/github/v/release/faulker/ccsm?style=flat-square)](https://github.com/faulker/ccsm/releases)
![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey?style=flat-square)
![Built with](https://img.shields.io/badge/built%20with-Rust-orange?style=flat-square)

<img src="docs/images/hero.png" alt="ccsm session browser" width="720">

</div>

## What it does

ccsm is a terminal UI for your past [Claude Code](https://docs.anthropic.com/en/docs/claude-code) and [Cursor Agent CLI](https://cursor.com/docs/cli/overview) conversations. Find an old session, preview it, and pick up where you left off. You can also start new ones and schedule Claude jobs that pause when your usage budget runs out.

One agent is enough. You do not need both installed.

[Project page on sleepymagpie.com](https://sleepymagpie.com/tools/ccsm.html)

## Why use it

- 🔍 **Find any session.** Sessions are grouped by project, with a live preview and a filter.
- ⚡ **Resume in one key.** Press Enter to continue in tmux, or Shift+Enter for the foreground.
- 🔄 **Live sessions.** Switch between running agents without leaving tmux.
- 📊 **Usage at a glance.** Your 5-hour usage shows in the tab strip.
- 🔔 **Jobs that wait for you.** Long Claude tasks pause before the budget runs out and continue after the reset.

## Install

macOS or Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/faulker/ccsm/main/remote-install.sh | bash
```

This puts `ccsm` in `~/.local/bin`, so make sure that is on your `PATH`.

<details>
<summary>Other install options</summary>

Windows (PowerShell). Installs `ccsm.exe` to `%LOCALAPPDATA%\ccsm` and adds it to your user `PATH`:

```powershell
irm https://raw.githubusercontent.com/faulker/ccsm/main/remote-install.ps1 | iex
```

From source (needs Rust). Builds a release binary and links it to `~/.local/bin/ccsm`:

```bash
./install.sh
```

You also need `claude` and/or `agent` on your `PATH` to resume sessions. `tmux` is optional (browsing history works without it).

</details>

## Quick start

1. Run `ccsm`. Projects are on the left, a preview is on the right.
2. Move with `j` / `k`, press `→` to expand a project, then `Enter` to resume a session.
3. Press `n` to start a new session, and `?` any time for the key list.

<img src="docs/images/demo.gif" alt="ccsm demo" width="720">

More: [User guide](docs/GUIDE.md) · [Configuration](docs/CONFIG.md) · [CLI flags](docs/CLI.md)

## Development

```bash
cargo build --release
cargo test
```

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for release notes and macOS signing.

---

<div align="center">
<sub>Fair Core License · Made by <a href="https://github.com/faulker">Winter Faulk</a> · <a href="https://github.com/faulker?tab=repositories">More projects</a></sub>
</div>
