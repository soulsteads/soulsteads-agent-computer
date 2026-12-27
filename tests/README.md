# Agent Computer qualification

Use this guide to decide which check proves the behavior you are changing. Passing one does not count as passing the others.

| Check | Evidence |
| --- | --- |
| [Real Linux workspaces](#real-linux-workspaces) | Actual rootless engine, persisted job receipt and artifact bytes, isolated second workspace |
| [Fixtures and browser](#fixtures-and-browser) | Compiled MCP interface and offline Chromium tools, separated from real-engine qualification |

Record the version or commit, host OS, engine, fixture and expected result. Use disposable data and keep the browser sandbox enabled.

## Real Linux workspaces

Use disposable workspaces on a rootless Linux host. Build with `cargo build --locked` and run `target/debug/agent-computer --runtime <podman-or-docker> doctor` for the engine under test. For Docker, an existing rootless daemon with systemd and cgroup v2 is required. Do not use a rootful Docker socket.

Preload the trusted BusyBox fixture image in that same engine and supply its fully qualified local digest. The script creates and cleans up two uniquely named workspaces and a negative-control volume. It does not install a runtime, require an account, or touch existing workspaces. Run it from the repository root once for each engine:

```bash
bash tests/podman-lifecycle.sh "$PWD/target/debug/agent-computer" "$IMAGE_DIGEST" podman
bash tests/podman-lifecycle.sh "$PWD/target/debug/agent-computer" "$IMAGE_DIGEST" docker
```

The script builds a report through an operator job, then checks the exit receipt and exact report bytes after restarting and replacing the container. The same job ID must be refused after replacement, and a separate file inside the workspace must still show exactly one dispatch. To repeat the readback with the official Python SDK, install `mcp==1.26.0` in a disposable Python 3.11+ virtual environment and set `AC_MCP_SDK_PYTHON` to that environment's Python executable. Before and after replacement, a new read-only MCP client reads both the exact report and its selected receipt. A session for the other workspace gets neither, and neither session can change its selectors or run a guest command. This tests container replacement, not a host reboot or interrupted-job recovery.

## Fixtures and browser

Running `python3 tests/mcp-smoke.py target/debug/agent-computer` without a workspace uses a local test double. Set `AC_MCP_SDK_PYTHON` here to test an actual SDK client against the compiled server without a real engine.

Install Pillow in the disposable test environment for screenshot pixel checks. It is not needed by the standalone non-browser SDK modes.

`tests/chromium-pipe-smoke.py` tests Chrome itself in an offline disposable environment, not Chrome inside these containers. The BusyBox fixture does not contain Chromium. To claim full browser qualification, use a browser-capable trusted image and exercise the browser MCP calls on each real, isolated runtime without disabling the browser sandbox.

To run the browser MCP check, first start a **disposable** workspace built from a trusted local Chromium-capable image for the engine being tested. The image must provide `/usr/bin/chromium` and the normal guest utilities. Use an empty workspace named `browser-qa` and set `RUNTIME` to `podman` or `docker`:

```bash
bin="$PWD/target/debug/agent-computer"
"$bin" --runtime "$RUNTIME" artifact import browser-qa report.html < tests/fixtures/browser-report.html
"$bin" --runtime "$RUNTIME" artifact import browser-qa next.html < tests/fixtures/browser-next.html
"$AC_MCP_SDK_PYTHON" tests/mcp-sdk-smoke.py "$bin" browser-qa --runtime "$RUNTIME" --browser
```

The SDK checks tab routing, focus, typing, key presses, and viewport PNG dimensions and pixels before and after typing and switching tabs without enabling guest commands. The test double supplies synthetic frames to exercise the SDK path when Pillow is installed. A static screenshot fails the direct Chromium test’s negative control. Only a run in the actual Chromium-capable workspace qualifies an engine.

Run the reviewed-target browser smoke with local Vela on port 8080 and a
browser-capable disposable Podman workspace. Install Playwright in the test
environment and provide its module path using `PLAYWRIGHT_MODULE` if needed.

```bash
node tests/browser-targets-smoke.mjs "$PWD/target/debug/agent-computer" browser-qa
SMOKE_MOBILE=1 node tests/browser-targets-smoke.mjs "$PWD/target/debug/agent-computer" browser-qa
SMOKE_VELA_UNAVAILABLE=1 node tests/browser-targets-smoke.mjs "$PWD/target/debug/agent-computer" browser-qa
```

The smoke creates the demo, exercises the guided target picker and checks
the private file it saves. It opens Chromium via MCP and operates the
real owner viewer through desktop keyboard or mobile touch events. It
confirms that idle views send no requests to Vela and unchanged frames
omit the image bytes. It times the requested recommendation and the new
decoded screenshot, verifies that recommendation alone left the page
unchanged, and checks the accessible text after handback.

The same test opens a release queue, asks Vela for a filter, and replaces the
recommended button while the owner is reviewing it. Applying or replaying the
stale recommendation is refused. A fresh recommendation activates the
current filter, and the smoke checks the resulting page and visible latency.
The unavailable mode isolates the decision port and confirms a separate
manual selection and activation in the real viewer.
