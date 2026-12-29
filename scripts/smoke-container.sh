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
run "$image" --version
run "$image" settings init /data/settings.json
run --entrypoint sh "$image" -ec '
    test -s /data/settings.json
    test "$(stat -c %a /data/settings.json)" = 600
    test ! -S /var/run/docker.sock
    command -v docker >/dev/null
'
if run "$image" --runtime docker doctor >/dev/null 2>&1; then
    echo "An image with no engine unexpectedly reported a healthy runtime" >&2
    exit 1
fi
