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

# Fails if a file given lacks the GPLv3 licence header described in standards/licences.md,
# or, under crates/lensfun, the port of lensfun's library, LGPL-3.0's header (decision 165).
#   tools/check-license-headers.sh FILE...   paths from the repository's root
# pre-commit's `license-headers` hook gives it the sources; every one of them:
#   pre-commit run license-headers --all-files
set -euo pipefail

(($#)) || { echo "usage: tools/check-license-headers.sh FILE..." >&2; exit 2; }
cd "$(dirname "$0")/.."

# Keep the canonical text in this script's own GPL header. Extra attribution lines
# are allowed, but cannot replace the project's copyright or the licence paragraphs.
header() {
  awk '
    NR == 1 && /^#!/ { next }
    /^\/\// { sub(/^\/\/ ?/, ""); print; if ($0 ~ /www.gnu.org\/licenses/) exit; next }
    /^#/ { sub(/^# ?/, ""); print; if ($0 ~ /www.gnu.org\/licenses/) exit; next }
    { exit }
  ' "$1"
}
gpl=$(header "$0" | sed '2,/^$/ { /^$/!d; }')
# crates/lensfun's header, its copyright lines left out as above.
lgpl='apertrust-lensfun, a Rust port of the lensfun library

This library is free software: you can redistribute it and/or modify
it under the terms of the GNU Lesser General Public License as
published by the Free Software Foundation, version 3 of the License.

This library is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU Lesser General Public License for more details.

You should have received a copy of the GNU Lesser General Public License
along with this library.  If not, see <http://www.gnu.org/licenses/>.'
missing=0
for file in "$@"; do
  case "$file" in
    crates/lensfun/*) expected=$lgpl ;;
    *) expected=$gpl ;;
  esac
  actual=$(header "$file")
  body=$(printf '%s\n' "$actual" | sed '2,/^$/ { /^$/!d; }')
  if [[ "$body" != "$expected" ]] ||
    ! grep -Eq '^Copyright \(C\) .*Apertrust developers$' <<< "$actual"; then
    echo "missing or incomplete licence header: $file"
    missing=1
  fi
done
exit "$missing"
