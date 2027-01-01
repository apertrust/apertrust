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
# fails if any of them has a warning. Android's check allows one lint, which clippy gets
# wrong when it checks Android from macOS: missing_const_for_thread_local.
# A build script is compiled for this machine, whatever --target says, so its code for
# another platform is checked only where cfg!() chooses it at run time, not #[cfg]:
# crates/app/build.rs's Windows resources (winresource) are, and run on Windows alone.
# Android, where the CLI and the experimental app build (docs/crates.md, Android; decision
# 122), needs the NDK: android-activity's build script compiles GameActivity's C and C++
# glue for the app, the design system's gallery and apertrust-display, under clippy too.
# The NDK is ANDROID_NDK_HOME, or ANDROID_NDK_LATEST_HOME, which CI's Ubuntu runner sets;
# its clang is handed to the build scripts for that target alone.
# Every other platform than the machine's gets tools/stand-in-cc.sh as its C compiler and
# archiver: ring, the downloader's TLS (decision 129), compiles C with the target's C
# headers, which only that platform's own tools have; clippy never links, so empty objects
# do.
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

stand_in="$PWD/tools/stand-in-cc.sh"
# Windows runs no shell script as a program: cc takes bash as the compiler, the script its
# first argument.
if [[ "$host" == *-windows-* ]]; then
  stand_in="bash $stand_in"
fi

failed=()
for target in "${targets[@]}"; do
  echo "clippy: $target"
  lints=(-D warnings)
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
      export CC_aarch64_linux_android="$bin/aarch64-linux-android30-clang" \
        CXX_aarch64_linux_android="$bin/aarch64-linux-android30-clang++" \
        AR_aarch64_linux_android="$bin/llvm-ar"
      # Checked from macOS, clippy 1.99.1 takes every thread local's const initializer
      # for one that could be const; from Linux, as CI checks it, it does not. The other
      # three platforms still check the lint. Remove this once clippy stops flagging it.
      lints+=(-A clippy::missing_const_for_thread_local)
    else
      export "CC_${target//-/_}=$stand_in" "AR_${target//-/_}=$stand_in"
    fi
    cargo clippy --workspace --all-targets --target "$target" -- "${lints[@]}" ||
      failed+=("$target")
  fi
done

if ((${#failed[@]})); then
  echo "clippy failed for: ${failed[*]}" >&2
  exit 1
fi
