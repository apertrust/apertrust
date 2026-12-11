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

# Downloads the darktable edits from Play Raw listed in tools/darktable-edits/files.txt
# (about 1 GB): each raw and the .xmp its photographer posted with it, for checking the
# import of darktable's edits. They go into DIR, by default ~/Pictures/Samples/darktable-edits,
# with tools/darktable-edits/README.md, the photographers, threads and licences, as
# REFERENCES.md. Files already present with the right checksum are skipped.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
list="$root/tools/darktable-edits/files.txt"
dest="${1:-$HOME/Pictures/Samples/darktable-edits}"

if command -v sha256sum >/dev/null; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
else
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
fi

mkdir -p "$dest"
failed=0
while read -r digest name url; do
  # A checkout with CRLF line endings (core.autocrlf on Windows) leaves a \r on each line.
  url="${url%$'\r'}"
  file="$dest/$name"
  if [[ -f "$file" && "$(sha256 "$file")" == "$digest" ]]; then
    continue
  fi
  echo "fetching $name"
  if ! curl --proto '=https' -fsSL -o "$file.part" "$url"; then
    echo "download failed: $name" >&2
    rm -f "$file.part"
    failed=1
    continue
  fi
  if [[ "$(sha256 "$file.part")" != "$digest" ]]; then
    echo "checksum mismatch: $name" >&2
    rm -f "$file.part"
    failed=1
    continue
  fi
  mv "$file.part" "$file"
done < "$list"
cp "$root/tools/darktable-edits/README.md" "$dest/REFERENCES.md"
exit "$failed"
