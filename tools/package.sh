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

# Builds Apertrust's packages for this computer's platform from packaging/Packager.toml
# with cargo-packager (docs/packaging.md): on macOS the app bundle and its disk image, on
# Windows the NSIS installer and a portable zip, on Linux the AppImage, the .deb, the .rpm
# (from packaging/linux/rpm.toml with cargo-generate-rpm, as cargo-packager makes none)
# and a tarball, each with the app, the CLI, the MCP server and the licences, into
# target/package/<target>/out.
#
#   tools/package.sh [--target TRIPLE] [--finder-layout] [--nightly] [--snap]
#   tools/package.sh --snap-from TARBALL [--nightly]
#   tools/package.sh --android [--nightly]
#
# --nightly packages Apertrust Nightly, a development build that installs and keeps its
# settings beside Apertrust, as the nightly builds are (docs/packaging.md): the binaries
# are built with APERTRUST_NIGHTLY=1 and named apertrust-nightly, apertrust-nightly-cli and
# apertrust-nightly-mcp, and the packages take the name, the id and the files
# packaging/nightly-identity.txt gives.
#
# --snap (Linux) also packs the snap (decision 144; docs/packaging.md, Linux, the snap) from
# the tarball with snapcraft, which builds it in LXD, as apertrust-<version>-linux-amd64.snap
# or -linux-arm64.snap. --snap-from TARBALL packs the snap of a tarball made earlier, beside
# it, with no build: the name, the version and the architecture come from the tarball's
# name (--nightly, if given, must agree with it), as the nightly builds' snap jobs use it.
# snapcraft builds in LXD, or on this machine with SNAPCRAFT_BUILD_ENVIRONMENT=host, as CI's
# Ubuntu runners do.
#
# On macOS it packages each architecture apart, a disk image for Apple silicon and one for
# Intel, into target/package/aarch64-apple-darwin/out and x86_64-apple-darwin/out, for
# each Rust target installed (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`);
# --target packages one. The bundles and the images are signed ad hoc, not notarised.
# Each bundle is also packed as <package>-<version>-macos-<arch>.app.tar.gz, for the app's
# own updater, Update and Restart (decision 149).
# The bundle's Resources also hold Assets.car, an asset catalog that actool compiles from
# crates/app/assets/icons/png/macos/Assets.xcassets (Xcode's, which GitHub's macOS runners
# select): the badge macOS draws on the page of the edit's document icon.
# Each image's window gets its background and Finder's layout of it from packaging/macos/dmg,
# added to the image cargo-packager made with hdiutil alone, so no Finder is driven.
# --finder-layout also has create-dmg arrange the window in Finder first, which needs a
# logged-in session and may ask to control Finder; the layout added after it replaces its own.
#
# Each package is named <package>-<version>-<os>-<arch>[-<kind>].<ext>, lower case but .AppImage,
# with each platform's own words for its architecture, and on Linux each format's, Debian's
# in the .deb (docs/packaging.md): apertrust-0.2.0+615-macos-arm64.dmg,
# apertrust-nightly-0.2.0+615-windows-x64-setup.exe, apertrust-0.2.0+615-linux-amd64.deb,
# apertrust-0.2.0+615-linux-x86_64.rpm.
#
# The version is the build's, as `--version` prints it: from git, or APERTRUST_VERSION
# when a packager sets it (decision 44). On Linux an alpha's or a beta's stage is written
# ~a or ~b, apertrust-0.1.0~a+615-linux-amd64.deb, as apt and rpm sort it before the
# release; macOS's and Windows' packages take numbers only. --check-versions checks that
# mapping on its cases, as pre-commit does, and builds nothing.
#
# --android builds the experimental Android app's APK from any desktop platform
# (decision 122; docs/packaging.md, Android), outside cargo-packager, which has no Android
# target: cargo-ndk builds libapertrust.so for arm64-v8a at API level 30, and the Gradle
# project in packaging/android packages it with GameActivity and the licences, into
# target/package/aarch64-linux-android/out. With a key given, the release APK,
# apertrust-<version>-android-arm64.apk, aligned by zipalign and signed by apksigner;
# without one, the debug APK, apertrust-<version>-android-arm64-debug.apk, signed with the
# SDK's debug key. The key is in the keystore APERTRUST_ANDROID_KEYSTORE names, under the
# alias APERTRUST_ANDROID_KEY_ALIAS, its password asked for by apksigner, or read by it from
# APERTRUST_ANDROID_KEYSTORE_PASS when that is set, so that the script never holds it.
# --nightly builds Apertrust Nightly's, its own app id installing beside Apertrust's,
# signed with its own key, from the same variables with NIGHTLY after ANDROID. The
# versionCode is the count of commits in the build's history, so a shallow clone is refused,
# and every APK's library is checked for 16 KB pages. It needs cargo-ndk 4.1.2, the NDK
# (ANDROID_NDK_HOME, or CI's ANDROID_NDK_LATEST_HOME), the SDK (ANDROID_HOME) with
# build-tools 35 or later, and a JDK 17 or later (JAVA_HOME, or java on the PATH); the
# pinned Gradle is downloaded into external/, its checksum verified.
set -euo pipefail

cd "$(dirname "$0")/.."

# The cargo-packager this script and the config are written for, and on Linux the
# cargo-generate-rpm.
PACKAGER=0.11.8
GENERATE_RPM=0.21.1
# The oldest macOS the bundle runs on, as packaging/macos/Info.plist says, for both
# architectures' builds.
export MACOSX_DEPLOYMENT_TARGET=11.0

