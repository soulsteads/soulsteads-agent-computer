# Soulsteads Agent Computer

**Give your agent a place to work that outlasts the chat.**

An agent can do useful work in one session and still leave you asking, “Where did it put the report?” Agent Computer gives it a dedicated Linux workspace for inputs, drafts, and finished files. The workspace survives a container stop, so a new session can pick up the files without starting over. You can retrieve work yourself or open a local browser preview to see the same page the agent is using.

## What you can do with it

### Pick up a report tomorrow

Give an agent a CSV and ask it to save a short report alongside it. Stop the workspace when you’re done. Tomorrow, restart it and open the saved report or ask a new session to revise it. You don’t need the original chat to get the file back. The workspace keeps the files, not the agent’s memory of the conversation.

### Check the same page your agent sees

Ask the agent to open a saved HTML report and check its layout. In the local Podman browser preview, you can watch the active page, take control to click through it yourself, and hand the same tab back so the agent can continue. This is for pages stored in the workspace, not browsing public websites or sharing a full desktop.

### Hand off a result without handing over the whole computer

Say a second agent needs to review just the report. Connect it to that workspace with permission to read that named file, without giving it command access. Workspace status is available by default; running commands, using the browser, and reading saved results are separate permissions.

## Where it fits

Use Agent Computer alongside an agent you already run. You can operate workspaces from the command line or connect an MCP-capable agent. No Soulsteads harness or companion service is required. It’s a preview for trusted local use, not a shared hosting service for untrusted agents.

## Try the lifecycle from source

Start with the [rootless Podman quickstart](docs/workspace-guide.md#try-the-lifecycle-from-source). This is an early Linux preview, with no published installer. Docker is an alternative. The optional KVM microVM preview needs a compatible Linux host and an operator-prepared guest.

## Guides

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker setup](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Connect an MCP client](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Use the offline browser or try the viewer](docs/workspace-guide.md#watch-or-take-over-from-your-browser)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Recover a job after disconnect](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Bring files in and retrieve results](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Roadmap](ROADMAP.md) · [Packaging](packaging/README.md)

[Apache-2.0](LICENSE)
