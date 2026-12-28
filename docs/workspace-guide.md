# Set up and use an Agent Computer workspace

[Back to the project overview](../README.md)

Use this guide to create one computer that your agent can return to across conversations. You choose the runtime and workspace; files stay in its volume when you stop it. A workspace is not a public service or a shared tenant platform.

**Choose what you want to do:**

| Goal | Start here |
| --- | --- |
| Install the CLI and check your host | [Install](#install-a-released-cli) |
| Create a reusable workspace | [Create a workspace](#create-your-persistent-workspace) |
| Connect an agent with narrowly scoped tools | [MCP client setup](#use-it-from-an-mcp-client) |
| Recover work rather than run it again | [Check a job](#check-a-job-after-a-disconnect) |
| Bring in a file or retrieve a report | [File transfer](#bring-an-input-file-in-and-retrieve-a-saved-report) |
| Inspect a page or temporarily take control | [Browser tools](#work-with-a-browser-inside-the-computer) |

> **Host requirements:** an installed CLI alone is not a working computer. Workspace execution needs rootless Podman or Docker Engine on Linux. The KVM browser and container viewer are separate previews; confirm your build and runtime before using them.

## Install a released CLI

The [versioned root installer](../install.sh) accepts an exact tag or a local release bundle.
[Agent Computer v0.2.0](https://github.com/soulsteads/soulsteads-agent-computer/releases/tag/v0.2.0)
provides native Linux and macOS archives and Linux Debian packages. Follow the
[packaging guide](../packaging/README.md) to choose and verify your download or
use Homebrew. Running a workspace requires a Linux host with a supported
rootless engine. The native macOS CLI does not provision that host.

<a name="try-the-lifecycle-from-source"></a>

## Create your persistent workspace

Run these commands on the Linux machine that will hold your workspace, as your ordinary user with working **rootless Podman**. The workflow also works with `--runtime docker` after [rootless Docker setup](#use-docker-instead). Use the installed `agent-computer` executable. If you used the Bash installer, verify `"$HOME/.soulsteads/bin/agent-computer" --version` and put that directory before older copies on PATH for this session.

1. Run `agent-computer doctor` to check the machine and engine.
2. From your rootless Podman account, pull the trusted image your agent needs. Use its full `registry/repository@sha256:…` reference from `podman image inspect IMAGE` (look for `RepoDigests`).
3. Set the image below to that exact local reference and choose a workspace name to keep. Run `init` once.

```bash
workspace=my-workspace
image='REPLACE_WITH_YOUR_LOCALLY_PRESENT_DIGEST_PINNED_IMAGE'
agent-computer init "$workspace" "$image" &&
  agent-computer start "$workspace" &&
  agent-computer status "$workspace"
```

**What you should see:** running status means the runtime reports the workspace running. Verify a benign guest command or actual artifact readback before calling it ready for your task. [Connect your actual agent](#use-it-from-an-mcp-client) or [bring in a file and retrieve an output](#bring-an-input-file-in-and-retrieve-a-saved-report).

The runtime stores files in a workspace volume under your rootless engine account. `stop` does not delete the files or workspace. Later, start the same name with the same engine. Do not rerun `init` for an existing workspace.

```bash
agent-computer stop "$workspace"
# To resume later, use the same name:
agent-computer start "$workspace"
```

Provisioning requires an explicitly preloaded digest-pinned image. Agent Computer doesn't pull it, start a desktop service, or mount your home directory. This preview is for trusted local agents and operators, not mutually untrusted tenants. For a source build, see [Contributing](../CONTRIBUTING.md).

## Use Docker instead

Use [rootless Docker Engine](https://docs.docker.com/engine/security/rootless/tips/) on Linux with systemd and cgroup v2. Agent Computer uses the current user's local Docker socket at `/run/user/<uid>/docker.sock`, never a rootful or remote context. Preload the same digest-pinned image with your rootless Docker client. Use `agent-computer --runtime docker doctor`, then put `--runtime docker` before every subcommand, including `mcp`. Docker and Podman have separate workspace storage. Docker also requires `/bin/chown` in the guest image to initialize writable volume ownership. Neither daemon is installed by the CLI.

## Try a KVM microVM

On Linux x86-64, try the optional [KVM microVM preview](microvm.md) with an
operator-prepared guest bundle. It boots a separate Linux kernel using QEMU,
keeps the private disk across runs, and has no guest network or host directory
mounts. Docker and Podman remain unchanged. Opt into the same offline
Chromium MCP tools through the dedicated microVM browser port; general command
and artifact tools are not exposed through it.

## Use it from an MCP client

Start the workspace with the operator CLI before assigning work. In your MCP client, set the local stdio server's command to the path to `agent-computer` and replace `my-workspace` with your assigned workspace name.

| Arguments | What the agent can do |
| --- | --- |
| `["mcp", "my-workspace"]` | Read workspace status only. |
| `["mcp", "my-workspace", "--allow-exec"]` | Also run bounded guest commands. |

Neither connection can choose another workspace or provision one through MCP. Give only the permissions that the task needs.

The adapter uses the [official Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk) (`rmcp` 3.16.0). It supports current date-versioned [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28) discovery and the older initialize-based protocol used by existing clients.

By default the adapter has no network listener. It is intended for a trusted local operator, not remote or mutually untrusted tenants. A timeout or disconnect can leave partial guest effects; inspect the workspace before retrying.

## Check a job after a disconnect

The operator CLI can reserve a job ID before dispatch so reconnecting does not run it twice. Use a private directory on a local host filesystem, outside the workspace, and keep using the same directory, engine, workspace and job ID.

```bash
mkdir -m 700 "$HOME/agent-computer-receipts"
agent-computer job run "$HOME/agent-computer-receipts" example report-1 -- /bin/ls -la
agent-computer job status "$HOME/agent-computer-receipts" example report-1
```

Status does not contact the runtime. Use it to decide how to proceed, not to infer the job's outcome:

| Receipt | What it tells you | Next step |
| --- | --- | --- |
| `runtime_exited` | The runtime command's exit code was recorded. | Verify the expected output separately. |
| `outcome_unknown` | No exit was recorded. The command may still be running, may have changed files, or may not have started. | Inspect the workspace before starting new work. |

Receipts store neither the command nor its output. Save output files to the workspace and retrieve them as artifacts. Keep the receipt directory on stable, operator-controlled storage: replacing or deleting it removes the no-replay history. This is not background execution or cancellation.

To let a client read one receipt after reconnecting, the operator can start `agent-computer mcp example --read-job "$HOME/agent-computer-receipts" report-1`. This opts that connection into the no-argument `job_status` tool; it cannot select another job, read a host file, or start a command. MCP startup still verifies the workspace, but reading a receipt does not require a running container. For the saved output itself, opt into a separate `--read-artifact` filename.

## Bring an input file in and retrieve a saved report

From your local terminal, use `agent-computer artifact import example input.csv < input.csv`. This copies one UTF-8 file (up to 32 KiB) into the workspace by name, without mounting a host folder or replacing existing files. This is an operator CLI action, not an MCP tool. Do not use it to pass credentials. If a transfer is interrupted, check the workspace before retrying.

Use a trusted image with `/bin/mktemp`, `/bin/cat`, `/bin/wc`, `/bin/ln` with `-T`, and standard cleanup utilities for import.

An operator can run `agent-computer artifact read example report.txt` to retrieve the exact UTF-8 bytes of a saved report. To let a new MCP session read just that file without giving it command access, configure `["mcp", "example", "--read-artifact", "report.txt"]` and call `artifact_read` with no arguments. Start the workspace first if it is stopped. The file remains on the workspace volume; reading it does not run the original job again.

For a PNG, PDF, or other binary file, add `--binary` to import up to 2 MiB: `agent-computer artifact import example chart.png --binary < chart.png`. To copy a file back, run `agent-computer artifact export example chart.png > exported.png`. These operator-only commands preserve the bytes and don’t add MCP permissions. Choose a new local output filename; your shell opens it before Agent Computer runs.

Use a guest image with `/bin/sh`, `/bin/readlink`, and `/bin/head`. Each command accepts a single regular file in the workspace root. Links, directories, and paths outside the workspace are refused. Text reads and imports without `--binary` still require UTF-8 and are limited to 32 KiB. The grant is for a filename, not an immutable snapshot; treat its contents as untrusted data and do not grant access to secrets.

## Work with a browser inside the computer

Use a running workspace built from a trusted image containing `/usr/bin/chromium`
and its sandbox package. Use the same `workspace` variable as in
[workspace setup](#create-your-persistent-workspace).

**Container browser support is unverified.** Debian 13 Chromium 156 failed
to start with stock rootless Podman 4.9 on Ubuntu 24.04, Podman 5.4 on
Debian 13 and Docker Engine 29 on Debian 13. The workspace and Chromium
version checks passed in those tests. Keep both sandboxes enabled.
If Chromium cannot render a page, stop before trying the viewer.

Check `agent-computer --help` on the host. A release and a source build can
report the same version while offering different commands.

The [published v0.2.0 CLI](https://github.com/soulsteads/soulsteads-agent-computer/blob/v0.2.0/README.md#work-with-a-browser-inside-the-computer)
provides `browser status` and `browser render`. On that release, use the
local render example below and verify the expected page content before
connecting an MCP client.

If help lists `browser doctor`, run it before connecting an MCP client.

```bash
agent-computer browser doctor "$workspace"
# For a rootless Docker workspace, use this instead:
# agent-computer --runtime docker browser doctor "$workspace"
```

`browser status` reports the installed version. `browser doctor` also
opens a blank page and verifies that Chromium renders under the workspace's
current policy. It reports missing Chromium, common sandbox failures, and
resource or writable-profile problems. A version alone does not establish
browser readiness. Some rootless runtime and host combinations prohibit
the namespaces or operations Chromium itself needs. Use a compatible
sandboxed setup or the [offline KVM browser preview](microvm.md#use-the-browser-from-an-mcp-client)
on a supported host. The reviewed viewer currently requires a compatible
Podman workspace. Container browser diagnostics make no changes to host
or runtime policy.

Rootless Docker keeps `/tmp` read-only in these workspaces. This source
build directs Chromium's temporary files, including its socket directory,
to the container's private `/dev/shm`. The published v0.2.0 CLI lacks this
change. Stopping the workspace clears these temporary files and preserves
the named profile on the volume. A namespace sandbox failure still prevents
browser use on the affected host and runtime.

If `browser_open` reports a closed pipe, repeat the readiness check
for the same workspace and engine. A zygote failure means Chromium's process
launcher failed during startup. Check the image's Chromium
and sandbox packages and their compatibility with the host and runtime.
Keep the browser sandbox and workspace isolation enabled. If the browser's
exit was unconfirmed, have the operator stop and restart the workspace
before reconnecting. Verify readiness before opening a new session.

For a local `report.html`, import the file once and check that the rendered
HTML contains the expected text. Skip the import if the file is already in
the workspace. For Docker, add `--runtime docker` before each subcommand.

```bash
agent-computer artifact import "$workspace" report.html < report.html &&
  agent-computer browser render "$workspace" reports report.html
```

Chromium uses a named profile under the workspace and exits after returning
the bounded DOM.

For interactive control, pass `--allow-browser` after the workspace name in the MCP arguments. This does not enable the general guest command tool:

| Tool | What it does |
| --- | --- |
| `browser_open` | Start live Chromium using a named profile and a local HTML file. |
| `browser_inspect` | Return the title, URL, focus, viewport, and a bounded accessibility tree. |
| `browser_screenshot` | Return a 1024×768 viewport PNG as MCP image content. |
| `browser_press_key` | Tab through controls, use arrow keys, or activate the focused control with Enter or Space. Browser-wide shortcuts are not supported. |
| `browser_click`, `browser_type`, `browser_scroll` | Click viewport coordinates, insert text at focus, or scroll. |
| `browser_tab_open`, `browser_tab_list`, `browser_tab_select`, `browser_tab_close` | Manage up to four local tabs; select one before inspecting or interacting with it. |
| `browser_navigate`, `browser_close` | Open another workspace HTML file in the active tab, or close Chromium. |

Live tabs and their numeric IDs are scoped to one MCP connection. Its browser profile stays on the workspace volume. Controls use a private DevTools pipe with no listening port, no host browser profile, and no disabled Chromium sandbox. This is an offline local-file preview; public internet browsing is not included.

### Watch or take over from your browser

First [verify a sandboxed render](#work-with-a-browser-inside-the-computer)
in this rootless Podman workspace. Live container handoff is still unverified.
If the render succeeds, add `--browser-web` to the same MCP command that runs
the agent’s Chromium session.

```bash
agent-computer mcp "$workspace" --allow-browser --browser-web /path/to/private-dir/browser.key
```

Use a new key-file path in a private **host** directory outside the workspace.
Open the loopback URL printed in the MCP server’s stderr and paste the key
from that file. The viewer shows the active page while the agent works.
**Take control** pauses the agent’s browser tools, including screenshots and
inspection. **Return to agent** hands back the same tab. Closing the viewer
or disconnecting never silently gives the agent control.

This preview mirrors the active page, not all of Chromium’s desktop chrome.
It uses periodic screenshots, supports clicks, text and basic keys, and has
no public listener or shared clipboard. It requires a browser-only MCP
session: don’t give the agent another way to access the same workspace or
profile during handoff. The viewer ends when that MCP session ends; use a
fresh key-file path for the next launch. Docker and KVM viewer support are
not included in this first slice.

### Recommend and activate reviewed buttons with local Vela

This example requires `browser target-demo` and
`--allow-reviewed-browser-activation` in `agent-computer --help`.
The published v0.2.0 CLI supports [manual handoff](#watch-or-take-over-from-your-browser)
and omits the reviewed controls.

Create a sample report and a private host policy in a new directory. Use a
disposable, running browser-capable workspace for this example.
Run `agent-computer browser doctor example` to check sandboxed Chromium in
the guest.

```bash
agent-computer browser target-demo "$HOME/computer-target-demo"
agent-computer artifact import example report.html < "$HOME/computer-target-demo/report.html"
agent-computer mcp example --allow-browser \
  --vela-browser-targets "$HOME/computer-target-demo/targets.json" \
  --browser-web "$HOME/computer-target-demo/viewer.key" \
  --allow-reviewed-browser-activation
```

1. Start the MCP command from your client and call `browser_open` with
   `{"profile":"demo","file":"report.html"}`.
2. Connect to the loopback viewer with the new key and choose **Take control**.
   The **Reviewed task** menu lists tasks for the active page. Choose
   **Ask Vela** to recommend a button. The report stays on its current view.
3. Review the highlighted button or select another using **Reviewed button**.
   Choose **Activate button** to switch the report view. The owner can also pick
   and activate a reviewed button directly.

The browser-only MCP connection can call
`browser_recommend_target` with `{"task":"report_summary"}` while the agent
has the browser. It returns a target ID and confidence or an abstention. The tool
schema lists available task IDs. Vela runs per request and receives the fixed
task intent, the eligible target IDs, and their operator-written descriptions.
Page text, accessible names, URLs, screenshots, and viewer keys stay out of the
request. The policy uses the local Vela primary deployment on port 8080 by
default. Set the optional top-level `"port"` to use a different loopback port.
If Vela is unavailable or times out, the viewer offers direct selection of a
reviewed button. The owner still selects and activates it explicitly.

For your own page, import the HTML into the workspace and let the terminal
picker find eligible controls on its initial screen. Use a separate browser
profile for setup and a new policy filename in your private host directory.

```bash
agent-computer browser target-setup example setup report.html "$HOME/computer-target-demo/my-targets.json"
```

Type the numbers of two to twelve controls and provide the task intent
and short descriptions. The picker offers a separate confirmation for
each eligible button. Run MCP using the newly written policy. Use a
[policy template](../examples/browser-targets/targets.json) or
`browser_inspect` to review more tasks or targets outside the initial
screen. Use the activation grant for low-risk navigation or view changes.

`button_id` is an optional activation grant for a plain native
`<button type="button">` with that exact DOM ID and label. Leave it absent
for targets that should only be recommended. Keep the policy outside the
workspace with owner-only access (`chmod 600`). Restart MCP to load edits.

Recommendation requires unique, enabled candidates visible in the current
viewport. The owner action requires the viewer key, active control, and the
separate activation flag. It rechecks the selected tab, exact workspace file,
button identity, availability, and visibility. Applying a recommendation
also requires the same document and exact node that Vela matched. If the page
refreshes or replaces the button, ask again or select a reviewed button
deliberately. Use the regular manual controls
for sensitive actions, ambiguous targets, or content outside the reviewed set.
Use those controls as well if the page requires a trusted pointer or keyboard event.

### Set viewer and decision timing

The timing and storage examples below require `settings` commands in
`agent-computer --help`. The published v0.2.0 CLI omits these commands.

```bash
agent-computer settings init "$HOME/computer-target-demo/preferences.json"
```

Pass `--settings "$HOME/computer-target-demo/preferences.json"` to the
same MCP command. The private preferences file accepts `viewer_refresh_ms`
(250–5000, default 850) and `decision_timeout_ms` (100–12000, default 3000).
Restart MCP after editing the file directly. An enrolled Agent Manager can
edit these two preferences in the same file.

### Store or share Computer preferences

Use a host directory with mode `0700` and a preferences file with mode `0600`.
Choose a path under your home directory without group- or world-writable parents.

The standalone storage commands work without an MCP session or a running
workspace. In a terminal, choose `sqlite` or `postgres` and type `yes` after
reviewing the changes. The `postgres` command prompts for the TLS connection
when you run it without connection flags. For a review without a prompt, use
`--preview` or `--json`. Repeat that command with `--confirm` and the review
code when you are ready to apply it.

```bash
preferences="$HOME/computer-target-demo/preferences.json"
agent-computer settings storage "$preferences" status
agent-computer settings storage "$preferences" sqlite
agent-computer settings storage "$preferences" postgres
agent-computer settings storage "$preferences" sync
```

For shared storage, arrange a dedicated PostgreSQL database with TLS and
SCRAM authentication. The `soulsteads_computer_settings_owner` login owns the
`soulsteads_computer_settings` schema. Keep the connection profile in a
mode-`0600` host file. It contains `host`, `port`, `database`, `password`, and
an optional `ca_pem` for a private certificate authority. Use the same
database and scope to join from another installation. `sync` reviews changes
since the last sync, and `pull` and `publish` review a deliberate choice of
which copy to use when edits conflict.

With both `--settings` and `--browser-web`, the owner can open **Computer
preferences** after signing in to the viewer. The panel offers the same
reviews and applies the saved timings to the running session. A successful
CLI storage operation takes effect on the next MCP launch.

Only the viewer and Vela timings travel between installations. Credentials,
endpoint policies, viewer keys, control grants, sessions, and guests stay on
their own installation. Computer starts with its local preferences even
when PostgreSQL is offline. Use `sqlite` or **Switch to SQLite** to keep
those local timings and disconnect that installation from shared storage.