usage() {
    cat <<'EOF'
usage: tools/package.sh [--target TRIPLE] [--finder-layout] [--nightly] [--snap]
       tools/package.sh --snap-from TARBALL [--nightly]
       tools/package.sh --android [--nightly]
       tools/package.sh --check-versions

--snap (Linux) also packs the snap from the tarball with snapcraft, built in LXD,
      for this machine's architecture alone.
--snap-from TARBALL packs the snap of a Linux tarball made earlier, beside it, with no
      build; the tarball's name gives the version, the architecture and Apertrust
      Nightly's identity (SNAPCRAFT_BUILD_ENVIRONMENT=host builds on this machine, not in LXD).
--android builds the release APK, signed with the key these name:
  APERTRUST_ANDROID_KEYSTORE        the keystore
  APERTRUST_ANDROID_KEY_ALIAS       its key's alias
  APERTRUST_ANDROID_KEYSTORE_PASS   its password; unset, apksigner asks for it
--android --nightly builds Apertrust Nightly's, signed with its own key, from
APERTRUST_ANDROID_NIGHTLY_KEYSTORE, APERTRUST_ANDROID_NIGHTLY_KEY_ALIAS and
APERTRUST_ANDROID_NIGHTLY_KEYSTORE_PASS.
With no keystore given, either builds the debug APK, signed with the SDK's debug key.
EOF
}

finder_layout=false
nightly=false
snap=false
snap_from=
android=false
check_versions=false
only=
while [[ $# -gt 0 ]]; do
    case "$1" in
    --android) android=true ;;
    --check-versions) check_versions=true ;;
    --finder-layout) finder_layout=true ;;
    --nightly) nightly=true ;;
    --snap) snap=true ;;
    --snap-from)
        snap_from=${2:?--snap-from needs a tarball}
        shift
        ;;
    --target)
        only=${2:?--target needs a target triple}
        shift
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        usage >&2
        exit 2
        ;;
    esac
    shift
done

# The package's version from the build's, $1, as `--version` prints it, and the count of
# commits, $2, none for a packager's APERTRUST_VERSION: the release's three numbers, an
# alpha's or a beta's stage as ~a or ~b, which apt and rpm sort before the release it
# leads to, and +N, the count. 0.1.0a+12~gabc1234 and 615 give 0.1.0~a+615,
# 0.2.0+12~gabc1234 and 615 give 0.2.0+615.
package_version() {
    local release=${1%%[+~-]*} stage=
    case "$release" in
    *[0-9]a | *[0-9]b)
        stage="~${release: -1}"
        release=${release%?}
        ;;
    esac
    if ! grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+' <<<"$release"; then
        echo "error: the version $1 does not start with X.Y.Z, which packages need" >&2
        return 1
    fi
    echo "$release$stage${2:++$2}"
}

# package_version on its cases: the build's version, the count (- for none) and the
# package's version, or refused.
if [[ "$check_versions" = true ]]; then
    failed=0
    while read -r full count want; do
        [[ "$count" = - ]] && count=
        got=$(package_version "$full" "$count" 2>/dev/null) || got=refused
        if [[ "$got" != "$want" ]]; then
            echo "error: $full with the count ${count:-none} packages as $got, not $want" >&2
            failed=1
        fi
    done <<'CASES'
0.2.0 615 0.2.0+615
0.2.0+12~gabc1234 615 0.2.0+615
0.2.0+12~gabc1234-dirty 615 0.2.0+615
0.0.0+615~gabc1234 615 0.0.0+615
0.1.0a 615 0.1.0~a+615
0.1.0a+615 615 0.1.0~a+615
0.1.0a+12~gabc1234 615 0.1.0~a+615
0.4.0b+12~gabc1234-dirty 700 0.4.0~b+700
0.1.0a - 0.1.0~a
1.4.2-beta.1 - 1.4.2
0.1.0c 615 refused
0.1.0ab 615 refused
2026.11 615 refused
CASES
    exit "$failed"
fi

# The cargo-ndk that builds the Android app's library.
CARGO_NDK=4.1.2
# The Gradle that builds the Android package, and its distribution's SHA-256.
GRADLE=9.9.3
GRADLE_SHA=4f2135b741f272acc88c168a52202a0a63fceee0cd61ee753da79694cd2b1e4b

# The licences, laid out in the folder $1 as Packager.toml's resources are: for the
# packages this script lays out itself, and the APK's assets.
licences() {
    mkdir -p "$1/licences"
    cp LICENSE CREDITS.md "$1/"
    cp crates/ui/assets/fonts/OFL.txt crates/ui/assets/icons/LICENSE-Lucide \
        licences/LGPL-3.0.txt licences/components.md "$1/licences/"
}

# lensfun's database, data/lensfun's files and their legal code unmodified, copied as the
# folder $1, beside the package's kind (decision 165; docs/packaging.md, The packages): for
# the packages this script lays out itself, and the APK's assets.
lensfun() {
    mkdir -p "${1%/*}"
    rm -rf "$1"
    cp -R data/lensfun "$1"
}

# The package's kind, $2, written as the file $1, which the app reads to know which package
# it came in (docs/packaging.md, The package's kind; crates/app/src/package.rs). One binary
# goes into several packages, so the kind is a file each carries, never a constant built in.
write_kind() {
    mkdir -p "${1%/*}"
    echo "$2" >"$1"
}

