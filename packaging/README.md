# Install Agent Computer

Agent Computer ships a native CLI. A Linux host with rootless Podman or Docker is required to run a workspace. The Mac packages support the portable CLI, including help and version inspection. Installing them does not provision a Linux host, an engine, a VM or a service.

**Choose your install method:** [Bash](#bash) for a native CLI, [Debian](#debian) for a Linux package, or [Homebrew](#homebrew) to generate a tested local formula. Start with the [workspace guide](../docs/workspace-guide.md) after installation. Release maintainers should use the separate [maintainer checks](#maintainer-checks).

Download the assets for your host and `SHA256SUMS` from the [same release](https://github.com/soulsteads/soulsteads-agent-computer/releases/tag/v0.2.0).

| Host | Native archive | Debian package |
| --- | --- | --- |
| Linux x86-64 | `agent-computer-v0.2.0-x86_64-unknown-linux-gnu.tar.gz` | `agent-computer_0.2.0-1_amd64.deb` |
| Linux ARM64 | `agent-computer-v0.2.0-aarch64-unknown-linux-gnu.tar.gz` | `agent-computer_0.2.0-1_arm64.deb` |
| Intel Mac | `agent-computer-v0.2.0-x86_64-apple-darwin.tar.gz` | |
| Apple Silicon | `agent-computer-v0.2.0-aarch64-apple-darwin.tar.gz` | |

Linux qualification uses Ubuntu 24.04. Check the Debian runtime requirements with `dpkg-deb -f FILE.deb Depends`. The Mac builds run on macOS 15 and have no Apple Developer ID signing or notarization. Your Mac’s security policy may prevent running downloaded binaries.

## Bash

The installer selects the latest stable GitHub release and the native archive for your host. It checks the exact archive checksum from the release and checks the version before installing `~/.soulsteads/bin/agent-computer`. The normal public release installer updates a verified Computer CLI in the default user-owned location, whether selecting latest stable or an exact version. It reuses identical bytes without replacing the file and retains a private verification receipt for future updates. Previously released v0.2.0/v0.3.0 archive binaries are recognized by exact checksums. If an existing file cannot be verified, the installer refuses it; use `--replace` only after intentionally choosing replacement. Custom locations and source, offline, or authenticated downloads keep their existing explicit replacement behavior. Existing workspaces and running guests are not changed. It stores the matching license and notices under a hidden directory beside the executable. It does not move or remove a prior executable in `~/.local/bin`.

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

Verify the exact installed path before using PATH, which may still select an older executable:

```bash
"$HOME/.soulsteads/bin/agent-computer" --version
```

To install an exact published version, use the same Bash entry point ending in `| bash -s -- --version v0.2.0`. Use `| bash -s -- --source` to build the official main revision locally (Git, Python 3 for source verification, and the supported Rust toolchain/native build prerequisites are required). Both install only the CLI, not the Linux engine.

To try a published prerelease, use its exact tag with `--version`. If builds for other platforms are still pending, the installer needs `jq` to verify GitHub release metadata and install only the available, verified archive for your host. The default remains the latest stable release.

From the repository, use a previously downloaded archive and manifest with an absolute path. Choose a separate destination to test before upgrading.

```bash
bash install.sh --version v0.2.0 --release-dir "$PWD/dist" --bin-dir "$PWD/test-bin"
./test-bin/agent-computer --version
./test-bin/agent-computer --help
```

**Expected result:** the downloaded binary reports the exact selected version and displays help. This checks the CLI, not the engine or a running workspace.

For private GitHub downloads, `--github-cli` uses an already authenticated GitHub CLI instead of `--release-dir`. Keep your previous executable or verified archive to roll back. Back up your workspace data before changing any runtime.

## Debian

After downloading the package and manifest, verify the exact file before installing it. On ARM64, replace `amd64` with `arm64`.

```bash
package=agent-computer_0.2.0-1_amd64.deb
grep -F "  $package" SHA256SUMS | sha256sum -c - && sudo apt install "./$package"
```

## Homebrew

Generate a local formula from all four verified archive entries. The formula downloads the correct public asset for your OS and processor. The shared Soulsteads tap maintains its own release pins.

```bash
bash packaging/render-formula.sh v0.2.0 dist/SHA256SUMS > agent-computer.rb
```

Test a generated formula in a local tap with `brew install` and `brew test` before updating a public tap. See [the lifecycle guide](../docs/workspace-guide.md#create-your-persistent-workspace) for Linux engine setup.

## Maintainer checks

1. Reconcile the locked dependency notices, version, lockfile and changelog. Run `bash tests/install-offline.sh` and `python3 -B tests/release.py`.
2. The pull request validates all four native platforms. After review and merge, dispatch **Native package smoke** from `main` with the full tested commit as `expected_sha`. A main dispatch saves the per-runner Rust dependency cache.
3. Download `agent-computer-verified-<sha>-attempt-<n>` from one successful dispatch. Check `provenance.json` against the main SHA, workflow run, attempt, target set and Cargo.lock digest. Run `shasum -a 256 -c SHA256SUMS`. A retry needs all four platforms from the same attempt.
4. Stage the four archives, two Debian packages, provenance and manifest in the exact tag’s GitHub draft. Compare the staged bytes and verify the tag before publishing. The published-event job reads the existing GitHub release and checks the tag and checksums. It never uploads files or rebuilds the CLI.

## Maintain the root installer

`install.sh` is self-contained generated Bash from [Platform at `147755ea`](https://github.com/soulsteads/soulsteads-platform/tree/147755eab640fb8271acab05cb8f6dd97f81062c/tooling/installer). Maintainers can reproduce it from that exact Platform checkout with `python3 -B tooling/installer/generate_dynamic.py computer --check /absolute/path/to/install.sh`. The existing source verification hook checks the independently fixed script SHA-256. No runtime Platform fetch or extra generated-fragment copy is needed.
