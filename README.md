# Soulsteads Agent Computer

**Give each agent a workspace that keeps its files when the session ends.**

Hand an agent a CSV, let it build a report, then come back later and open the saved result without rerunning the job. With the browser preview, you can watch the page the agent is using, take over, and hand back the same tab.

## What you can do

- **Pick up where the work stopped.** Files stay in the workspace when its container stops. A new session can retrieve a saved result. The browser profile persists, but live tabs belong to the current connection.
- **Give access one capability at a time.** Use the CLI or connect an MCP client to one workspace. Status is available by default; command or browser access requires an explicit grant.
- **Watch or take over from your browser.** The local Podman viewer shows the active page, takes clicks and text, and pauses the agent’s browser tools until you return control. It is not a full desktop and does not browse public websites.

## Try the lifecycle from source

Start with the [rootless Podman quickstart](docs/workspace-guide.md#try-the-lifecycle-from-source). This is an early Linux preview, with no published installer. Docker is an alternative. The optional KVM microVM preview needs a compatible Linux host and an operator-prepared guest. No Soulsteads companion service is required.

## Guides

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker setup](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Connect an MCP client](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Use the offline browser or try the viewer](docs/workspace-guide.md#watch-or-take-over-from-your-browser)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Recover a job after disconnect](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Bring files in and retrieve results](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Roadmap](ROADMAP.md) · [Packaging](packaging/README.md)

[Apache-2.0](LICENSE)