# The Android app's APK (--android), then nothing else: the release APK signed with the
# key the variables name, or without one the debug APK.
package_android() {
    # A signing password given is not passed to the build's tools in their environment:
    # unexported before any of them runs, and exported again for apksigner alone.
    export -n APERTRUST_ANDROID_KEYSTORE_PASS APERTRUST_ANDROID_NIGHTLY_KEYSTORE_PASS
    local ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}
    if [[ -z "$ndk" ]]; then
        echo "error: the NDK is needed: set ANDROID_NDK_HOME" >&2
        exit 1
    fi
    local sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
    if [[ -z "$sdk" ]]; then
        echo "error: the Android SDK is needed: set ANDROID_HOME" >&2
        exit 1
    fi
    # The newest build-tools but previews, whose zipalign aligns and checks for 16 KB pages
    # (-P) since 35.
    local tools=
    if [[ -d "$sdk/build-tools" ]]; then
        tools=$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d ! -name '*-rc*' |
            sort -V | tail -1)
    fi
    local found=${tools##*/}
    local major=${found%%.*}
    if [[ ! "$major" =~ ^[0-9]+$ ]] || ((major < 35)); then
        echo "error: the SDK's build-tools 35 or later are needed (found: ${found:-none})" >&2
        exit 1
    fi
    # apksigner is a shell script, but in Windows' SDK apksigner.bat, which bash finds only by
    # its full name; Git Bash runs it as Windows runs a batch file, through cmd, the exported
    # variable --ks-pass names reaching it. zipalign is zipalign.exe there, which bash finds.
    local apksigner=$tools/apksigner
    [[ -f "$apksigner" ]] || apksigner=$tools/apksigner.bat
    # The versionCode, the count of commits in the build's history, which a shallow clone
    # does not have.
    if [[ "$(git rev-parse --is-shallow-repository 2>/dev/null)" != false ]]; then
        echo "error: the versionCode is the count of commits, which needs a clone with its" >&2
        echo "  history: fetch it with \`git fetch --unshallow --tags\`" >&2
        exit 1
    fi
    local code
    code=$(git rev-list --count HEAD)

    # The package's identity, and the variables that name its key: Apertrust Nightly's
    # (--nightly) are its own.
    local package=apertrust keys=APERTRUST_ANDROID
    if [[ "$nightly" = true ]]; then
        # Read by apertrust-base's build script: the app names itself Apertrust Nightly.
        export APERTRUST_NIGHTLY=1
        package=apertrust-nightly
        keys=APERTRUST_ANDROID_NIGHTLY
    fi
    local keystore_var=${keys}_KEYSTORE alias_var=${keys}_KEY_ALIAS pass_var=${keys}_KEYSTORE_PASS
    local keystore=${!keystore_var:-}
    if [[ -n "$keystore" ]] && [[ ! -f "$keystore" ]]; then
        echo "error: $keystore_var names no file: $keystore" >&2
        exit 1
    fi
    local installed
    installed=$(cargo ndk --version 2>/dev/null | awk '{ print $2 }') || true
    if [[ "$installed" != "$CARGO_NDK" ]]; then
        echo "error: cargo-ndk $CARGO_NDK is needed (found: ${installed:-none}):" >&2
        echo "  cargo install --locked cargo-ndk --version $CARGO_NDK" >&2
        exit 1
    fi
    export ANDROID_NDK_HOME=$ndk
    local root target_dir triple=aarch64-linux-android
    root=$(pwd)
    # Absolute, as Gradle reads a relative -PjniLibs from the app module's folder.
    target_dir=${CARGO_TARGET_DIR:-target}
    [[ $target_dir = /* ]] || target_dir=$root/$target_dir
    rustup target add "$triple"
    cargo ndk -t arm64-v8a --platform 30 build --release --locked -p apertrust

    # The app's binary is a shared object (crates/app/build.rs), stripped here, with the
    # NDK's tools, for the APK.
    local stage=$target_dir/package/$triple
    local libs=$stage/jniLibs assets=$stage/assets
    rm -rf "$libs" "$assets" "$stage/out"
    mkdir -p "$libs/arm64-v8a" "$stage/out"
    # The licences and lensfun's database, handed over as the APK's assets.
    licences "$assets"
    write_kind "$assets/package-kind" apk
    lensfun "$assets/lensfun"
    local strip
    strip=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin/llvm-strip)
    "$strip" --strip-unneeded -o "$libs/arm64-v8a/libapertrust.so" \
        "$target_dir/$triple/release/apertrust"

    # The pinned Gradle, downloaded once into external/.
    local gradle=$root/external/gradle-$GRADLE
    if [[ ! -x "$gradle/bin/gradle" ]]; then
        local tmp
        tmp=$(mktemp -d)
        curl --proto '=https' -fsSL -o "$tmp/gradle.zip" \
            "https://services.gradle.org/distributions/gradle-$GRADLE-bin.zip"
        local actual
        if command -v sha256sum >/dev/null; then
            actual=$(sha256sum "$tmp/gradle.zip" | cut -d' ' -f1)
        else
            actual=$(shasum -a 256 "$tmp/gradle.zip" | cut -d' ' -f1)
        fi
        if [[ "$actual" != "$GRADLE_SHA" ]]; then
            echo "error: checksum mismatch for gradle-$GRADLE-bin.zip: got $actual" >&2
            rm -rf "$tmp"
            exit 1
        fi
        # Unpacked beside the archive, then moved whole, so an unpacking cut short leaves
        # no folder the next run takes for Gradle.
        unzip -q "$tmp/gradle.zip" -d "$tmp"
        mkdir -p "$root/external"
        mv "$tmp/gradle-$GRADLE" "$gradle"
        rm -rf "$tmp"
    fi
    # The version the build stamped, from the host's CLI, as for every package: the APK's
    # versionName, and its file's name without the commit.
    cargo build --release --locked -p apertrust-cli
    local full
    full=$("$target_dir/release/apertrust-cli" --version | head -1 | awk '{ print $(NF - 3) }')

    # Written afresh: Gradle's packager otherwise updates the last APK in place, leaving the
    # room the library's old copy took. Every dependency is checked against
    # packaging/android/gradle/verification-metadata.xml. With a key, the release build,
    # which Gradle leaves unsigned, then aligned and signed here.
    local task=assembleDebug built=packaging/android/app/build/outputs/apk/debug/app-debug.apk
    if [[ -n "$keystore" ]]; then
        task=assembleRelease
        built=packaging/android/app/build/outputs/apk/release/app-release-unsigned.apk
    fi
    rm -f "$built"
    "$gradle/bin/gradle" --no-daemon -q -p packaging/android -PjniLibs="$libs" \
        -Passets="$assets" -Pnightly="$nightly" -PversionName="$full" -PversionCode="$code" \
        "$task"

    local apk=$stage/out/$package-${full%%[~-]*}-android-arm64
    if [[ -n "$keystore" ]]; then
        apk=$apk.apk
        # Aligned before it is signed, as the signature covers the alignment: the library,
        # stored uncompressed, on a 16 KB page, the rest on 4 bytes. The password is exported
        # for apksigner, given the variable's name, never its value, or else asked for.
        "$tools/zipalign" -f -P 16 4 "$built" "$stage/aligned.apk"
        local alias=${!alias_var:-} sign=(--ks "$keystore")
        [[ -n "$alias" ]] && sign+=(--ks-key-alias "$alias")
        if [[ -n "${!pass_var:-}" ]]; then
            export "${pass_var?}"
            sign+=(--ks-pass "env:$pass_var")
        fi
        "$apksigner" sign "${sign[@]}" --out "$apk" "$stage/aligned.apk"
        export -n "${pass_var?}"
        rm -f "$stage/aligned.apk"
    else
        apk=$apk-debug.apk
        cp "$built" "$apk"
    fi
    "$apksigner" verify "$apk"
    # The library on a 16 KB page, as Android 15's devices with 16 KB pages need.
    if ! "$tools/zipalign" -c -P 16 4 "$apk" >/dev/null; then
        echo "error: $apk is not aligned for 16 KB pages: zipalign -c -v -P 16 4 says why" >&2
        exit 1
    fi
    echo "$apk"
}

if [[ "$android" = true ]]; then
    package_android
    exit 0
fi

# --snap-from packs the snap of a tarball made earlier, whose name gives the identity, the
# version and the architecture the build would have: Apertrust Nightly's tarball is named
# apertrust-nightly-..., and --nightly, where given, must agree with it.
if [[ -n "$snap_from" ]]; then
    snap_file=${snap_from##*/}
    case "$snap_file" in
    apertrust-nightly-*-linux-*.tar.gz) from_nightly=true ;;
    apertrust-[0-9]*-linux-*.tar.gz) from_nightly=false ;;
    *)
        echo "error: $snap_file is not a Linux tarball of this script's: apertrust[-nightly]-<version>-linux-<arch>.tar.gz" >&2
        exit 1
        ;;
    esac
    if [[ "$nightly" = true ]] && [[ "$from_nightly" = false ]]; then
        echo "error: --nightly packs Apertrust Nightly's, but $snap_file is Apertrust's tarball" >&2
        exit 1
    fi
    nightly=$from_nightly
