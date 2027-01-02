# Changelog

## 0.4.0-pre

Improve rootless Podman checks and explain how to recover when the container engine is unavailable. Exercise workspace and viewer grants and package upgrades.

## 0.3.0

Changes since [`v0.2.0`](https://github.com/soulsteads/soulsteads-agent-computer/releases/tag/v0.2.0).

- Improve supervised browser setup, readiness reporting and recovery guidance for persistent agent workspaces, including rootless Docker and the optional Linux microVM preview. Distinguish a running container or process from a browser that is actually ready.
- Add optional local Vela-assisted browser control choices with reviewed actions; keep existing controls available when Vela is unavailable. Improve keyboard and touch interaction and focus preservation in the viewer.
- Add reviewed standalone preferences storage and clearer configuration controls, with shared Platform verification and the standard `~/.soulsteads/bin` CLI installation path.
- Improve native package, build, and source verification workflows and expand localized getting-started guides.

The macOS archives remain portable CLI builds. Workspace execution requires a Linux host with an appropriately configured supported engine; the microVM and local Vela paths remain optional. Test-only team metadata references do not enable multiuser authorization. Back up existing workspace data before replacing an installed CLI and verify the selected release checksum and exact installed version.

## 0.2.0

- Install the CLI from a checksum-verified native archive on Linux x86-64 or ARM64 and Apple Silicon or Intel Macs. Debian packages are available for both Linux architectures.
- Keep the release license and dependency notices alongside the CLI. Generate a Homebrew formula from the same four archive checksums.
- Verify each release against the exact source revision, Cargo lockfile, runner targets and workflow attempt recorded in `provenance.json`.
- The rootless container lifecycle requires Linux. The optional microVM preview requires an appropriately configured Linux x86-64 host.

## 0.1.0

The developer preview included the local workspace lifecycle, CLI, stdio MCP adapter and offline packaging checks for x86-64 Linux and Apple Silicon.
