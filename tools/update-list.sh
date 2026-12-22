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

# Writes a channel's version list, update.toml, beside the files of a build
# (decision 149; docs/packaging.md, Nightly builds), in the format apertrust-base's
# `update` module reads, for the workflow to sign and publish:
#
#   tools/update-list.sh [--notes URL] DIR VERSION BASE_URL
#
# DIR holds the build's packages under the names they are published with, and gets
# update.toml. BASE_URL is the folder they are downloaded from, DIR's file names after it.
# VERSION is the build's, as its binaries' `--version` print it and `update::Version::parse`
# reads it (decision 44), which a list is only ever compared by: 0.0.0+615~gabc1234. The
# caller takes it from a binary of the build, never computing it again (the nightly workflow
# runs the Linux tarball's CLI); the package files' names must carry its X.Y.Z.
#
# Only the packages whose install is to update itself are listed, by the kind its
# package-kind file holds (docs/packaging.md, The package's kind) and the architecture as Rust
# names it (`std::env::consts::ARCH`): `app`, the macOS app packed as
# <name>-macos-arm64.app.tar.gz and -macos-x86_64.app.tar.gz, which tools/package.sh makes
# beside each disk image and the app installs itself; and `nsis`, the Windows installer,
# <name>-windows-x64-setup.exe and -windows-arm64-setup.exe, which the app does not install
# yet, sending it to the download page.
# A list with none of them still names the version and the download page.
#
# --notes is the release page the list links to, Apertrust Nightly's by default.
set -euo pipefail

notes=https://github.com/apertrust/apertrust/releases/tag/nightly
download_page=https://apertrust.org/download/

usage() {
    cat >&2 <<'EOF'
usage: tools/update-list.sh [--notes URL] DIR VERSION BASE_URL
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
    --notes)
        notes=${2:?--notes needs a URL}
        shift
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    -*)
        usage
        exit 2
        ;;
    *) break ;;
    esac
    shift
done
if [[ $# -ne 3 ]]; then
    usage
    exit 2
fi
dir=$1
version=$2
base=${3%/}

if [[ ! -d "$dir" ]]; then
    echo "error: $dir is not a folder" >&2
    exit 1
fi
# What the list is compared by, decision 44's: the release's three numbers, an alpha's or a
# beta's stage, then the commits after its tag and a hash; the app refuses any other.
if ! grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+[ab]?(\+[0-9]+~g[0-9a-f]+)?' <<<"$version"; then
    echo "error: $version is not a build's version, X.Y.Z[a|b][+N~gHASH]" >&2
    exit 2
fi
if [[ "$base" != https://* ]]; then
    echo "error: $base is not an https:// folder" >&2
    exit 2
fi
# These go into TOML strings as they are.
for text in "$notes" "$download_page" "$base"; do
    if [[ "$text" = *[\"\\]* || "$text" = *[[:space:]]* ]]; then
        echo "error: no quote, backslash or space may be in $text" >&2
        exit 2
    fi
done

# The SHA-256 of the file $1.
sha256() {
    if command -v sha256sum >/dev/null; then
        sha256sum -- "$1" | cut -d' ' -f1
    else
        shasum -a 256 -- "$1" | cut -d' ' -f1
    fi
}

# The numbers of the build's package version, the file name's: Windows' and macOS's take
# the release's three, a dot and the count, never the stage or the hash, 0.2.0.615
# (docs/packaging.md, The version).
release=${version%%[ab+]*}

# Written whole into a file of its own and moved into place, so that a refused package
# leaves no half a list, nor a list of another build's.
list=$dir/update.toml
building=$(mktemp "$dir/.update.toml.XXXXXX")
trap 'rm -f "$building"' EXIT
listed=0
{
    echo "# $version's packages, written by tools/update-list.sh and signed by the workflow."
    printf 'version = "%s"\n' "$version"
    printf 'notes = "%s"\n' "$notes"
    printf 'download_page = "%s"\n' "$download_page"
} >"$building"

# The package of kind $1 for the architecture $2, as Rust names it, found as the one file
# of the pattern $3 in the folder, listed when there is one.
add() {
    local kind=$1 arch=$2 pattern=$3 found=() file
    shopt -s nullglob
    # shellcheck disable=SC2206 # the pattern is the glob
    found=("$dir"/$pattern)
    shopt -u nullglob
    if [[ ${#found[@]} -eq 0 ]]; then
        return
    fi
    if [[ ${#found[@]} -ne 1 ]]; then
        echo "error: one $pattern expected, found: ${found[*]##*/}" >&2
        exit 1
    fi
    file=${found[0]##*/}
    # The package must be this build's: its name carries the release's three numbers, as
    # its version after the product's name and before the platform's.
    local named=${file#apertrust-nightly-}
    named=${named#apertrust-}
    if [[ "$named" != "$release".* && "$named" != "$release"-* ]]; then
        echo "error: $file is not a package of $version, whose files are named $release.<count>" >&2
        exit 1
    fi
    {
        echo
        printf '[packages.%s.%s]\n' "$kind" "$arch"
        printf 'url = "%s/%s"\n' "$base" "$file"
        printf 'size = %s\n' "$(wc -c <"$dir/$file" | tr -d '[:space:]')"
        printf 'sha256 = "%s"\n' "$(sha256 "$dir/$file")"
    } >>"$building"
    listed=$((listed + 1))
    echo "$kind $arch: $file"
}

add app aarch64 '*-macos-arm64.app.tar.gz'
add app x86_64 '*-macos-x86_64.app.tar.gz'
add nsis x86_64 '*-windows-x64-setup.exe'
add nsis aarch64 '*-windows-arm64-setup.exe'

chmod 644 "$building"
mv -f "$building" "$list"
echo "wrote $list: $version, $listed packages"