fi

# The package's identity: its files' and binaries' name, the name it shows, its id.
if [[ "$nightly" = true ]]; then
    # Read by apertrust-base's build script: the binaries name themselves Apertrust Nightly
    # and keep their settings in its folder.
    export APERTRUST_NIGHTLY=1
    package=apertrust-nightly
    product="Apertrust Nightly"
    id=org.apertrust.Apertrust.Nightly
else
    package=apertrust
    product=Apertrust
    id=org.apertrust.Apertrust
fi

# The file $1 with the package's identity: as it is, or for --nightly with each
# `FROM => TO` of packaging/nightly-identity.txt replaced wherever it occurs.
with_identity() {
    if [[ "$nightly" = false ]]; then
        cat "$1"
        return
    fi
    local text line from to
    text=$(cat "$1")
    while IFS= read -r line; do
        case "$line" in
        "" | "#"*) continue ;;
        esac
        from=${line%% => *}
        to=${line#* => }
        text=${text//"$from"/"$to"}
    done <packaging/nightly-identity.txt
    printf '%s\n' "$text"
}

# The top folder as the platform's programs read it: C:/... on Windows, not /c/...
root=$(pwd -W 2>/dev/null || pwd)
target_dir=${CARGO_TARGET_DIR:-$root/target}

# snapcraft, with LXD to build in unless SNAPCRAFT_BUILD_ENVIRONMENT=host (CI's Ubuntu).
check_snapcraft() {
    if [[ "$(uname -s)" != Linux ]]; then
        echo "error: the snap is Linux's, which needs a Linux computer" >&2
        exit 1
    fi
    if ! command -v snapcraft >/dev/null; then
        echo "error: snapcraft is needed for the snap, with LXD to build in:" >&2
        echo "  sudo snap install snapcraft --classic; sudo snap install lxd; sudo lxd init --auto" >&2
        exit 1
    fi
}

# The snap, packed beside the tarball $1 (Linux, --snap and --snap-from): packaging/linux/
# snap/snapcraft.yaml filled in with the package's binaries, desktop id and grade and the
# tarball it unpacks with its SHA-256, in a folder of its own that snapcraft builds, in LXD or, where
# SNAPCRAFT_BUILD_ENVIRONMENT=host says so, on this machine, then named as the other
# packages are, its version the .deb's and its architecture $2, Debian's. The snap is
# always `apertrust`: Apertrust Nightly's is its grade devel build, for the store's edge
# channel.
pack_snap() {
    local tarball=$1 arch=${2#linux-} dir=$stage/snap grade=stable
    if [[ "$nightly" = true ]]; then
        grade=devel
    fi
    rm -rf "$dir"
    mkdir -p "$dir/snap/local" "$dir/snap/gui"
    cp "$tarball" "$dir/"
    # The snap's icon, which its desktop file's Icon names: the package's own, Apertrust
    # Nightly's for --nightly.
    cp "crates/app/assets/icons/png/linux/hicolor/256x256/apps/$id.png" "$dir/snap/gui/icon.png"
    cp packaging/linux/snap/xdg-env.sh "$dir/snap/local/"
    # The snap's own kind, which the tarball's, in the part that unpacks it, never gives,
    # with lensfun's database beside it, as the snap's share/<name> holds the kind (the
    # tarball's goes to its usr/share). The database is the tarball's own, so a snap packed
    # from an older tarball holds the files its binary's hashes name.
    rm -rf "$dir/kind"
    write_kind "$dir/kind/share/$package/package-kind" snap
    local base=${tarball##*/}
    base=${base%.tar.gz}
    tar -xzf "$tarball" -C "$dir/kind/share/$package" --strip-components=3 \
        "$base/share/$package/lensfun"
    sed -e "s|@BINARY@|$package|g" -e "s|@ID@|$id|g" \
        -e "s|@GRADE@|$grade|g" -e "s|@VERSION@|$version|g" -e "s|@ARCH@|$arch|g" \
        -e "s|@TARBALL@|${tarball##*/}|g" -e "s|@SHA256@|$(sha256sum "$tarball" | cut -d' ' -f1)|g" \
        packaging/linux/snap/snapcraft.yaml \
        >"$dir/snap/snapcraft.yaml"
    # snapcraft packs in LXD, which sees only the project folder, so the snap is packed
    # there under snapcraft's own name and moved beside the tarball.
    (cd "$dir" && snapcraft pack)
    mv "$dir/apertrust_${version}_$arch.snap" "${tarball%/*}/$package-$version-linux-$arch.snap"
}

# --snap-from: the snap of the tarball, then nothing else, with no build and no cargo-packager.
if [[ -n "$snap_from" ]]; then
    if [[ ! -f "$snap_from" ]]; then
        echo "error: --snap-from names no file: $snap_from" >&2
        exit 1
    fi
    check_snapcraft
    snap_from=$(realpath "$snap_from")
    # <package>-<version>-linux-<arch>.tar.gz, the arch the tarball's, as Debian writes it.
    rest=${snap_file#"$package"-}
    rest=${rest%.tar.gz}
    version=${rest%%-linux-*}
    if ! grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+(~[ab])?(\+[0-9]+)?' <<<"$version"; then
        echo "error: $snap_file has no version of this script's: $version" >&2
        exit 1
    fi
    case "${rest#*-linux-}" in
    x86_64) deb_arch=linux-amd64 ;;
    aarch64) deb_arch=linux-arm64 ;;
    *)
        echo "error: $snap_file is for no architecture the snap has: ${rest#*-linux-}" >&2
        exit 1
        ;;
    esac
    stage=$target_dir/package/snap-from
    pack_snap "$snap_from" "$deb_arch"
    exit 0
fi

installed=$(cargo packager --version 2>/dev/null | awk '{ print $2 }') || true
if [[ "$installed" != "$PACKAGER" ]]; then
    echo "error: cargo-packager $PACKAGER is needed (found: ${installed:-none}):" >&2
    echo "  cargo install --locked cargo-packager --version $PACKAGER" >&2
    exit 1
fi

host=$(rustc -vV | sed -n 's/^host: //p')

case "$(uname -s)" in
Darwin) platform=macos ;;
Linux) platform=linux ;;
MINGW* | MSYS* | CYGWIN*) platform=windows ;;
*)
    echo "error: no package for $(uname -s)" >&2
    exit 1
    ;;
