#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname "$0")/.."
root=$(mktemp -d "${TMPDIR:-${RUNNER_TEMP:-$HOME}}/agent-computer-install-test.XXXXXXXX")
trap 'rm -rf -- "$root"' EXIT
export HOME="$root/home"
mkdir -p "$HOME" "$root/payload" "$root/release"
tag=v0.1.0
make_release() {
    local version=$1
    cat > "$root/payload/agent-computer" <<BIN
#!/bin/sh
[ "\$1" = --version ] || exit 2
printf '%s\\n' 'agent-computer $version'
BIN
    local prefix="agent-computer-$tag" asset target
    for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu aarch64-apple-darwin x86_64-apple-darwin; do
        asset="$prefix-$target.tar.gz"
        tar -czf "$root/release/$asset" -C "$root/payload" agent-computer
    done
    make_sums
}
hash() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi
}
make_sums() {
    : > "$root/release/SHA256SUMS"
    for asset in "$root/release/"*.tar.gz; do
        digest=$(hash "$asset")
        printf '%s  %s\n' "${digest%% *}" "${asset##*/}" >> "$root/release/SHA256SUMS"
    done
}
assert_refuses() {
    expected=$1
    shift
    if bash ./install.sh --version "$tag" --release-dir "$root/release" "$@" >"$root/err" 2>&1; then
        printf 'installer should have rejected: %s\n' "$expected" >&2
        exit 1
    fi
    grep -F "$expected" "$root/err"
    [ "$("$HOME/.soulsteads/bin/agent-computer" --version)" = "agent-computer 0.1.0" ]
}
make_release 0.1.0
bash -n ./install.sh
bash -n packaging/render-formula.sh
bash ./install.sh --version "$tag" --release-dir "$root/release"
[ "$("$HOME/.soulsteads/bin/agent-computer" --version)" = "agent-computer 0.1.0" ]
[ ! -e "$HOME/.local/bin" ]
bash ./install.sh --version "$tag" --release-dir "$root/release"
bash packaging/render-formula.sh "$tag" "$root/release/SHA256SUMS" > "$root/agent-computer.rb"
while IFS=' ' read -r sha name; do
    grep -F "$name" "$root/agent-computer.rb"
    grep -F "$sha" "$root/agent-computer.rb"
done < "$root/release/SHA256SUMS"
if command -v ruby >/dev/null 2>&1; then ruby -c "$root/agent-computer.rb"; fi

case "$(uname -s):$(uname -m)" in
    Linux:x86_64) target=x86_64-unknown-linux-gnu ;;
    Linux:aarch64|Linux:arm64) target=aarch64-unknown-linux-gnu ;;
    Darwin:arm64) target=aarch64-apple-darwin ;;
    Darwin:x86_64) target=x86_64-apple-darwin ;;
    *) printf 'unsupported test host\n' >&2; exit 1 ;;
esac
asset="$root/release/agent-computer-$tag-$target.tar.gz"
printf 'corrupted\n' >> "$asset"
assert_refuses 'checksum mismatch'
make_release 0.1.0
cat "$root/release/SHA256SUMS" > "$root/duplicate"
cat "$root/duplicate" >> "$root/release/SHA256SUMS"
assert_refuses 'duplicate checksum'
if bash packaging/render-formula.sh "$tag" "$root/release/SHA256SUMS" > "$root/invalid-formula"; then exit 1; fi
[ ! -s "$root/invalid-formula" ]
make_release 0.2.0
assert_refuses 'version does not match'
make_release 0.1.0
printf 'not an asset\n' > "$root/payload/extra"
tar -czf "$asset" -C "$root/payload" agent-computer extra
make_sums
assert_refuses 'must contain only agent-computer'
make_release 0.1.0
mkdir -p "$root/links" "$root/victim"
ln -s "$root/victim" "$root/links/agent-computer"
assert_refuses 'refusing to replace a symlink' --bin-dir "$root/links"
[ -L "$root/links/agent-computer" ] && [ ! -e "$root/victim/agent-computer" ]

