# Run Agent Computer in a container

From the repository root, build the Linux image with Docker or Podman and
check it using disposable, network-isolated state.

```sh
engine=docker  # or podman
image=localhost/soulsteads-agent-computer:local
"$engine" build -t "$image" .
sh scripts/smoke-container.sh "$engine" "$image"
volume=soulsteads-agent-computer-data
"$engine" volume create "$volume"
```

The default command displays help. The image runs as UID/GID 10001 and
uses a private home under `/data`. Use a dedicated local volume. Avoid host
home directories, credentials in build contexts and engine sockets.

## Prepare and check a workspace client

```sh
"$engine" run --rm --network none -v "$volume:/data" "$image" settings init /data/settings.json
"$engine" run --rm --network none -v "$volume:/data" "$image" --runtime docker doctor
```

The first command creates a private settings document. The second reports an
unavailable runtime in this isolated image. That is expected. This image
provides the CLI and Docker client. It cannot provision a computer on its own.
It has no container engine, host socket, KVM device or guest image.

Use the [native rootless workspace guide](workspace-guide.md) to run jobs
under a dedicated Linux account. The Docker adapter selects only the local
rootless socket for that account. Never expose a rootful engine socket or use
`--privileged` to make a nested setup pass. For a working guest, require
`doctor`, a successful command, a saved artifact and a stop/start readback.
The optional viewer still requires explicit browser and viewer grants.

## Verify a standalone rootless workspace

On a Linux host with rootless Podman and cgroup v2, build the native CLI and
preload a digest-pinned guest. The check uses a separate BusyBox image with
the utilities needed for the workspace lifecycle.

```sh
cargo build --locked --bin agent-computer
podman pull docker.io/library/busybox:1.37.0
guest=$(podman image inspect --format '{{index .RepoDigests 0}}' docker.io/library/busybox:1.37.0)
bash tests/podman-lifecycle.sh "$PWD/target/debug/agent-computer" "$guest"
```

The check uses isolated workspace names and volumes. It verifies artifact
readback after restart and replacement, job receipt persistence, and an
explicitly granted viewer's loopback authentication. BusyBox exercises the
idle viewer. To qualify rendering, use a [Chromium-capable guest](../tests/README.md).