esac

if [[ "$platform" = linux ]]; then
    installed=$(cargo generate-rpm --version 2>/dev/null | awk '{ print $2 }') || true
    if [[ "$installed" != "$GENERATE_RPM" ]]; then
        echo "error: cargo-generate-rpm $GENERATE_RPM is needed (found: ${installed:-none}):" >&2
        echo "  cargo install --locked cargo-generate-rpm --version $GENERATE_RPM" >&2
        exit 1
    fi
fi

if [[ "$snap" = true ]]; then
    check_snapcraft
fi

build() {
    cargo build --release --locked -p apertrust -p apertrust-cli -p apertrust-mcp "$@"
}

# The asset catalog's compiled form, Assets.car, in the folder $1 (macOS only): the edit's
# badge, the icon set macos/Info.plist names in UTTypeIconBadgeName, which macOS draws on
# its document icon's page. It is checked to hold the badge, as a catalog that compiles
# with a warning may hold none.
compile_assets() {
    local badge=EditBadge
    rm -rf "$1"
    mkdir -p "$1"
    xcrun actool --output-format human-readable-text --notices --warnings --errors \
        --platform macosx --target-device mac \
        --minimum-deployment-target "$MACOSX_DEPLOYMENT_TARGET" \
        --compile "$1" crates/app/assets/icons/png/macos/Assets.xcassets
    if ! assetutil --info "$1/Assets.car" | grep -q "\"Name\" : \"$badge\""; then
        echo "error: $1/Assets.car holds no $badge, the edit's badge" >&2
        exit 1
    fi
    if ! grep -q "<string>$badge</string>" packaging/macos/Info.plist; then
        echo "error: packaging/macos/Info.plist does not name the badge $badge" >&2
        exit 1
    fi
}

