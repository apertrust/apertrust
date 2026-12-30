#!/usr/bin/env bash
# Apertrust, a free, non-destructive, cross-platform raw photo editor
# Copyright (C) 2026  Apertrust developers
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <http://www.gnu.org/licenses/>.

# The maintainer's tool for the keys that sign the update lists (decision 149): run by
# hand, never in CI. docs/packaging.md, Update keys, says when to run what.
#   tools/update-key.sh new CHANNEL                    make a key pair, trust its public key
#   tools/update-key.sh use CHANNEL SECRET_KEY_FILE    give its secret key to the CHANNEL's signing
#   tools/update-key.sh retire CHANNEL PUBLIC_KEY      stop trusting a public key
# CHANNEL is nightly or release. The public keys are data/update-keys.toml's, the secret
# keys are made under ~/apertrust-keys and set as the secret UPDATE_SIGNING_KEY of the
# GitHub environment of the channel's name, which `gh` must be signed in to reach. The
# nightly environment deploys from main alone, and the release one from release tags alone,
# which only maintainers may push.
# Needs minisign 2.x: 0.x makes Ed25519 keys only, and the app trusts SLH-DSA keys.
# APERTRUST_UPDATE_KEYS_FILE and APERTRUST_KEYS_DIR replace the two paths, for trying
# the tool out.
set -euo pipefail

cd "$(dirname "$0")/.."
file=${APERTRUST_UPDATE_KEYS_FILE:-data/update-keys.toml}
dir=${APERTRUST_KEYS_DIR:-$HOME/apertrust-keys}
repo=apertrust/apertrust

die() {
  echo "update-key.sh: $*" >&2
  exit 1
}

usage() {
  echo "usage: tools/update-key.sh new CHANNEL" >&2
  echo "       tools/update-key.sh use CHANNEL SECRET_KEY_FILE" >&2
  echo "       tools/update-key.sh retire CHANNEL PUBLIC_KEY" >&2
  echo "CHANNEL is nightly or release" >&2
  exit 2
}

check_channel() {
  [[ "$1" == nightly || "$1" == release ]] || usage
}

# Fails unless minisign is 2.x, the first to make SLH-DSA keys.
check_minisign() {
  command -v minisign > /dev/null || die "minisign is not installed (macOS: brew install minisign)"
  local version
  version=$(minisign -v 2>&1 | sed -n 's/^minisign \([0-9]*\)\..*/\1/p')
  [[ "$version" == 2 ]] ||
    die "minisign 2.x is needed, this is $(minisign -v 2>&1 | head -n 1): 0.x makes Ed25519 keys only. Install 2.x (macOS: brew install minisign; elsewhere a release or the source of https://github.com/jedisct1/minisign) and run this again."
}

