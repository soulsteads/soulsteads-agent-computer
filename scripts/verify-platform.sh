#!/usr/bin/env bash
# Fresh trusted checkout only; review the Platform revision and manifest pin together.
set -euo pipefail
PLATFORM_COMMIT=46b6f52cf56e80fc1bd312604eeb3c8795de116d
PLATFORM_MANIFEST_SHA=30176374fb7cf22d9ace982751d25be40a9926f94ee1edc8d9a6015141d6d640
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_TERMINAL_PROMPT=0 GIT_ALLOW_PROTOCOL=https
[[ "$PLATFORM_COMMIT" =~ ^[0-9a-f]{40}$ ]]
[[ -f .gitmodules && ! -L .gitmodules ]]
modules=$(git rev-parse HEAD:.gitmodules)
[[ "$(git ls-tree HEAD -- .gitmodules)" == "100644 blob $modules"$'\t.gitmodules' ]]
[[ "$(git ls-files --stage -- .gitmodules)" == "100644 $modules 0"$'\t.gitmodules' ]]
[[ "$(git hash-object --no-filters .gitmodules)" == "$modules" ]]
git config --no-includes --blob HEAD:.gitmodules -z --list |
  cmp -s - <(printf '%s\0' $'submodule.platform.path\nplatform' \
    $'submodule.platform.url\nhttps://github.com/soulsteads/soulsteads-platform')
[[ "$(git ls-tree HEAD -- platform)" == "160000 commit $PLATFORM_COMMIT"$'\tplatform' ]]
[[ "$(git ls-files --stage -- platform)" == "160000 $PLATFORM_COMMIT 0"$'\tplatform' ]]
# Fresh checkout: no pre-existing local submodule URL override.
if git config --local --get-all submodule.platform.url >/dev/null; then
  exit 1
fi
git -c submodule.recurse=false -c credential.helper= submodule update --init --checkout -- platform
python3 -B platform/tooling/component_bundle.py verify-consumer \
  --consumer . \
  --bundle vendor/soulsteads-platform \
  --commit "$PLATFORM_COMMIT" \
  --component python-release \
  --component rust-strict-json \
  --component rust-local-decision \
  --component ui-theme \
  --component rust-database \
  --component rust-config-store \
  --component rust-config-reviews \
  --component rust-config-cli \
  --component rust-config-sqlite \
  --component rust-config-postgres \
  --component rust-product-settings \
  --component ui-config-storage \
  --component ui-config-storage-css \
  --manifest-sha256 "$PLATFORM_MANIFEST_SHA"
# Exact shared Apache terms; preserve the upstream attribution in the root NOTICE.
python3 -B - <<'PYLEGAL'
from pathlib import Path
def terms(path):
    raw, marker, _ = Path(path).read_bytes().partition(b'END OF TERMS AND CONDITIONS')
    if not marker:
        raise SystemExit(f"missing Apache terms in {path}")
    return raw.strip()
if terms("LICENSE") != terms("platform/LICENSE"):
    raise SystemExit("root Apache terms differ from Platform")
if Path("NOTICE").read_bytes().count(Path("platform/NOTICE").read_bytes()) != 1:
    raise SystemExit("root NOTICE must retain the Platform attribution exactly once")
PYLEGAL
(cd vendor && shasum -a 256 -c soulsteads-platform.sha256)

# Independently reviewed source-only developer build helper (not the runtime gitlink).
# Platform cc6410ff3541553e01b439a13b464e6fe24d865a; manifest SHA-256:
# 3acb9dde07738eebe58d3f11fbcb55e620de1c2619c4439c6dd1fc27977f0f2e
printf '%s  %s\n' '63f909549c59d375affb37ab40a3cf3dc72198af565256afda91589af4079866' 'vendor/soulsteads-build.sha256' | shasum -a 256 -c -
(cd vendor && shasum -a 256 -c soulsteads-build.sha256)

# Self-contained root installer derives release/source fragments from Platform
# 147755eab640fb8271acab05cb8f6dd97f81062c and verified publisher from draft
# 09b3be7a08c2f7624a92e8a3aad141b46aefbeaf (#22); not the runtime gitlink.
[[ -f install.sh && ! -L install.sh && -x install.sh ]]
printf '%s  %s\n' 'f8445a97c4875a84b4675b06daa82b3d853a6c5cf87c6bcce7f4c5d15de8685c' 'install.sh' | shasum -a 256 -c -

verified_publisher_sha=$(awk '$0 == "# BEGIN PLATFORM VERIFIED RELEASE PUBLISH" { inside=1; next } $0 == "# END PLATFORM VERIFIED RELEASE PUBLISH" { inside=0; next } inside { print }' install.sh | shasum -a 256)
[[ ${verified_publisher_sha%% *} == 'b036558a788762511c3b3af35b72e5f17c27c5e7008e44826c72ea5e4dd3108d' ]]
