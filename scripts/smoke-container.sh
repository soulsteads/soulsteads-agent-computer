#!/bin/sh
# shellcheck disable=SC2016 # Run quoted commands inside the image.
# Run the installed CLI against disposable private state with no external network.
set -eu
engine=${1:-docker}
image=${2:-localhost/soulsteads-agent-computer:smoke}
suffix=$(od -An -N 8 -tx1 /dev/urandom | tr -d " \n")
volume=$("$engine" volume create "soulsteads-smoke-$suffix")
trap '"$engine" volume rm "$volume" >/dev/null' EXIT
run() {
    "$engine" run --rm --network none --read-only --tmpfs /tmp --cap-drop ALL \
        --security-opt no-new-privileges --mount "type=volume,source=$volume,target=/data" "$@"
}
run --entrypoint sh "$image" -ec '
    test "$(id -u)" = 10001 && test -w /data && test -r /usr/share/doc/soulsteads-agent-computer/NOTICE
'
help=$(run "$image")
printf '%s\n' "$help" | grep -F 'Agent Computer (Linux developer preview)' >/dev/null
run "$image" --version
run "$image" settings init /data/settings.json
if refusal=$(run "$image" mcp viewer-smoke --browser-web /data/viewer.key 2>&1); then
    echo "The viewer started without a browser grant" >&2
    exit 1
fi
printf '%s\n' "$refusal" | grep -F -- '--browser-web requires Linux Podman and --allow-browser' >/dev/null
run --entrypoint sh "$image" -ec '
    test -s /data/settings.json
    test "$(stat -c %a /data/settings.json)" = 600
    test ! -e /data/viewer.key
    test ! -S /var/run/docker.sock
    test ! -S /run/user/10001/docker.sock
    command -v docker >/dev/null
'
if run "$image" --runtime docker doctor >/dev/null 2>&1; then
    echo "An image with no engine unexpectedly reported a healthy runtime" >&2
    exit 1
fi