# Native packaging fixture (the binary is a deterministic shell test double).
chmod 0755 "$root/payload/agent-computer"
printf 'fixture license\n' > "$root/payload/LICENSE"
bash packaging/package-release.sh "$tag" "$root/payload/agent-computer" "$root/payload/LICENSE" "$root/packaged"
published="$root/packaged/agent-computer-$tag-$target.tar.gz"
cp -- "$published.sha256" "$root/packaged/SHA256SUMS"
[ "$(tar -xzOf "$published" LICENSE)" = "fixture license" ]
bash ./install.sh --version "$tag" --release-dir "$root/packaged" --bin-dir "$root/packaged-install"
cmp -- "$root/payload/agent-computer" "$root/packaged-install/agent-computer"
cmp NOTICE "$root/packaged-install"/.agent-computer-notices-*/NOTICE
cmp THIRD-PARTY-NOTICES "$root/packaged-install"/.agent-computer-notices-*/THIRD-PARTY-NOTICES
bash ./install.sh --version "$tag" --release-dir "$root/packaged" --bin-dir "$root/packaged-install"
printf 'corrupt' > "$root/packaged-install"/.agent-computer-notices-*/THIRD-PARTY-NOTICES
if bash ./install.sh --version "$tag" --release-dir "$root/packaged" --bin-dir "$root/packaged-install"; then exit 1; fi
cmp -- "$root/payload/agent-computer" "$root/packaged-install/agent-computer"
if bash packaging/package-release.sh "$tag" "$root/payload/agent-computer" "$root/payload/LICENSE" "$root/packaged"; then exit 1; fi

# Treat a cut in the final invocation like any incomplete top-level command.
{ sed '$d' ./install.sh; printf '%s' 'if true; then agent_computer_install'; } |
    HOME="$root/partial-home" bash 2>"$root/partial-error" && exit 1
[ ! -e "$root/partial-home" ]

# Test the bare streamed command via the real installer, with a local release
# fixture standing in for GitHub transport across all CI architectures.
tag=v0.2.0
make_release 0.2.0
chmod 0755 "$root/payload/agent-computer"
bash packaging/package-release.sh "$tag" "$root/payload/agent-computer" "$root/payload/LICENSE" "$root/pinned"
asset="agent-computer-$tag-$target.tar.gz"
cp -- "$root/pinned/$asset.sha256" "$root/pinned/SHA256SUMS"
# Online manifest matches the actual aggregate contract (offline single lane remains supported).
for name in agent-computer-$tag-{x86_64-unknown-linux-gnu,aarch64-unknown-linux-gnu,x86_64-apple-darwin,aarch64-apple-darwin}.tar.gz agent-computer_0.2.0-1_{amd64,arm64}.deb provenance.json; do
    [ "$name" = "$asset" ] || printf '%064d  %s\n' 0 "$name" >> "$root/pinned/SHA256SUMS"