# The target $1's platform and architecture as its packages name them, in the platform's
# own words: macos-arm64 or macos-x86_64, windows-x64 or windows-arm64, linux-x86_64 or
# linux-aarch64 (the AppImage's, the tarball's and RPM's words); with deb as $2, Debian's,
# linux-amd64 or linux-arm64, which the .deb's control file names too.
os_arch() {
    case "$1:${2:-}" in
    aarch64-apple-darwin:) echo macos-arm64 ;;
    x86_64-apple-darwin:) echo macos-x86_64 ;;
    x86_64-pc-windows-*:) echo windows-x64 ;;
    aarch64-pc-windows-*:) echo windows-arm64 ;;
    x86_64-*-linux-*:) echo linux-x86_64 ;;
    aarch64-*-linux-*:) echo linux-aarch64 ;;
    x86_64-*-linux-*:deb) echo linux-amd64 ;;
    aarch64-*-linux-*:deb) echo linux-arm64 ;;
    *)
        echo "error: no package name for the target $1${2:+ in a .$2}" >&2
        return 1
        ;;
    esac
}

# Gives the one package cargo-packager wrote into $out ending in $1 the name $2:
# cargo-packager names its packages its own way, with no template to change it.
rename_package() {
    local found=("$out"/*"$1")
    if [[ ${#found[@]} -ne 1 ]] || [[ ! -f "${found[0]}" ]]; then
        echo "error: one *$1 expected in $out, found: ${found[*]##*/}" >&2
        exit 1
    fi
    mv "${found[0]}" "$out/$2"
}

exe=
if [[ "$platform" = windows ]]; then
    exe=.exe
fi
# The targets to package: on macOS each Apple target installed, one image each; elsewhere
# the host's.
if [[ -n "$only" ]]; then
    triples=$only
elif [[ "$platform" = macos ]]; then
    installed_targets=$(rustup target list --installed 2>/dev/null || true)
    triples=
    for arch in aarch64 x86_64; do
        if grep -qx "$arch-apple-darwin" <<<"$installed_targets"; then
            triples="$triples $arch-apple-darwin"
        fi
    done
    triples=${triples:-$host}
else
    triples=$host
fi

# The disk image's window (docs/packaging.md): its background, .background/background.tiff,
# and Finder's view of it, .DS_Store, from packaging/macos/dmg, added to the image that
# cargo-packager made. The image is made writable, attached where no Finder window opens,
# given both files, compressed again as cargo-packager compresses it, and signed again as
# packaging/Packager.toml signs it. The layout finds its background by the volume's name,
# so the volume must be the product's, Apertrust or Apertrust Nightly, with no version,
# each with its own layout, which also places the app by its bundle's name.
dress_dmg() {
    dmg=$1
    work=$2
    rw=$work/dmg-rw.dmg
    mount=$work/dmg-mount
    rm -rf "$rw" "$mount"
    mkdir -p "$mount"
    hdiutil convert -quiet "$dmg" -format UDRW -o "$rw"
    hdiutil attach -quiet -nobrowse -noverify -noautoopen -mountpoint "$mount" "$rw"
    volume=$(diskutil info "$mount" | sed -n 's/^ *Volume Name: *//p')
    if [[ "$volume" != "$product" ]]; then
        hdiutil detach -quiet "$mount"
        echo "error: $dmg's volume is \"$volume\", not $product, which its layout needs" >&2
        exit 1
    fi
    layout=layout.DS_Store
    [[ "$nightly" = true ]] && layout="layout-nightly.DS_Store"
    mkdir -p "$mount/.background"
    cp packaging/macos/dmg/background.tiff "$mount/.background/background.tiff"
    cp "packaging/macos/dmg/$layout" "$mount/.DS_Store"
    rm -rf "$mount/.fseventsd"
    hdiutil detach -quiet "$mount"
    rm -f "$dmg"
    hdiutil convert -quiet "$rw" -format UDZO -imagekey zlib-level=9 -o "$dmg"
    rm -rf "$rw" "$mount"
    identity=$(sed -n 's/^signingIdentity = "\(.*\)"$/\1/p' packaging/Packager.toml)
    codesign --force --sign "${identity:?packaging/Packager.toml names no signingIdentity}" "$dmg"
}

# The AppRun cargo-packager puts in the AppImage, for the target $1, in its tools folder
# with mode 0755. cargo-packager 0.11.8 writes the AppRun it downloads with mode 0764
# and copies it into the AppDir, where it is 0744 under a umask of 022 and never more
# than 0764, which appimagetool refuses: others could not run the AppImage. It downloads
# only what its folder lacks, so the same file is fetched here first, from the same URL,
# and checked by its SHA-256. It is downloaded beside its place and moved there only once
# checked, so an interrupted download leaves nothing the next run takes for it.
apprun() {
    local arch=${1%%-*} sum
    case "$arch" in
    x86_64) sum=f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f ;;
    aarch64) sum=072f17c0895a85c490282fe5395c5007e5fc75da727e553b3b8fb680feb11578 ;;
    *)
        echo "error: no AppRun for the target $1" >&2
        exit 1
        ;;
    esac
    local file=${XDG_CACHE_HOME:-$HOME/.cache}/.cargo-packager/AppImage/AppRun-$arch
    if [[ ! -f "$file" ]]; then
        mkdir -p "${file%/*}"
        local part
        part=$(mktemp "$file.XXXXXX")
        if ! curl -fsSL -o "$part" \
            "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-$arch" ||
            ! sha256sum -c --quiet - <<<"$sum  $part"; then
            rm -f "$part"
            echo "error: the AppRun for $arch could not be downloaded as expected" >&2
            exit 1
        fi
        chmod 755 "$part"
        mv "$part" "$file"
    fi
    if ! sha256sum -c --quiet - <<<"$sum  $file"; then
        echo "error: $file is not the AppRun expected; delete it and package again" >&2
        exit 1
    fi
    chmod 755 "$file"
}