# The public keys $file lists for channel $1, one to a line.
keys_of() {
  awk -v table="[$1]" '
    /^\[/ { in_table = ($0 == table); next }
    in_table && match($0, /"[^"]+"/) { print substr($0, RSTART + 1, RLENGTH - 2) }
  ' "$file"
}

# Writes $file with the key $3 added to, or ($2 = remove) taken out of, channel $1's list.
edit_keys() {
  local channel=$1 action=$2 key=$3 edited
  edited=$(mktemp)
  awk -v table="[$channel]" -v action="$action" -v key="$key" '
    /^\[/ { in_table = ($0 == table) }
    action == "add" && in_table && /^]/ { printf "  \"%s\",\n", key }
    action == "remove" && in_table && index($0, "\"" key "\"") { next }
    { print }
  ' "$file" > "$edited"
  cat "$edited" > "$file"
  rm -f "$edited"
}

listed() {
  [[ -n "$(keys_of "$1" | grep -Fx -- "$2" || true)" ]]
}

new() {
  local channel=$1 stamp name n=0 key
  check_minisign
  umask 077
  mkdir -p "$dir"
  chmod 700 "$dir"
  stamp=$(date +%Y%m%d)
  name=$channel-$stamp
  while [[ -e "$dir/$name.key" || -e "$dir/$name.pub" ]]; do
    n=$((n + 1))
    name=$channel-$stamp-$n
  done
  # -W: no password, as the workflow cannot type one; the file's mode, 0600, and an offline
  # backup keep it.
  minisign -G -W -p "$dir/$name.pub" -s "$dir/$name.key" > /dev/null
  key=$(sed -n 2p "$dir/$name.pub")
  [[ "$key" == U0* ]] || die "$dir/$name.pub is not an SLH-DSA key (it should start U0): $key"
  for other in nightly release; do
    ! listed "$other" "$key" || die "$key is already trusted by $other"
  done
  edit_keys "$channel" add "$key"
  cat <<NEXT
Made $dir/$name.key (secret) and $dir/$name.pub, and added
  $key
to $channel in $file.

Next:
  1. Back up $dir/$name.key offline now; it is made once and cannot be recovered.
  2. Commit $file and ship a build that trusts it; installs only trust a key their build holds.
  3. Then: tools/update-key.sh use $channel $dir/$name.key
Never commit or paste the .key file.
NEXT
}

use() {
  local channel=$1 secret=${2:-} scratch key
  [[ -f "$secret" ]] || die "no secret key file $secret"
  check_minisign
  command -v gh > /dev/null || die "gh is not installed"
  scratch=$(mktemp -d)
  # Rebuilt from the secret key, so the file is checked by what it holds, not by its name.
  minisign -R -s "$secret" -p "$scratch/key.pub" > /dev/null || {
    rm -rf "$scratch"
    die "the public key could not be made from $secret"
  }
  key=$(sed -n 2p "$scratch/key.pub")
  rm -rf "$scratch"
  listed "$channel" "$key" ||
    die "$secret is the key $key, which $file does not list for $channel: run new first, or give the channel's own key"
  # The environment deploys from the one ref its workflow signs on, so no job elsewhere can
  # read the key: the nightly's from main, the release's from release tags (the ruleset
  # "Release tags: maintainers only"). One that lets another ref deploy is refused, never
  # changed.
  local kind name
  case $channel in
  nightly) kind=branch name=main ;;
  release) kind=tag name='release-*' ;;
  esac
  printf '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}' |
    gh api -X PUT "repos/$repo/environments/$channel" --input - > /dev/null
  branches() {
    gh api "repos/$repo/environments/$channel/deployment-branch-policies" \
      --jq '[.branch_policies[] | "\(.type) \(.name)"] | sort | join(", ")'
  }
  [[ -n "$(branches)" ]] ||
    gh api -X POST "repos/$repo/environments/$channel/deployment-branch-policies" \
      -f name="$name" -f type="$kind" > /dev/null
  [[ "$(branches)" == "$kind $name" ]] ||
    die "the $channel environment deploys from $(branches): make it $kind $name alone first"
  gh secret set UPDATE_SIGNING_KEY --repo "$repo" --env "$channel" < "$secret"
  echo "Set UPDATE_SIGNING_KEY of the $channel environment to the key $key."
  echo "From the next signed list it signs; installs that trust $key accept it."
}

retire() {
  local channel=$1 key=${2:-}
  [[ -n "$key" ]] || usage
  listed "$channel" "$key" || die "$key is not a key of $channel in $file"
  [[ "$(keys_of "$channel" | wc -l)" -gt 1 ]] ||
    die "$key is the last key of $channel: new and use its successor first"
  edit_keys "$channel" remove "$key"
  cat <<NEXT
Removed $key from $channel in $file.

Next: commit it and ship a build, which no longer trusts that key. Where it leaked, installs
of earlier builds that trust only it will not trust its successor's lists either, and update
by hand from the download page. Delete its secret file, or keep it offline while installs
may still hold it.
NEXT
}

(($#)) || usage
command=$1
shift
case "$command" in
  new) (($# == 1)) || usage; check_channel "$1"; new "$1" ;;
  use) (($# == 2)) || usage; check_channel "$1"; use "$@" ;;
  retire) (($# == 2)) || usage; check_channel "$1"; retire "$@" ;;
  *) usage ;;
esac
