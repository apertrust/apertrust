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

# Runs clippy over the workspace, failing on any warning.
#   tools/clippy.sh         this machine's platform, as `cargo clippy` checks it
#   tools/clippy.sh --all   Linux, Windows, macOS and Android too, the platforms CI checks,
#                           from any machine (pre-commit's manual stage)
# Clippy compiles but never links, so another platform needs only its standard library,
# which rustup adds to the pinned toolchain the first time; its build has a folder of its
# own in target/, about 2 GB. The machine's own platform is checked without --target, so
# it shares cargo's usual build. With --all every platform is checked, and the script
# fails if any of them has a warning.
# A build script is compiled for this machine, whatever --target says, so its code for
# another platform is checked only where cfg!() chooses it at run time, not #[cfg]:
# crates/app/build.rs's Windows resources (winresource) are, and run on Windows alone.
# Android, where the CLI builds (docs/crates.md, Android), needs the NDK: android-activity's
# build script compiles GameActivity's C and C++ glue for apertrust-display (decision 122),
# under clippy too. The NDK is ANDROID_NDK_HOME, or else ANDROID_NDK_LATEST_HOME, as CI's
# Ubuntu runner sets both; its clang is handed to the build scripts for that target alone.
# The app and the design system are left out there until they choose their activity.
set -euo pipefail

cd "$(dirname "$0")/.."

host="$(rustc -vV | sed -n 's/^host: //p')"
case "${1:-}" in
  # CI's runners: Linux and Windows on x86-64, macOS on Apple silicon; Android on arm64.
  --all)
    targets=(x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin
      aarch64-linux-android)
    ;;
  "") targets=("$host") ;;
  *)
    echo "usage: tools/clippy.sh [--all]" >&2
    exit 2
    ;;
esac

failed=()
for target in "${targets[@]}"; do
  echo "clippy: $target"
  if [[ "$target" == "$host" ]]; then
    cargo clippy --workspace --all-targets -- -D warnings || failed+=("$target")
  else
    rustup target add "$target"
    if [[ "$target" == *-android ]]; then
      ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}
      if [[ -z "$ndk" ]]; then
        echo "clippy: $target needs the NDK: set ANDROID_NDK_HOME" >&2
        failed+=("$target")
        continue
      fi
      bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
      # API level 30, the app's (decision 122); the compilers' names hold it.
      CC_aarch64_linux_android="$bin/aarch64-linux-android30-clang" \
        CXX_aarch64_linux_android="$bin/aarch64-linux-android30-clang++" \
        AR_aarch64_linux_android="$bin/llvm-ar" \
        cargo clippy --workspace --exclude apertrust --exclude apertrust-ui --all-targets \
        --target "$target" -- -D warnings ||
        failed+=("$target")
      continue
    fi
    cargo clippy --workspace --all-targets --target "$target" -- -D warnings ||
      failed+=("$target")
  fi
done

if ((${#failed[@]})); then
  echo "clippy failed for: ${failed[*]}" >&2
  exit 1
fi