package() {
    triple=$1
    target_name=$(os_arch "$triple")
    if [[ "$platform" = macos ]] || [[ -n "$only" ]]; then
        build --target "$triple"
        bin_dir=$target_dir/$triple/release
    else
        build
        bin_dir=$target_dir/release
    fi

    # The version the build stamped, from the CLI, which every platform runs in a console:
    # "Apertrust CLI 0.0.0+615~ge26ca33 [macos arm64 release]". It is read from the host's
    # own build, since another architecture's binary may not run here (Intel's on Apple
    # silicon without Rosetta), and it is the same for every target.
    cli=$bin_dir/apertrust-cli$exe
    if [[ "$triple" != "$host" ]]; then
        cargo build --release --locked -p apertrust-cli --target "$host"
        cli=$target_dir/$host/release/apertrust-cli$exe
    fi
    # The version is the word before the three of "[macos arm64 release]", as the name may
    # be "Apertrust Nightly CLI".
    full=$("$cli" --version | head -1 | awk '{ print $(NF - 3) }')
    if [[ -n "${APERTRUST_VERSION:-}" ]]; then
        version=$(package_version "$full")
        short=${version%%[~+]*}
        build_number=$short
    else
        build_number=$(git rev-list --count HEAD)
        version=$(package_version "$full" "$build_number")
        short=${version%%[~+]*}
    fi
    # macOS's and Windows' packages, their files' names too, take numbers only: the
    # bundle's and the installer's version, which NSIS reads as X.Y.Z+N alone.
    if [[ "$platform" != linux ]]; then
        version=${version/\~[ab]/}
    fi
    echo "version $full, packaged as $version"
    # Every package's name but its kind and extension.
    base=$package-$version-$target_name

    stage=$target_dir/package/$triple
    out=$stage/out
    rm -rf "$out"
    mkdir -p "$out"
    # The package's kind (docs/packaging.md, The package's kind), a file each package carries,
    # which Packager.toml and rpm.toml put in place: the bundle's and the installer's as a
    # resource, the AppImage's and the .deb's as files of their own, the .rpm's as an asset.
    # The tarball's and the zip's are written into their trees below, the snap's by pack_snap.
    rm -rf "$stage/kind"
    case "$platform" in
    macos) write_kind "$stage/kind/resource" app ;;
    windows) write_kind "$stage/kind/resource" nsis ;;
    linux)
        for kind in appimage deb rpm; do
            write_kind "$stage/kind/$kind" "$kind"
        done
        ;;
    esac
    # Apertrust Nightly's binaries under their own names, so that its installer and
    # tarball never take Apertrust's place (Windows registers Open With by the
    # executable's name).
    if [[ "$nightly" = true ]]; then
        mkdir -p "$stage/bin"
        cp "$bin_dir/apertrust$exe" "$stage/bin/$package$exe"
        cp "$bin_dir/apertrust-cli$exe" "$stage/bin/$package-cli$exe"
        cp "$bin_dir/apertrust-mcp$exe" "$stage/bin/$package-mcp$exe"
        bin_dir=$stage/bin
    fi
    # The Linux desktop entry and metadata, named after the id, which the AppImage of
    # Apertrust Nightly takes from here.
    with_identity packaging/linux/org.apertrust.Apertrust.desktop >"$stage/$id.desktop"
    with_identity packaging/linux/org.apertrust.Apertrust.metainfo.xml \
        >"$stage/$id.metainfo.xml"

    # On Linux, the tarball's tree, laid out as a prefix before cargo-packager runs, since
    # the .deb's and the .rpm's /usr are its bin and share: the desktop file, the metadata,
    # the MIME types, the icons and the licences, each named after the package's id or
    # name, so that Apertrust Nightly's packages have no file in common with Apertrust's.
    prefix=
    glibc=
    if [[ "$platform" = linux ]]; then
        prefix=$stage/tarball/$base
        rm -rf "$stage/tarball"
        mkdir -p "$prefix/bin" "$prefix/share/applications" "$prefix/share/metainfo" \
            "$prefix/share/mime/packages" "$prefix/share/icons"
        cp "$bin_dir/$package" "$bin_dir/$package-cli" "$bin_dir/$package-mcp" "$prefix/bin/"
        cp "$stage/$id.desktop" "$prefix/share/applications/"
        cp "$stage/$id.metainfo.xml" "$prefix/share/metainfo/"
        cp packaging/linux/org.apertrust.Apertrust.mime.xml "$prefix/share/mime/packages/$id.xml"
        # The package's own icons, Apertrust's or Apertrust Nightly's, which the tree holds
        # side by side under their ids (`$id.png`, never a glob: Apertrust's id begins
        # Nightly's).
        for icon in crates/app/assets/icons/png/linux/hicolor/*/apps/"$id".png \
            crates/app/assets/icons/png/linux/hicolor/*/apps/"$id".svg; do
            if [[ ! -f "$icon" ]]; then
                echo "error: no icon $icon: run tools/build-icons.sh" >&2
                exit 1
            fi
            folder=$prefix/share/icons/${icon#crates/app/assets/icons/png/linux/}
            mkdir -p "${folder%/*}"
            cp "$icon" "$folder"
        done
        licences "$prefix/share/doc/$package"
        lensfun "$prefix/share/$package/lensfun"
        # The newest glibc the binaries need, which the .deb depends on; the .rpm's
        # requirements cargo-generate-rpm reads from the binaries itself.
        glibc=$(objdump -T "$bin_dir/$package" "$bin_dir/$package-cli" \
            "$bin_dir/$package-mcp" |
            grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1) || true
        glibc=${glibc#GLIBC_}
        if [[ -z "$glibc" ]]; then
            echo "error: no glibc version in the binaries' symbols" >&2
            exit 1
        fi
    fi

    # The asset catalog is macOS's alone: its line of Packager.toml is left out elsewhere.
    drop=()
    if [[ "$platform" = macos ]]; then
        compile_assets "$stage/assets"
        # The CLI and the MCP server signed ad hoc first: cargo-packager signs the bundle's
        # binaries in no fixed order, and signing the app's own refuses an unsigned one
        # beside it, as an Intel binary is until signed (an Arm one the linker signs). It
        # signs each again with Packager.toml's identity.
        codesign --force --sign - "$bin_dir/$package-cli" "$bin_dir/$package-mcp"
    else
        drop=(-e '/# macOS only$/d')
    fi
    # Linux's packages each carry their kind as a file of their own, set below.
    if [[ "$platform" = linux ]]; then
        drop+=(-e '/# macOS and Windows only$/d')
    fi
    fill() {
        with_identity "$1" | sed ${drop[@]+"${drop[@]}"} -e "s|@ASSETS@|$stage/assets|g" \
            -e "s|@ROOT@|$root|g" -e "s|@VERSION@|$version|g" \
            -e "s|@SHORT_VERSION@|$short|g" -e "s|@BUILD@|$build_number|g" \
            -e "s|@BINARIES@|$bin_dir|g" -e "s|@INFO_PLIST@|$stage/Info.plist|g" \
            -e "s|@STAGE@|$stage|g" -e "s|@PACKAGE@|$package|g" -e "s|@PREFIX@|$prefix|g" -e "s|@GLIBC@|$glibc|g" >"$2"
    }
    fill packaging/Packager.toml "$stage/Packager.toml"
    fill packaging/macos/Info.plist "$stage/Info.plist"

    case "$platform" in
    macos) formats=app,dmg ;;
    windows) formats=nsis ;;
    linux) formats=appimage,deb ;;
    esac
    # create-dmg drives Finder to lay out the image's window unless CI is set.
    if [[ "$platform" = macos ]] && [[ "$finder_layout" = false ]]; then
        export CI=true
    fi
    if [[ "$platform" = linux ]]; then
        apprun "$triple"
    fi
    cargo packager --config "$stage/Packager.toml" --formats "$formats" --target "$triple" \
        --out-dir "$out"

    case "$platform" in
    macos)
        codesign --verify --deep --strict "$out/$product.app"
        for dmg in "$out"/*.dmg; do
            dress_dmg "$dmg" "$stage"
            codesign --verify --strict "$dmg"
        done
        rename_package .dmg "$base.dmg"
        # The bundle the image holds, as a tarball for the app's updater (decision 149),
        # named as the image with .app.tar.gz for .dmg and holding the bundle alone, as
        # <product>.app. The system's tar keeps the links and modes; COPYFILE_DISABLE=1
        # leaves out the ._ files it would write for extended attributes.
        COPYFILE_DISABLE=1 /usr/bin/tar -C "$out" -czf "$out/$base.app.tar.gz" "$product.app"
        ;;
    linux)
        rename_package .AppImage "$base.AppImage"
        deb_name=$(os_arch "$triple" deb)
        rename_package .deb "$package-$version-$deb_name.deb"
        # The .rpm, from packaging/linux/rpm.toml filled in as the Cargo.toml of a folder of
        # its own, as cargo-generate-rpm reads a Cargo manifest, named here directly. It
        # finds the libraries the binaries link and their glibc itself (builtin: with ldd,
        # whether or not rpm is installed), the config naming those loaded at run time.
        rm -rf "$stage/rpm"
        mkdir -p "$stage/rpm"
        fill packaging/linux/rpm.toml "$stage/rpm/Cargo.toml"
        cargo generate-rpm -p "$stage/rpm" --target "$triple" --auto-req builtin \
            -o "$out/$base.rpm"
        # The tarball, for ~/.local or /usr/local, with its kind where the other Linux
        # packages have theirs, share/<name>/package-kind.
        write_kind "$prefix/share/$package/package-kind" tarball
        tar -C "$stage/tarball" -czf "$out/$base.tar.gz" "$base"
        if [[ "$snap" = true ]]; then
            pack_snap "$out/$base.tar.gz" "$deb_name"
        fi
        ;;
    windows)
        rename_package -setup.exe "$base-setup.exe"
        # A portable zip: the three executables, the licences and lensfun's database in one
        # folder.
        name=$base-portable
        tree=$stage/zip/$product
        rm -rf "$stage/zip"
        mkdir -p "$tree"
        cp "$bin_dir/$package.exe" "$bin_dir/$package-cli.exe" "$bin_dir/$package-mcp.exe" \
            "$tree/"
        licences "$tree"
        write_kind "$tree/package-kind" zip
        lensfun "$tree/lensfun"
        powershell -NoProfile -Command \
            "Compress-Archive -Path '$(cygpath -w "$tree")' -DestinationPath '$(cygpath -w "$out/$name.zip")' -Force"
        ;;
    esac

    echo "packages in $out:"
    ls -1 "$out"
}

for triple in $triples; do
    package "$triple"
done
