#!/usr/bin/env bash
# Keep the invocation at EOF: reading a partial piped script must not install.
agent_computer_install() (
    set -euo pipefail
    umask 077

    die() { printf 'agent-computer install: %s\n' "$*" >&2; exit 1; }
    base="https://github.com/soulsteads/soulsteads-agent-computer"
    source_verify=scripts/verify-platform.sh
    executables=agent-computer
    require() { command -v "$1" >/dev/null || die "missing $1"; }
    # SPDX-License-Identifier: Apache-2.0
# The published release is the authority for dynamic installs. No user-supplied
# host, metadata endpoint, shell interpolation, arbitrary asset, or fallback.
resolve_tag() {
  local endpoint response effective code
  explicit_release_tag=${version:-}
  if [[ -n $version ]]; then
    endpoint="$base/releases/tag/$version"
  else
    endpoint="$base/releases/latest"
  fi
  response=$(curl -q --fail --silent --show-error --head --location --max-redirs 5 \
    --proto '=https' --proto-redir '=https' --connect-timeout 15 --max-time 30 \
    --output /dev/null --write-out '%{http_code}\t%{url_effective}' "$endpoint") \
    || die 'Could not resolve the official published GitHub release.'
  IFS=$'\t' read -r code effective <<< "$response"
  [[ $code == 200 && $effective == "$base/releases/tag/"* ]] || die 'Unexpected published release location.'
  tag=${effective#"$base/releases/tag/"}
  [[ $tag =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-pre)?$ && ${#tag} -le 40 \
    && $response == "$code"$'\t'"$base/releases/tag/$tag" ]] || die 'Expected a concrete numeric release tag.'
  [[ -n $version || $tag != *-pre ]] || die 'Prereleases require an explicit --version.'
  [[ -z $version || $version == "$tag" ]] || die 'Published tag differs from the requested version.'
}

fetch() {
  local output=$1 limit=$2 duration=$3 url=$4 response code effective host
  response=$(curl -q --fail --silent --show-error --location --max-redirs 5 \
    --proto '=https' --proto-redir '=https' --connect-timeout 15 --max-time "$duration" \
    --max-filesize "$limit" --output "$output" --write-out '%{http_code}\t%{url_effective}' "$url") \
    || die 'GitHub download failed; no artifact was installed.'
  IFS=$'\t' read -r code effective <<< "$response"
  [[ $code == 200 && $effective == https://* ]] || die 'GitHub did not return a successful download.'
  host=${effective#https://}
  host=${host%%/*}
  case "$host" in
    github.com|release-assets.githubusercontent.com|objects.githubusercontent.com) ;;
    *) die 'Unexpected GitHub release attachment location.';;
  esac
  [[ $(wc -c < "$output" | tr -d ' ') -le $limit ]] || die 'Release download exceeds the approved size.'
}

# Only an explicitly selected, officially published prerelease can have an
# incomplete matrix. The public API is authoritative for channel and the
# selected asset's uploaded digest; an older stable tag is not a prerelease.
verify_partial_prerelease() {
  local metadata="$1.release.json" endpoint response
  [[ -n ${explicit_release_tag:-} && $explicit_release_tag == "$tag" ]] || die 'SHA256SUMS is missing the required release payloads.'
  command -v jq >/dev/null || die 'An incomplete prerelease requires jq to verify official GitHub metadata. Install jq or wait for the complete release.'
  [[ $base =~ ^https://github\.com/soulsteads/[a-z0-9-]+$ ]] || die 'Unexpected official release repository.'
  endpoint="https://api.github.com/repos/${base#https://github.com/}/releases/tags/$tag"
  # Do not redirect, authenticate, or parse metadata using text patterns.
  response=$(curl -q --fail --silent --show-error --proto '=https' \
    --connect-timeout 15 --max-time 30 --max-filesize 1048576 \
    --header 'Accept: application/vnd.github+json' --output "$metadata" \
    --write-out '%{http_code}\t%{url_effective}' "$endpoint") \
    || die 'Could not verify official prerelease metadata.'
  [[ $response == 200$'\t'"$endpoint" && $(wc -c < "$metadata" | tr -d ' ') -le 1048576 ]] \
    || die 'Unexpected official prerelease metadata response.'
  jq -e -s --arg tag "$tag" --arg asset "$asset" --arg digest "sha256:$digest" '
    length == 1 and (.[0] |
      type == "object" and .tag_name == $tag and .draft == false and .prerelease == true
      and (.assets | type == "array" and
        ([.[] | select(.name == $asset)] | length == 1 and
          .[0].state == "uploaded" and .[0].digest == $digest)))
  ' "$metadata" >/dev/null 2>&1 || die 'Incomplete release is not a verified published prerelease with the selected asset.'
}

verify_checksum_manifest() {
  local manifest=$1 row name sum count=0 seen=$'\n'
  local pattern='^([a-f0-9]{64})  ([A-Za-z0-9_+.-]+)$'
  digest=
  # Product adapter supplies exact full payload names (never globs or guesses).
  # Reject malformed lines, duplicates, unknown names, incomplete final
  # lines and a missing selected digest. Only verified explicit prereleases
  # may omit other payloads.
  while true; do
    row=
    if ! IFS= read -r row; then
      [[ -z $row ]] || die 'Incomplete SHA256SUMS line.'
      break
    fi
    [[ $row =~ $pattern ]] || die 'Malformed SHA256SUMS line.'
    sum=${BASH_REMATCH[1]} name=${BASH_REMATCH[2]}
    [[ $expected_names == *$'\n'"$name"$'\n'* ]] || die 'Unexpected SHA256SUMS payload.'
    [[ $seen != *$'\n'"$name"$'\n'* ]] || die 'Duplicate SHA256SUMS payload.'
    seen="$seen$name"$'\n'
    count=$((count+1))
    if [[ $name == "$asset" ]]; then digest=$sum; fi
  done < "$manifest"
  [[ -n $digest && $count -le $expected_count ]] || die 'SHA256SUMS is missing the required release payloads.'
  if [[ -n ${required_manifest_name:-} ]]; then
    [[ $seen == *$'\n'"$required_manifest_name"$'\n'* ]] || die 'SHA256SUMS is missing a required product metadata payload.'
  fi
  if [[ $count != "$expected_count" ]]; then
    verify_partial_prerelease "$manifest"
  fi
}
    # SPDX-License-Identifier: Apache-2.0
# Source acquisition only. A generated product installer supplies fixed base,
# source_verify, private work, die and require. The caller owns its lock,
# build output, publication and any separately authorized setup.
git_safe() { git -c credential.helper= -c submodule.recurse=false -c http.followRedirects=false "$@"; }

resolve_source() {
  local inherited_git ref branch
  require git
  # Discard inherited Git configuration/identity. A caller may be inside a
  # checkout whose local URL rewrites differ from official source, or set
  # TMPDIR inside that checkout.
  for inherited_git in ${!GIT_@}; do unset "$inherited_git"; done
  export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
  export GIT_TERMINAL_PROMPT=0 GIT_ALLOW_PROTOCOL=https GIT_ASKPASS=/bin/false
  export GIT_CEILING_DIRECTORIES="$work"
  git_safe init -q --bare --template= "$work/lookup"
  ref=$(git_safe -C "$work/lookup" ls-remote --refs "$base.git" refs/heads/main) || die 'Could not resolve official source.'
  IFS=$'\t' read -r revision branch <<< "$ref"
  [[ $revision =~ ^[a-f0-9]{40}$ && $branch == refs/heads/main && $ref == "$revision"$'\t'"$branch" ]] || die 'Invalid source revision.'
}

checkout_source() {
  source_dir="$work/source"
  [[ ${revision:-} =~ ^[a-f0-9]{40}$ && ! -e $source_dir && ! -L $source_dir ]] || die 'Invalid or already prepared source checkout.'
  git_safe init -q --template= "$source_dir"
  git_safe -C "$source_dir" remote add origin "$base.git"
  git_safe -C "$source_dir" fetch --no-tags --depth=1 origin "$revision" || die 'Could not fetch the exact source revision.'
  git_safe -C "$source_dir" checkout -q --detach "$revision" || die 'Could not check out official source.'
  (
    cd "$source_dir"
    [[ $(git rev-parse HEAD) == "$revision" ]] || die 'Source revision mismatch.'
    [[ -f build.sh && ! -L build.sh && -x build.sh ]] || die 'This source revision has no supported build.sh.'
    [[ $(git ls-tree HEAD -- build.sh) == 100755\ blob\ *$'\tbuild.sh' ]] || die 'Source build entrypoint is not tracked.'
  )
}

verify_source_checkout() (
  cd "$source_dir"
  [[ $(git rev-parse HEAD) == "$revision" ]] || die 'Source revision mismatch.'
  # Existing reviewed consumers have exactly one canonical Platform submodule.
  [[ $(git ls-tree -r HEAD | awk '$1 == "160000" {print $4}') == platform ]] || die 'Unexpected source submodules.'
  [[ -f .gitmodules && ! -L .gitmodules ]] || die 'Missing canonical Platform submodule declaration.'
  git config --no-includes --blob HEAD:.gitmodules -z --list |
    cmp -s - <(printf '%s\0' $'submodule.platform.path\nplatform' \
      $'submodule.platform.url\nhttps://github.com/soulsteads/soulsteads-platform') || die 'Unexpected source submodule URL.'
  case "$source_verify" in
    scripts/verify-platform.sh|scripts/verify-platform-source.sh|scripts/verify-platform-checkout.sh) ;;
    *) die 'Unknown product source verification hook.';;
  esac
  [[ -f "$source_verify" && ! -L "$source_verify" ]] || die 'Missing source verification hook.'
  entry=$(git ls-tree HEAD -- "$source_verify")
  [[ $entry == 100755\ blob\ *$'\t'"$source_verify" || $entry == 100644\ blob\ *$'\t'"$source_verify" ]] || die 'Source verification hook is not a tracked regular file.'
  bash "$source_verify"
)
    # SPDX-License-Identifier: Apache-2.0
# Private staged executable probe. identity is a fixed reviewed adapter
# literal. No publication or product initialization; caller owns diagnostics.
probe_version() {
  local executable=$1 expected=${2-} identity=${3:-$executables} reported probe_dir
  version_probe_error=
  verified_version=
  probe_dir=$(mktemp -d "$work/version-home.XXXXXXXX") || {
    version_probe_error='Could not prepare the private version check.'
    return 1
  }
  # A checksum proves bytes, not compatibility. Run only --version with an
  # isolated HOME and no inherited configuration, credentials or product env.
  chmod 700 "$executable" || {
    version_probe_error='Could not prepare the staged executable.'
    return 1
  }
  reported=$(cd "$probe_dir" && env -i PATH="$PATH" HOME="$probe_dir" TMPDIR="$work" \
    XDG_CONFIG_HOME="$probe_dir/.config" XDG_DATA_HOME="$probe_dir/.local/share" \
    "$executable" --version 2>/dev/null) || {
    version_probe_error='The verified executable cannot run on this system.'
    return 1
  }
  if [[ -n $expected ]]; then
    [[ $reported == "$identity $expected" ]] || {
      version_probe_error='Executable version differs from the selected release.'
      return 1
    }
  else
    [[ $reported == "$identity "* && ${#reported} -le 128 && $reported != *$'\n'* ]] || {
      version_probe_error='Source executable did not report the expected product identity.'
      return 1
    }
  fi
  verified_version=$reported
}
    install_directory() {
  local path=$1 action=${2:-check} rest part next parent=/ owner=0 mode metadata identity
  local error="Unsafe install directory: $path. Use an absolute user-owned path without symlink or group/world-writable components."
  if [[ $action == temp ]]; then
    error="Unsafe temporary directory: $path. Set TMPDIR to a private directory you own or use the system temporary directory."
  fi
  [[ $path == /* && $path != */ && $path != *//* && $path != *$'\n'* && $path != *$'\r'* ]] || die "$error"
  rest=${path#/}
  while [[ -n $rest ]]; do
    part=${rest%%/*}
    if [[ $rest == */* ]]; then rest=${rest#*/}; else rest=; fi
    [[ $part != . && $part != .. ]] || die "$error"
    next=${parent%/}/$part
    [[ ! -L $next ]] || die "$error"
    if [[ ! -e $next ]]; then
      [[ $owner == "$EUID" && $action != existing && $action != temp ]] || die "$error"
      if [[ $action == create ]]; then
        # Concurrent installs may have made the same directory. Check it below.
        mkdir -m 700 -- "$next" 2>/dev/null || [[ -d $next ]] || die "Cannot create install directory: $next"
      else
        parent=$next
        continue
      fi
    fi
    [[ -d $next && ! -L $next ]] || die "$error"
    metadata=$(stat "${stat_args[@]}" "$next") || die "$error"
    read -r owner mode identity <<< "$metadata"
    [[ $mode =~ ^[0-7]{1,4}$ && ( $owner == 0 || $owner == "$EUID" ) ]] || die "$error"
    # Only the download scratch parent may be a root-owned sticky directory.
    if [[ $action == temp && -z $rest && $owner == 0 ]] && (( (8#$mode & 01000) != 0 )); then return; fi
    (( (8#$mode & 0022) == 0 )) || die "$error"
    parent=$next
  done
  [[ $owner == "$EUID" ]] || die "$error"
  if [[ $action == create || $action == existing ]]; then printf '%s\n' "$identity"; fi
}
# BEGIN PLATFORM VERIFIED RELEASE PUBLISH
# SPDX-License-Identifier: Apache-2.0
# Requires installer-common.sh's install_directory and caller's die/stat_args.
# Call ONLY after the selected official release, manifest, archive, platform
# and exact staged executable version have been verified. Never run the
# incumbent. Distinct-byte replacement is restricted to the canonical
# user-owned product pathname, not arbitrary custom installation directories.
# This validates the reserved location/metadata, not historic provenance.
verified_release_identity() {
  local file=$1 metadata owner bits links identity
  [[ -f $file && ! -L $file && -O $file && -x $file ]] || return 1
  metadata=$(stat -c '%u %a %h %d:%i' -- "$file" 2>/dev/null ||
             stat -f '%u %Lp %l %d:%i' "$file") || return 1
  read -r owner bits links identity <<< "$metadata"
  [[ $owner == "$EUID" && $bits =~ ^[0-7]{1,4}$ && $links == 1 &&
     $identity =~ ^[0-9]+:[0-9]+$ ]] || return 1
  (( (8#$bits & 07022) == 0 && (8#$bits & 0100) != 0 )) || return 1
  [[ -f $file && ! -L $file && -O $file ]] || return 1
  printf '%s\n' "$identity"
}

# stdout: exactly installed, unchanged, or replaced. An optional explicitly
# supplied before function runs only before distinct canonical replacement
# (destination, old identity, private source directory), stdout to stderr.
# An optional after function runs under the same lock for all successful
# publication outcomes (destination, status, private source directory).
# Its stdout becomes private .platform-release-guidance for the caller to
# print after success. Hooks may save private state in the source directory.
# No service is managed by default; adapters explicitly supply reviewed hooks.
publish_verified_release() (
  set -euo pipefail
  umask 077
  local source=$1 directory=$2 mode=$3 expected=$4 hook=${5:-} after=${6:-}
  local name=${source##*/} destination="$directory/$expected" source_dir="${source%/*}"
  local identity former current staged_identity result lock stage= source_mode
  local publication_attempted=0 published=0 callback code guidance
  [[ ( $expected =~ ^soulsteads-[a-z0-9][a-z0-9-]*$ || $expected == agent-computer ) && $name == "$expected" &&
     ( $mode == 0700 || $mode == 0755 ) && $source == /* &&
     -f $source && ! -L $source && -O $source && -s $source ]] ||
    die 'Expected the exact verified staged product executable.'
  [[ -d $source_dir && ! -L $source_dir && -O $source_dir &&
     $(cd -P -- "$source_dir" && pwd -P) == "$source_dir" ]] ||
    die 'The verified release staging directory must be private.'
  source_mode=$(stat -c '%a' -- "$source_dir" 2>/dev/null || stat -f '%Lp' "$source_dir") ||
    die 'Could not inspect the verified release staging directory.'
  [[ $source_mode =~ ^[0-7]{1,4}$ ]] && (( (8#$source_mode & 0077) == 0 )) ||
    die 'The verified release staging directory must be private.'
  for callback in "$hook" "$after"; do
    if [[ -n $callback ]]; then
      [[ $callback =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ ]] && declare -F "$callback" >/dev/null ||
        die 'Configured verified release hook is unavailable.'
    fi
  done
  identity=$(install_directory "$directory" create)
  cd -P -- "$directory"
  [[ $(stat "${stat_args[@]}" .) == *" $identity" ]] ||
    die "Install directory changed: $directory"
  lock="./.${expected}.upgrade.lock"
  mkdir -m 700 -- "$lock" 2>/dev/null ||
    die "Another install may be in progress: $directory/${lock#./}"
  cleanup_verified_publication() {
    local exit_code=$?
    if [[ $exit_code != 0 && $published == 1 ]]; then
      printf 'Publication completed at %s before later checks failed; no rollback was attempted.\n' "$destination" >&2
    elif [[ $exit_code != 0 && $publication_attempted == 1 ]]; then
      printf 'Publication was attempted at %s; verify the installed CLI before continuing. No rollback was attempted.\n' "$destination" >&2
    fi
    [[ -z $stage ]] || rm -rf -- "$stage"
    rmdir -- "$lock"
  }
  trap cleanup_verified_publication EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
  [[ $(install_directory "$directory" existing) == "$identity" ]] ||
    die "Install directory changed: $directory"

  finish_publication() {
    local state=$1 expected_identity=$2
    if [[ -n $after ]]; then
      guidance="$source_dir/.platform-release-guidance"
      [[ ! -e $guidance && ! -L $guidance ]] || die 'Private release guidance already exists.'
      (set -o noclobber; "$after" "$destination" "$state" "$source_dir" > "$guidance")
      code=$?
      [[ $code == 0 ]] || die 'Product completion failed.'
      [[ -f $guidance && ! -L $guidance && -O $guidance ]] || die 'Invalid release guidance file.'
    fi
    current=$(verified_release_identity "./$expected") || die "Could not verify installed executable: $destination"
    [[ $current == "$expected_identity" && $(install_directory "$directory" existing) == "$identity" ]] &&
      cmp -s -- "$source" "./$expected" || die "Selected executable changed before completion: $destination"
    printf '%s\n' "$state"
  }
  if [[ -e $expected || -L $expected ]]; then
    former=$(verified_release_identity "./$expected") ||
      die "Refusing unsafe existing executable: $destination"
    if cmp -s -- "$source" "./$expected"; then
      current=$(verified_release_identity "./$expected") ||
        die "Existing executable changed: $destination"
      [[ $former == "$current" && $(install_directory "$directory" existing) == "$identity" ]] ||
        die "Install location changed: $destination"
      finish_publication unchanged "$former"
      return
    fi
    [[ $directory == "$HOME/.soulsteads/bin" ]] ||
      die "Refusing to overwrite $destination outside the default product location."
    result=replaced
  else
    result=installed
  fi

  stage=$(mktemp -d ./.soulsteads-install.XXXXXXXX)
  install -m "$mode" -- "$source" "$stage/$expected"
  staged_identity=$(verified_release_identity "$stage/$expected") ||
    die "Could not verify staged executable: $destination"
  [[ $(install_directory "$directory" existing) == "$identity" ]] ||
    die "Install directory changed: $directory"
  if [[ $result == replaced ]]; then
    if [[ -n $hook ]]; then
      "$hook" "$destination" "$former" "$source_dir" >&2
      code=$?
      [[ $code == 0 ]] || die "Could not prepare verified replacement: $destination"
    fi
    current=$(verified_release_identity "./$expected") ||
      die "Existing executable changed: $destination"
    [[ $current == "$former" && "$directory" -ef . &&
       $(install_directory "$directory" existing) == "$identity" ]] ||
      die "Install location or executable changed: $destination"
    [[ $(verified_release_identity "$stage/$expected") == "$staged_identity" ]] &&
      cmp -s -- "$source" "$stage/$expected" || die "Verified release staging changed before replacement: $destination"
    # Same-directory rename: no unlink gap, no extra backup or old link.
    publication_attempted=1
    mv -f -- "$stage/$expected" "./$expected" ||
      die "Could not replace $destination"
    published=1
  else
    # No-clobber even if another actor creates the destination after the check.
    [[ $(verified_release_identity "$stage/$expected") == "$staged_identity" ]] &&
      cmp -s -- "$source" "$stage/$expected" || die "Verified release staging changed before installation: $destination"
    publication_attempted=1
    mv -n -- "$stage/$expected" "./$expected" && [[ ! -e $stage/$expected ]] ||
      die "Could not install $destination without overwriting an existing file."
    published=1
  fi
  current=$(verified_release_identity "./$expected") ||
    die "Could not verify published executable: $destination"
  [[ $current == "$staged_identity" &&
     $(install_directory "$directory" existing) == "$identity" ]] &&
     cmp -s -- "$source" "./$expected" ||
    die "Could not verify selected executable at $destination"
  finish_publication "$result" "$staged_identity"
)
# END PLATFORM VERIFIED RELEASE PUBLISH
    # Verified public-release receipt. No incumbent binary is executed.
    computer_sha256() {
        local result
        if command -v sha256sum >/dev/null 2>&1; then result=$(sha256sum < "$1") || return 1
        else result=$(shasum -a 256 < "$1") || return 1; fi
        [[ ${result%% *} =~ ^[0-9a-f]{64}$ ]] || return 1
        printf '%s\n' "${result%% *}"
    }
    receipt_content() {
        printf '%s\n' 'agent-computer verified public release v1' "path=$bindir/agent-computer" "target=$target" "sha256=$1"
    }
    valid_receipt() {
        local file=$1 hash=$2 owner mode identity links
        [[ -f $file && ! -L $file ]] || return 1
        read -r owner mode identity <<< "$(stat "${stat_args[@]}" "$file")"
        links=$(stat "${receipt_link_args[@]}" "$file") || return 1
        [[ $owner == "$EUID" && $mode == 600 && $links == 1 ]] || return 1
        receipt_content "$hash" | cmp -s - "$file" || return 1
        [[ -f $file && ! -L $file && $(stat "${stat_args[@]}" "$file") == "$owner $mode $identity" && $(stat "${receipt_link_args[@]}" "$file") == 1 ]]
    }
    known_public_binary() {
        # Receipt-less compatibility: exact executable SHA-256 values derived
        # from the official v0.2.0 and v0.3.0 platform archives after verifying
        # each archive against its published SHA256SUMS. No old executable run.
        case "$target:$1" in
          x86_64-unknown-linux-gnu:8ed186377d51181db6cecf27a348ca4490952ee32d5c6e4bc966e368d20befbc|\
          aarch64-unknown-linux-gnu:ce78379ca2d1908d9a26234cd6f8f20d89c51e28eea806f45f7b10b39a889067|\
          aarch64-apple-darwin:d4fb84d29f43955b9b198b6c9ec5da7e928a12da720c4f4442b60c8d0871466a|\
          x86_64-apple-darwin:fd72bfbc238b049955ff56ae965d690112735a18ce837d280fc41deaace7f1bc|\
          x86_64-unknown-linux-gnu:2c0589dcbbca4bb9274568d655efcdefea7b6693a0fcf55fa4c90786d51250ea|\
          aarch64-unknown-linux-gnu:a831b5cf4bf78197e515601fae8f1b72ee2b55f280eb9182ed3ecc9ab781bef7|\
          aarch64-apple-darwin:ea47a735a2c347ee824e7ad47432876a55da99b8ba2e4f85182408bc7ea81494|\
          x86_64-apple-darwin:7f44958a3f21d253895cc3eb1975c2274c3436a55152acc6b5f557a3727e3d68) return 0;;
          *) return 1;;
        esac
    }
    computer_admit_replacement() {
        local incumbent=$1 previous_identity=$2 hash
        hash=$(computer_sha256 "$incumbent") || return 1
        [[ $(stat "${stat_args[@]}" "$incumbent") == *" $previous_identity" ]] || return 1
        if known_public_binary "$hash" || valid_receipt "$bindir/.agent-computer-verified-$hash" "$hash"; then
            return 0
        fi
        printf '%s\n' 'Existing CLI bytes are not a known verified Computer release. Use --replace only if you intend to replace this file.' >&2
        return 1
    }
    record_verified_release() (
        local hash=$1 directory_identity=$2 name stage
        name=".agent-computer-verified-$hash"
        [[ $(install_directory "$bindir" existing) == "$directory_identity" ]] || die 'Install directory changed.'
        if [[ -e $bindir/$name || -L $bindir/$name ]]; then
            valid_receipt "$bindir/$name" "$hash" || die 'Verified release receipt conflicts.'
            return
        fi
        stage=$(mktemp -d "$bindir/.agent-computer-receipt.XXXXXXXX")
        trap 'rm -rf -- "$stage"' EXIT
        receipt_content "$hash" > "$stage/$name"
        chmod 600 "$stage/$name"
        cd -P -- "$bindir"
        [[ $(install_directory "$bindir" existing) == "$directory_identity" ]] || die 'Install directory changed.'
        if ln -- "$stage/$name" . 2>/dev/null; then
            [[ ! -L $name && $name -ef $stage/$name ]] || die 'Could not verify release receipt.'
            # Remove the staging hard link before validating the final receipt.
            rm -- "$stage/$name"
        fi
        valid_receipt "$bindir/$name" "$hash" || die 'Could not record verified release receipt.'
    )
    computer_record_verified() {
        local destination=$1 hash
        [[ $destination == "$bindir/agent-computer" ]] || return 1
        hash=$(computer_sha256 "$destination") || return 1
        [[ $hash == "$new_hash" ]] || return 1
        record_verified_release "$hash" "$install_identity"
    }

    usage() {
        cat <<'USAGE'
Usage: bash install.sh                       # install the latest stable public release
       bash install.sh --replace             # explicitly replace a differing installed CLI
       bash install.sh --source [--replace] [--bin-dir ABSOLUTE_PATH]
       bash install.sh [--version vX.Y.Z | --source] --dry-run
       bash install.sh --version vX.Y.Z [--bin-dir ABSOLUTE_PATH]
       bash install.sh --version vX.Y.Z --release-dir ABSOLUTE_PATH [--bin-dir ABSOLUTE_PATH]
       bash install.sh --version vX.Y.Z --github-cli [--bin-dir ABSOLUTE_PATH]

Install a versioned agent-computer release into ~/.soulsteads/bin by default.
Use --release-dir for already downloaded assets and SHA256SUMS, or
--github-cli with an already authenticated GitHub CLI for a private release.
Default and exact public releases update a verified Computer CLI in the
normal user-owned location. Identical bytes are reused; an unknown incumbent
requires --replace. Custom and source installs keep their existing
no-clobber and explicit replacement behavior. This does not install Podman,
change permissions, or start a service. An incomplete public prerelease
requires jq to verify its available selected archive.
USAGE
    }

    version= tag= bindir= release_dir= via_gh=false source=0 dry_run=0 replace=0
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --help|-h) usage; exit 0 ;;
            --github-cli) [ "$via_gh" = false ] || die "duplicate --github-cli"; via_gh=true; shift ;;
            --source) [ "$source" = 0 ] || die "duplicate --source"; source=1; shift ;;
            --dry-run) [ "$dry_run" = 0 ] || die "duplicate --dry-run"; dry_run=1; shift ;;
            --replace) [ "$replace" = 0 ] || die "duplicate --replace"; replace=1; shift ;;
            --version|--bin-dir|--release-dir)
                [ "$#" -ge 2 ] && [ -n "$2" ] || die "missing value for $1"
                case "$1" in
                    --version) [ -z "$version" ] || die "duplicate --version"; version=$2 ;;
                    --bin-dir) bindir=$2 ;;
                    --release-dir) release_dir=$2 ;;
                esac
                shift 2 ;;
            *) die "unknown option: $1" ;;
        esac
    done
    if [ -n "$version" ]; then
        [[ "$version" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-pre)?$ && ${#version} -le 40 ]] ||
            die "supply an exact release tag with --version vX.Y.Z or vX.Y.Z-pre"
    fi
    if [ "$source" = 1 ]; then
        [ -z "$version" ] && [ -z "$release_dir" ] && [ "$via_gh" = false ] || die "--source cannot be combined with a release selection"
    elif [ -n "$release_dir" ] || [ "$via_gh" = true ]; then
        [ -n "$version" ] || die "offline or authenticated downloads require an exact --version"
        [ "$dry_run" = 0 ] || die "--dry-run is for the public release or source selection"
    fi
    [ "$dry_run" = 0 ] || [ "$replace" = 0 ] || die "--replace is not needed for --dry-run"
    replace_allowed=$replace
    # A previously supported exact-version command intentionally replaces its
    # installed CLI, including offline and expressly authenticated routes.
    [ -z "$version" ] || replace_allowed=1
    tag=$version
    [ -n "$bindir" ] || bindir="${HOME:?HOME is not set}/.soulsteads/bin"
    [[ "$bindir" = /* ]] || die "--bin-dir must be an absolute path"
    canonical_public=0
    if [[ $source == 0 && -z $release_dir && $via_gh == false && $bindir == "$HOME/.soulsteads/bin" ]]; then
        canonical_public=1
    fi
    if [ -n "$release_dir" ]; then
        [[ "$release_dir" = /* ]] || die "--release-dir must be an absolute path"
        [ "$via_gh" = false ] || die "choose either --release-dir or --github-cli"
    fi

    case "$(uname -s):$(uname -m)" in
        Linux:x86_64) target=x86_64-unknown-linux-gnu ;;
        Linux:aarch64|Linux:arm64) target=aarch64-unknown-linux-gnu ;;
        Darwin:arm64) target=aarch64-apple-darwin ;;
        Darwin:x86_64) target=x86_64-apple-darwin ;;
        *) die "no release package for this platform (supported: x86-64 and ARM64 on Linux and macOS)" ;;
    esac
    repo=soulsteads/soulsteads-agent-computer
    temp_dir=${TMPDIR:-/tmp}
    if [[ $source == 1 || $canonical_public == 1 ]]; then
        [[ $EUID != 0 && ${HOME:-} == /* && $temp_dir == /* ]] || die 'Run source builds as an ordinary user with absolute HOME and TMPDIR.'
        require stat
        if stat -c '%u %a %d:%i' / >/dev/null 2>&1; then
            stat_args=(-c '%u %a %d:%i')
            receipt_link_args=(-c '%h')
        else
            stat_args=(-f '%u %Lp %d:%i')
            receipt_link_args=(-f '%l')
        fi
        bindir=${bindir%/}
        install_directory "$bindir"
        temp_dir=$(cd -P -- "$temp_dir" && pwd -P) || die 'Could not resolve TMPDIR.'
        install_directory "$temp_dir" temp
    fi
    tmp=$(mktemp -d "$temp_dir/agent-computer-install.XXXXXXXX")
    staging= staging_dir=
    cleanup() {
        [ -z "$staging" ] || rm -f -- "$staging"
        [ -z "$staging_dir" ] || rmdir -- "$staging_dir"
        rm -rf -- "$tmp"
    }
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    work=$tmp
    if [ "$source" = 1 ]; then
                resolve_source
        if [ "$dry_run" = 1 ]; then
            printf 'Agent Computer source (%s)\nCommit: %s\n' "$target" "$revision"
            exit 0
        fi
        checkout_source
        (
            cd "$source_dir"
            [[ $(git rev-parse HEAD) == "$revision" ]] || die 'Source revision mismatch.'
            [[ -f build.sh && ! -L build.sh && -x build.sh && -f Cargo.lock && ! -L Cargo.lock ]] || die 'This source revision has no supported locked build.sh.'
            [[ $(git ls-tree HEAD -- build.sh) == 100755\ blob\ *$'\tbuild.sh' && $(git ls-tree HEAD -- Cargo.lock) == 100644\ blob\ *$'\tCargo.lock' ]] || die 'Source build or lock is not tracked.'
            verify_source_checkout
            mkdir -m 700 "$tmp/source-install"
            ./build.sh --install-dir "$tmp/source-install"
            [[ -z $(git status --porcelain --untracked-files=no) ]] || die 'Source build changed tracked files.'
            for file in LICENSE NOTICE THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256; do
                [[ -f $file && ! -L $file && -s $file && $(git ls-tree HEAD -- "$file") == 100644\ blob\ *$'\t'"$file" ]] || die 'Missing source legal notice.'
                cp -- "$file" "$tmp/$file"
            done
            shasum -a 256 -c THIRD-PARTY-NOTICES.sha256 >/dev/null || die 'Source dependency notice digest mismatch.'
            for file in Cargo.toml Cargo.lock; do
                sum=$(shasum -a 256 "$file" | cut -d ' ' -f1)
                grep -Fx "$file SHA-256: $sum" THIRD-PARTY-NOTICES >/dev/null || die 'Source dependency notice does not match locked inputs.'
            done
        )
        shopt -s nullglob dotglob
        entries=("$tmp/source-install"/*)
        [[ ${#entries[@]} == 1 && ${entries[0]} == "$tmp/source-install/agent-computer" && -f ${entries[0]} && ! -L ${entries[0]} && -x ${entries[0]} && -s ${entries[0]} ]] || die 'Source build did not produce the expected single executable.'
        cp -- "$tmp/source-install/agent-computer" "$tmp/agent-computer"
        chmod 0755 "$tmp/agent-computer"
        probe_version "$tmp/agent-computer" "" agent-computer || die "$version_probe_error"
        installed_version=$verified_version
        sum=$(shasum -a 256 "$tmp/agent-computer")
        [[ ${sum%% *} =~ ^[a-f0-9]{64}$ ]] || die 'Could not digest source executable.'
        expected="source-$revision-${sum%% *}"
        notices=true
        notice_files=(LICENSE NOTICE THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256)
    else
    if [ -z "$release_dir" ] && [ "$via_gh" = false ]; then
        command -v curl >/dev/null 2>&1 || die "curl is required to download assets"
        resolve_tag
    fi
    asset="agent-computer-${tag}-${target}.tar.gz"
    if [ -z "$release_dir" ]; then
        release_dir=$tmp
        if [ "$via_gh" = true ]; then
            command -v gh >/dev/null 2>&1 || die "--github-cli requires an authenticated GitHub CLI"
            GH_PROMPT_DISABLED=1 gh release download "$tag" --repo "$repo" --dir "$tmp" \
                --pattern "$asset" --pattern SHA256SUMS ||
                die "could not download both assets for $tag using GitHub CLI"
        else
            expected_names=$(printf '\n%s\n' \
                "agent-computer-$tag-x86_64-unknown-linux-gnu.tar.gz" \
                "agent-computer-$tag-aarch64-unknown-linux-gnu.tar.gz" \
                "agent-computer-$tag-x86_64-apple-darwin.tar.gz" \
                "agent-computer-$tag-aarch64-apple-darwin.tar.gz" \
                "agent-computer_${tag#v}-1_amd64.deb" \
                "agent-computer_${tag#v}-1_arm64.deb" \
                provenance.json)
            expected_names="$expected_names"$'\n'
            expected_count=7
            fetch "$tmp/SHA256SUMS" 65536 30 "$base/releases/download/$tag/SHA256SUMS"
            verify_checksum_manifest "$tmp/SHA256SUMS"
            if [ "$dry_run" = 1 ]; then
                printf 'Agent Computer %s (%s)\nDownload: %s\nSHA-256: %s\n' "$tag" "$target" "$base/releases/download/$tag/$asset" "$digest"
                exit 0
            fi
            fetch "$tmp/$asset" 104857600 180 "$base/releases/download/$tag/$asset"
        fi
    fi

    archive="$release_dir/$asset"
    sums="$release_dir/SHA256SUMS"
    [ -f "$archive" ] && [ -f "$sums" ] || die "expected $asset and SHA256SUMS"
    # Snapshot local files before verification so extraction uses the same bytes.
    if [ "$release_dir" != "$tmp" ]; then
        cp -- "$archive" "$tmp/$asset"
        cp -- "$sums" "$tmp/SHA256SUMS"
        archive="$tmp/$asset"
        sums="$tmp/SHA256SUMS"
    fi

    expected=
    while IFS= read -r line || [ -n "$line" ]; do
        if [[ "$line" == *"  $asset" ]]; then
            [[ "$line" =~ ^([0-9a-f]{64})\ \ (.*)$ ]] && [ "${BASH_REMATCH[2]}" = "$asset" ] ||
                die "invalid checksum entry for $asset"
            [ -z "$expected" ] || die "duplicate checksum entries for $asset"
            expected=${BASH_REMATCH[1]}
        fi
    done < "$sums"
    [ -n "$expected" ] || die "no checksum entry for $asset"

    if command -v sha256sum >/dev/null 2>&1; then
        digest=$(sha256sum < "$archive") || die "cannot checksum $asset"
    elif command -v shasum >/dev/null 2>&1; then
        digest=$(shasum -a 256 < "$archive") || die "cannot checksum $asset"
    else
        die "sha256sum or shasum is required"
    fi
    [ "${digest%% *}" = "$expected" ] || die "checksum mismatch for $asset"

    # Stream only the expected member, never extract archive paths onto the host.
    members=$(unset TAR_OPTIONS; tar -tzf "$archive") || die "invalid release archive"
    notices=false
    notice_files=(LICENSE THIRD-PARTY-NOTICES THIRD-PARTY-NOTICES.sha256)
    case "$members" in
        $'agent-computer\nLICENSE\nNOTICE\nTHIRD-PARTY-NOTICES\nTHIRD-PARTY-NOTICES.sha256')
            notices=true
            notice_files+=(NOTICE) ;;
        $'agent-computer\nLICENSE\nTHIRD-PARTY-NOTICES\nTHIRD-PARTY-NOTICES.sha256')
            # Already-published immutable archives predate the consolidated NOTICE.
            [[ "$tag" == v0.1.0 || "$tag" == v0.2.0 ]] || die "release notices missing"
            notices=true ;;
        agent-computer|$'agent-computer\nLICENSE')
            [ "$tag" = v0.1.0 ] || die "release notices missing" ;;
        *) die "release archive must contain only agent-computer and the release notices" ;;
    esac
    (unset TAR_OPTIONS; tar -xzOf "$archive" agent-computer) > "$tmp/agent-computer" || die "cannot read the release binary"
    [ -s "$tmp/agent-computer" ] || die "release binary is empty"
    chmod 0755 "$tmp/agent-computer"
    if ! probe_version "$tmp/agent-computer" "${tag#v}" agent-computer; then
        case "$version_probe_error" in
            'Executable version differs from the selected release.') die "release binary version does not match $tag" ;;
            *) die "release binary did not run on this host" ;;
        esac
    fi
    installed_version=$verified_version
    if [ "$notices" = true ]; then
        for file in "${notice_files[@]}"; do
            (unset TAR_OPTIONS; tar -xzOf "$archive" "$file") > "$tmp/$file"
            [ -s "$tmp/$file" ] || die "empty notice file"
        done
    fi
    fi

    if [[ $source == 1 || $canonical_public == 1 ]]; then
        install_identity=$(install_directory "$bindir" create)
        [[ $(install_directory "$bindir" existing) == "$install_identity" ]] || die 'Source install directory changed.'
    else
        mkdir -p -- "$bindir"
        bindir=$(cd -- "$bindir" && pwd -P)
    fi
    destination="$bindir/agent-computer"
    [ ! -L "$destination" ] && { [ ! -e "$destination" ] || [ -f "$destination" ]; } ||
        die "refusing to replace a symlink or non-file at $destination"
    same_existing=false
    same_binary() {
        [[ -f $destination && ! -L $destination && -x $destination ]] && cmp -s -- "$tmp/agent-computer" "$destination"
    }
    if [[ $canonical_public == 0 && $replace_allowed == 0 && -e $destination ]]; then
        same_binary || die 'Refusing to overwrite a differing executable. Use --replace to choose replacement explicitly.'
        same_existing=true
    fi
    if [ "$notices" = true ]; then
        # Keep notices outside PATH and retain the old set when upgrading.
        notice_dir="$bindir/.agent-computer-notices-$expected"
        if mkdir -m 700 -- "$notice_dir" 2>/dev/null; then
            for file in "${notice_files[@]}"; do
                cp -- "$tmp/$file" "$notice_dir/"
            done
        else
            [ -d "$notice_dir" ] && [ ! -L "$notice_dir" ] || die "invalid notice directory"
            for file in "${notice_files[@]}"; do
                [ -f "$notice_dir/$file" ] && [ ! -L "$notice_dir/$file" ] &&
                    cmp -s "$tmp/$file" "$notice_dir/$file" || die "release notices conflict"
            done
        fi
    fi
    if [ "$source" = 1 ]; then
        [[ $(install_directory "$bindir" existing) == "$install_identity" && ! -L "$destination" && ( ! -e "$destination" || -f "$destination" ) ]] || die 'Source install directory or destination changed.'
    fi
    if [[ $canonical_public == 1 ]]; then
        new_hash=$(computer_sha256 "$tmp/agent-computer") || die 'Could not checksum verified executable.'
        receipt="$bindir/.agent-computer-verified-$new_hash"
        if [[ -e $receipt || -L $receipt ]]; then
            valid_receipt "$receipt" "$new_hash" || die 'Verified release receipt conflicts.'
        fi
        if [[ $replace == 1 ]]; then
            result=$(publish_verified_release "$tmp/agent-computer" "$bindir" 0755 agent-computer "" computer_record_verified)
        else
            result=$(publish_verified_release "$tmp/agent-computer" "$bindir" 0755 agent-computer computer_admit_replacement computer_record_verified)
        fi
    elif [ "$replace_allowed" = 1 ]; then
        staging=$(mktemp "$bindir/.agent-computer.XXXXXXXX")
        cp -- "$tmp/agent-computer" "$staging"
        chmod 0755 "$staging"
        mv -f -- "$staging" "$destination"
        staging=
    elif [ "$same_existing" = true ]; then
        same_binary || die 'Installed executable changed; refusing to replace it.'
    else
        # Link a privately staged, correctly named file into the destination
        # directory, rather than treating the destination name as a directory.
        staging_dir=$(mktemp -d "$bindir/.agent-computer.XXXXXXXX")
        staging="$staging_dir/agent-computer"
        cp -- "$tmp/agent-computer" "$staging"
        chmod 0755 "$staging"
        if (cd -P -- "$bindir" && ln -- "$staging" . 2>/dev/null); then
            [[ ! -L $destination && $destination -ef $staging ]] || die 'Could not verify CLI publication.'
        elif ! same_binary; then
            die 'Refusing to overwrite a differing executable. Use --replace to choose replacement explicitly.'
        fi
    fi
    if [ "$source" = 1 ]; then
        printf 'Installed %s from official main %s at %s\n' "$installed_version" "$revision" "$destination"
    else
        case "${result:-installed}" in
          installed) printf 'Installed %s at %s\n' "$installed_version" "$destination";;
          unchanged) printf 'Already installed %s at %s\n' "$installed_version" "$destination";;
          replaced) printf 'Updated %s at %s\n' "$installed_version" "$destination";;
          *) die 'Unexpected verified release publication result.';;
        esac
    fi
    case ":$PATH:" in
        *":$bindir:"*) ;;
        *) printf 'Add %s to your PATH to run agent-computer by name.\n' "$bindir" ;;
    esac
    printf 'Next: %q --help\n' "$destination"
    printf '%s\n' 'No service, guest or running session was started or restarted.'
)
if true; then agent_computer_install "$@"; fi
