#!/bin/bash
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

# Builds apertrust-cli for Android with cargo-ndk, pushes it to the device adb sees, and
# runs it there over `adb shell` (docs/crates.md, Android):
#
#   tools/android-cli.sh gpu
#   tools/android-cli.sh --raw test-images/x.ARW export raws/x.ARW -o x.png
#   tools/android-cli.sh --no-build -d perf preview raws/x.ARW
#
# Everything lives in /data/local/tmp/apertrust on the device, the shell user's one
# writable folder: the CLI, the raws pushed with --raw in its raws/, and the user data
# folder, so a settings.toml pushed there is read; the CLI runs in it, so relative paths
# are from it. With no command, it only builds and pushes. It needs cargo-ndk, the NDK
# (ANDROID_NDK_HOME) and adb (on the PATH, or ADB).

set -euo pipefail

cd "$(dirname "$0")/.."

usage="usage: tools/android-cli.sh [--no-build] [--raw FILE]... [CLI ARGUMENTS...]"

# Vulkan's first API level, Android 7.0's.
platform=24
remote=/data/local/tmp/apertrust
adb="${ADB:-adb}"

build=1
raws=()
while (($#)); do
  case "$1" in
    --no-build) build=0 ;;
    --raw)
      (($# > 1)) || { echo "$usage" >&2; exit 2; }
      raws+=("$2")
      shift
      ;;
    -h | --help) echo "$usage"; exit 0 ;;
    *) break ;;
  esac
  shift
done

if ((build)); then
  cargo ndk -t arm64-v8a --platform "$platform" build --release -p apertrust-cli
fi

"$adb" shell mkdir -p "$remote/raws"
"$adb" push "${CARGO_TARGET_DIR:-target}/aarch64-linux-android/release/apertrust-cli" \
  "$remote/apertrust-cli"
"$adb" shell chmod 755 "$remote/apertrust-cli"
for raw in ${raws[@]+"${raws[@]}"}; do
  "$adb" push "$raw" "$remote/raws/"
done

(($#)) || exit 0

# adb shell hands one line to the device's sh: each argument single-quoted.
command="cd $remote && APERTRUST_USER_DATA_DIR=$remote ./apertrust-cli"
for argument in "$@"; do
  command+=" '${argument//\'/\'\\\'\'}'"
done
exec "$adb" shell "$command"