done
mkdir "$root/mockbin" "$root/piped-home"
mkdir -p "$root/piped-home/.local/bin"
cat > "$root/legacy-sentinel" <<'BIN'
#!/bin/sh
printf '%s\n' 'legacy-path-sentinel'
BIN
cp -- "$root/legacy-sentinel" "$root/piped-home/.local/bin/agent-computer"
chmod 0755 "$root/piped-home/.local/bin/agent-computer"
cat > "$root/mockbin/curl" <<'CURL'
#!/usr/bin/env bash
set -euo pipefail
url=${!#}
base=https://github.com/soulsteads/soulsteads-agent-computer/releases
fixture_tag=${FIXTURE_TAG:-v0.2.0}
if [[ "$url" = "$base/latest" || "$url" = "$base/tag/$fixture_tag" ]]; then
    printf '200\t%s/tag/%s' "$base" "$fixture_tag"
    exit 0
fi
base="$base/download/$fixture_tag/"
[[ "$url" = "$base"* && "${url#"$base"}" != */* ]]
while [ "$#" -gt 1 ]; do
    if [ "$1" = --output ]; then
        cp -- "$PINNED_FIXTURE/${url#"$base"}" "$2"
        printf '200\t%s' 'https://release-assets.githubusercontent.com/fixture'
        exit 0
    fi
    shift
done
exit 2
CURL
chmod 0755 "$root/mockbin/curl"
cat ./install.sh | HOME="$root/piped-home" PATH="$root/mockbin:$root/piped-home/.local/bin:$PATH" PINNED_FIXTURE="$root/pinned" bash
[ "$("$root/piped-home/.soulsteads/bin/agent-computer" --version)" = "agent-computer 0.2.0" ]
cmp -- "$root/legacy-sentinel" "$root/piped-home/.local/bin/agent-computer"
[ "$(PATH="$root/piped-home/.local/bin:$PATH" agent-computer --version)" = "legacy-path-sentinel" ]
# Verified default mode preserves identical bytes and never executes unknown incumbent files.
identity() {
    if stat -c %i "$1" >/dev/null 2>&1; then stat -c %i "$1"; else stat -f %i "$1"; fi
}
installed="$root/piped-home/.soulsteads/bin/agent-computer"
old_inode=$(identity "$installed")
HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh
[ "$(identity "$installed")" = "$old_inode" ]
printf 'unrelated executable\n' > "$installed"
if HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh; then exit 1; fi
[ "$(cat "$installed")" = 'unrelated executable' ]
[ "$(identity "$installed")" = "$old_inode" ]
printf '#!/bin/sh\ntouch "$HOME/incumbent-executed"\n' > "$installed"
if HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh; then exit 1; fi
[ ! -e "$root/piped-home/incumbent-executed" ]
HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh --replace
[ "$("$installed" --version)" = 'agent-computer 0.2.0' ]

# The synthetic v0.2.0 is not in the legacy official hash table. Its exact
# receipt from verified transport must admit upgrading to a different release.
tag=v0.3.0
make_release 0.3.0
chmod 0755 "$root/payload/agent-computer"
bash packaging/package-release.sh "$tag" "$root/payload/agent-computer" "$root/payload/LICENSE" "$root/new-pinned"
new_asset="agent-computer-$tag-$target.tar.gz"
cp -- "$root/new-pinned/$new_asset.sha256" "$root/new-pinned/SHA256SUMS"
for name in agent-computer-$tag-{x86_64-unknown-linux-gnu,aarch64-unknown-linux-gnu,x86_64-apple-darwin,aarch64-apple-darwin}.tar.gz agent-computer_0.3.0-1_{amd64,arm64}.deb provenance.json; do
    [ "$name" = "$new_asset" ] || printf '%064d  %s\n' 0 "$name" >> "$root/new-pinned/SHA256SUMS"
done
mkdir -p "$root/piped-home/.soulsteads/computer"
printf 'existing workspace\n' > "$root/piped-home/.soulsteads/computer/upgrade-sentinel"
old_hash=$(hash "$installed")
receipt="$root/piped-home/.soulsteads/bin/.agent-computer-verified-${old_hash%% *}"
[ -f "$receipt" ] && [ ! -L "$receipt" ]
chmod 644 "$receipt"
if HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/new-pinned" FIXTURE_TAG=v0.3.0 bash ./install.sh; then exit 1; fi
[ "$(hash "$installed")" = "$old_hash" ]
chmod 600 "$receipt"
custom="$root/custom bin"
mkdir -m 700 "$custom"
cp -- "$installed" "$custom/agent-computer"
if HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/new-pinned" FIXTURE_TAG=v0.3.0 bash ./install.sh --bin-dir "$custom"; then exit 1; fi
[ "$(hash "$custom/agent-computer")" = "$old_hash" ]
HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/new-pinned" FIXTURE_TAG=v0.3.0 bash ./install.sh
[ "$("$installed" --version)" = 'agent-computer 0.3.0' ]
new_inode=$(identity "$installed")
HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/new-pinned" FIXTURE_TAG=v0.3.0 bash ./install.sh
[ "$(identity "$installed")" = "$new_inode" ]
[ "$(cat "$root/piped-home/.soulsteads/computer/upgrade-sentinel")" = 'existing workspace' ]
HOME="$root/piped-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh --version v0.2.0
[ "$("$installed" --version)" = 'agent-computer 0.2.0' ]
tag=v0.2.0
make_release 0.2.0

# The public release contract admits seven exact entries and never falls back.
cp "$root/pinned/SHA256SUMS" "$root/online-sums"
for bad in missing duplicate unknown; do
    cp "$root/online-sums" "$root/pinned/SHA256SUMS"
    case "$bad" in
        missing) sed '$d' "$root/online-sums" > "$root/pinned/SHA256SUMS" ;;
        duplicate) head -1 "$root/online-sums" >> "$root/pinned/SHA256SUMS" ;;
        unknown) printf '%064d  extra.tar.gz\n' 0 >> "$root/pinned/SHA256SUMS" ;;
    esac
    if HOME="$root/bad-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh; then exit 1; fi
    [ ! -e "$root/bad-home/.soulsteads" ]
done
cp "$root/online-sums" "$root/pinned/SHA256SUMS"
# New source mode checks the destination before Git or the native build.
cat > "$root/mockbin/git" <<'GIT'
#!/bin/sh
: > "$GIT_SOURCE_MARKER"
exit 99
GIT
chmod 0755 "$root/mockbin/git"
mkdir "$root/source-dest"
mkdir -m 777 "$root/source-unsafe"
chmod 777 "$root/source-unsafe"
ln -s "$root/source-dest" "$root/source-link"
for unsafe in "$root/source-link/bin" "$root/source-unsafe/bin"; do
    if HOME="$root/override-home" PATH="$root/mockbin:$PATH" GIT_SOURCE_MARKER="$root/source-git-called" bash ./install.sh --source --dry-run --bin-dir "$unsafe"; then exit 1; fi
    [ ! -e "$root/source-git-called" ]
done
HOME="$root/dry-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh --version "$tag" --dry-run | grep -F "$asset"
[ ! -e "$root/dry-home/.soulsteads" ]
for invalid in '--source --version v0.2.0' '--source --github-cli' '--github-cli' '--release-dir /tmp'; do
    # This argument list contains only fixed test literals.
    if HOME="$root/bad-home" PATH="$root/mockbin:$PATH" PINNED_FIXTURE="$root/pinned" bash ./install.sh $invalid; then exit 1; fi
    [ ! -e "$root/bad-home/.soulsteads" ]
done

mkdir "$root/override-home"
HOME="$root/override-home" bash ./install.sh --version "$tag" --release-dir "$root/pinned" --bin-dir "$root/override-bin"
[ "$("$root/override-bin/agent-computer" --version)" = "agent-computer 0.2.0" ]
[ ! -e "$root/override-home/.soulsteads/bin" ]
[ ! -e "$root/override-home/.local/bin" ]

# The old published v0.2.0 member list remains valid, but the same omission
# is never accepted for a later version. New archives retain NOTICE exactly.
cp THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256 "$root/payload/"
tar -czf "$root/release/agent-computer-$tag-$target.tar.gz" -C "$root/payload" \
    agent-computer LICENSE THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256
make_sums
bash ./install.sh --version "$tag" --release-dir "$root/release" --bin-dir "$root/old-notice-install"
[ ! -e "$root/old-notice-install"/.agent-computer-notices-*/NOTICE ]
tag=v0.2.1
make_release 0.2.1
tar -czf "$root/release/agent-computer-$tag-$target.tar.gz" -C "$root/payload" \
    agent-computer LICENSE THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256
make_sums
assert_refuses 'release notices missing'
bash packaging/render-formula.sh "$tag" "$root/release/SHA256SUMS" > "$root/future.rb"
grep -Fx '    pkgshare.install "NOTICE"' "$root/future.rb"
tag=v0.2.0

# A complete top-level function definition without its EOF invocation is inert.
sed '$d' ./install.sh | HOME="$root/partial-home" bash -s -- --version "$tag" --release-dir "$root/release"
[ ! -e "$root/partial-home" ]
printf 'Offline installer and formula fixtures passed.\n'
