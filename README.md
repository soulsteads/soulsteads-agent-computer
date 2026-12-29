# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Give agents their own workspace, not yours.**

Agent Computer gives compatible agents a persistent Linux workspace for inputs, drafts and finished files. Stop it today and pick up the report tomorrow without needing the original chat. You grant separate permissions for commands, browser operations and saved files.

**Early Linux developer preview.** Full desktop access is still in development.

**[Install the CLI](#install-the-cli) · [Before you start](#before-you-start) · [Create a workspace](#create-your-persistent-workspace) · [See the browser viewer](#see-the-browser-handoff) · [Guides](#guides)**

[Build and test the container image](docs/container-image.md)

## See the browser handoff

**The viewer is an experimental Podman feature.** [Check sandboxed Chromium in your workspace](docs/workspace-guide.md#work-with-a-browser-inside-the-computer) before trying it. Chromium failed to start in our stock rootless Podman and Docker tests. We have yet to verify a live handoff with a container browser.

On a supported Linux host, the [offline KVM browser preview](docs/microvm.md#use-the-browser-from-an-mcp-client) offers browser tools through MCP. The viewer requires Podman.

![Agent Computer’s desktop browser viewer in manual control, showing a sample returns report and the Return to agent button](docs/screenshots/browser-handoff-desktop.png)

*Desktop capture from the browser viewer with a sample report and a local test workspace.*

## What you can do with it

### Pick up a report tomorrow

Give an agent a CSV and ask it to save a short report alongside it. Stop the workspace when you’re done. Tomorrow, restart it and open the saved report or ask a new session to revise it. You don’t need the original chat to get the file back. The workspace keeps the files, not the agent’s memory of the conversation.

### Check the same page your agent sees

With a working sandboxed browser, ask the agent to open a saved HTML report and check its layout. The [Podman viewer preview](#see-the-browser-handoff) is designed for inspecting a local page, taking control and returning the same tab to the agent.

### Hand off a result without handing over the whole computer

Say a second agent needs to review just the report. Connect it to that workspace with permission to read that named file, without giving it command access. Workspace status is available by default; running commands, using the browser, and reading saved results are separate permissions.

*Part of [Soulsteads team agent infrastructure](https://github.com/soulsteads/soulsteads); works independently of the agent runtime.*

## Where it fits

Use Agent Computer alongside an agent you already run. You can operate workspaces from the command line or connect an MCP-capable agent. No Soulsteads harness or companion service is required. Use this preview with trusted local agents and operators.

The local Linux lifecycle, bounded guest command CLI and workspace-bound stdio MCP adapter are implemented in this preview.

## Before you start

- **CLI vs. workspace host:** the CLI is packaged for Linux and macOS (x86-64 and ARM64). The workspace itself needs Linux with supported rootless [Podman or Docker](docs/workspace-guide.md#use-docker-instead); the macOS CLI does not provision that host, engine or VM. No Windows package is published.
- **Preview scope:** use with trusted local agents and operators. The browser viewer is a local Podman preview; full desktop access and individual runtime/browser combinations have separate limits.
- **Check the host:** run `agent-computer --version` after installation, then `agent-computer doctor` on the Linux workspace host. Follow the workspace setup below.

## Install the CLI

[Choose a native archive or Debian package](packaging/README.md) for your host. The installer leaves your engine and workspace settings alone.

Install the published CLI without cloning the repository:

**Linux compatibility** (x86-64)

- **Tested:** Debian 13, Arch Linux and Fedora 45. The Bash installer installed v0.2.0 on all three; the v0.3.0 archive was independently verified and its CLI version checked on all three. The latest-stable installer now selects v0.3.0 and passed on an isolated Linux host.
- **Requirements:** v0.3.0 needs glibc 2.39 or newer. Use Bash, curl, trusted CA certificates, tar/gzip and standard utilities (diffutils for repeat installs). Guest persistence and browser takeover have not been qualified end to end for v0.3.0.
- **Omarchy:** Expected to work because it is Arch-based; not directly tested.

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

The installer selects the latest stable release, checks the selected archive against the release manifest and installs to `~/.soulsteads/bin`. Run the same installer to update an already verified CLI at that location; it leaves existing workspaces and running sessions alone. To select or stay on an exact version, append `-s -- --version v0.3.0`. If an existing file cannot be verified as a Computer release, use `-s -- --replace` only after deciding to replace it. See [release verification and Homebrew](packaging/README.md#homebrew) for alternatives and offline use.

<a name="try-the-lifecycle-from-source"></a>

## Create your persistent workspace

After installing the released CLI, [set up a named workspace](docs/workspace-guide.md#create-your-persistent-workspace) on your own Linux host. Use rootless Podman or Docker, bring the image your agent needs, and reuse that workspace across sessions. The optional KVM microVM preview needs a compatible Linux host and an operator-prepared guest.

**First success:** after `init` and `start`, check for `running` workspace status. Save a file, stop the workspace, and reopen it to check the file is still there. Running status verifies the workspace lifecycle, not browser readiness.

## Guides

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker setup](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Connect an MCP client](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Check the offline browser before trying the viewer](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- [Try reviewed browser controls with local Vela](docs/workspace-guide.md#recommend-and-activate-reviewed-buttons-with-local-vela)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Recover a job after disconnect](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Bring files in and retrieve results](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Roadmap](ROADMAP.md) · [Packaging](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
