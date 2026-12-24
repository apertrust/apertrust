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

# The paths whose change runs a pull request's tests on a platform (decision 70):
# .github/macos-paths.txt and .github/windows-paths.txt.
#
#   tools/check-platform-paths.sh [--os OS] FILE...      fails if a file given has the
#                                                        platform's cfg and is not covered
#                                                        by its list, both lists without
#                                                        --os, or has a platform cfg
#                                                        outside the platform code's three
#                                                        places (decision 164); paths from
#                                                        the repository's root
#   tools/check-platform-paths.sh --os OS --changed REVS prints the files `git diff REVS`
#                                                        changes that OS's list covers,
#                                                        e.g. main...HEAD
# OS is macos or windows. pre-commit's `platform-paths` hook gives it the Rust sources and
# manifests; every one:
#   pre-commit run platform-paths --all-files
set -euo pipefail
# sort and comm in one order, the bytes', whatever the locale: under a UTF-8 one they
# can disagree, and comm then fails.
export LC_ALL=C

cd "$(dirname "$0")/.."

usage() {
  echo "usage: tools/check-platform-paths.sh [--os macos|windows] FILE... | --os macos|windows --changed REVS" >&2
  exit 2
}

oses=(macos windows)
if [[ "${1:-}" == --os ]]; then
  case "${2:-}" in
    macos | windows) oses=("$2") ;;
    *) usage ;;
  esac
  shift 2
fi

# A cfg attribute or macro naming the platform, inside any() or not() too, in Rust sources
# and Cargo manifests. Windows' tests fail on any platform cfg, Unix paths in Windows' code
# among them; macOS's code parts from Linux's where a cfg names macOS, Apple, Unix or Linux,
# or leaves Windows out.
pattern() {
  case "$1" in
    macos) echo 'cfg(_attr)?!?\(.*(macos|"ios"|apple|unix|"linux"|not\((target_os *= *")?windows)' ;;
    windows) echo 'cfg(_attr)?!?\(.*(target_os|target_family|target_vendor|target_env|windows|unix)' ;;
  esac
}

# The list's globs as git pathspecs in `specs`, comments and blank lines left out; a loop,
# not mapfile, for the Mac's bash 3.2.
pathspecs() {
  local glob
  specs=()
  while IFS= read -r glob; do
    specs+=(":(glob)$glob")
  done < <(sed -e 's/#.*//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e '/^$/d' ".github/$1-paths.txt")
}

case "${1:-}" in
  --changed) ;;
  -*) usage ;;
esac

if [[ "${1:-}" == --changed ]]; then
  ((${#oses[@]} == 1)) || usage
  shift
  pathspecs "${oses[0]}"
  git diff --name-only "$@" -- "${specs[@]}"
  exit 0
fi

(($#)) || usage

# Every cfg in the files given, as FILE:LINE:cfg(…), each read whole, its lines joined as
# rustfmt splits them, with a Rust source's `//` comments left out. Two cfgs are left out
# as decision 164 leaves them out of its rule: a binary's `windows_subsystem` attribute,
# its entry point's, and a `cfg_attr` whose every attribute only sets a lint (`allow` or
# `expect`), which changes no behaviour.
cfgs() {
  awk '
    # The attributes of cfg_attr(…) t, past its condition, are all lints.
    function lint_only(t,    inner, k, c, d, item, n, lints) {
      if (t !~ /^cfg_attr\(/) return 0
      inner = substr(t, 10, length(t) - 10) ","
      d = 0; item = ""; n = 0; lints = 0
      for (k = 1; k <= length(inner); k++) {
        c = substr(inner, k, 1)
        if (c == "(") d++
        else if (c == ")") d--
        if (c == "," && d == 0) {
          sub(/^[ \t]+/, "", item)
          if (n++ > 0 && item != "") {
            if (item !~ /^(allow|expect)[ \t]*\(/) return 0
            lints++
          }
          item = ""
        } else item = item c
      }
      return lints > 0
    }
    # Adds s to the cfg being read, up to the bracket that closes it; 1 when it closes,
    # the rest of the line in `rest`.
    function scan(s,    k, c, t) {
      for (k = 1; k <= length(s); k++) {
        c = substr(s, k, 1)
        if (c == "(") depth++
        else if (c == ")" && --depth == 0) {
          t = read substr(s, 1, k)
          if (t !~ /windows_subsystem/ && !lint_only(t)) print FILENAME ":" start ":" t
          read = ""
          rest = substr(s, k + 1)
          return 1
        }
      }
      read = read s " "
      return 0
    }
    FNR == 1 { depth = 0; read = "" }
    # A bracket left open twenty lines on is a string, not a cfg.
    depth > 0 && FNR - start > 20 { depth = 0; read = "" }
    {
      s = $0
      if (FILENAME ~ /\.rs$/) sub(/\/\/.*/, "", s)
      if (depth > 0) {
        if (!scan(s)) next
        s = rest
      }
      while (match(s, /cfg(_attr)?!?\(/)) {
        start = FNR
        if (!scan(substr(s, RSTART))) next
        s = rest
      }
    }' "$@"
}
found=$(cfgs "$@")

failed=0
for os in "${oses[@]}"; do
  case "$os" in macos) name=macOS ;; windows) name=Windows ;; esac
  pathspecs "$os"
  missing=$(comm -23 \
    <(printf '%s\n' "$found" | { grep -E "^[^:]*:[0-9]+:$(pattern "$os")" || true; } | cut -d: -f1 | sort -u) \
    <(git ls-files --cached --others --exclude-standard -- "${specs[@]}" | sort))
  if [[ -n "$missing" ]]; then
    echo "$missing"
    echo "These files have a cfg for $name but are not in .github/$os-paths.txt: add them, so a pull request that changes them runs the tests on $name."
    failed=1
  fi
done

# Platform code lives only in its three places (decision 164): apertrust-display,
# apertrust-gpu-memory and the base's and the app's platform modules. A platform cfg in
# another Rust source fails, but in a build script, which tools/check-build-script-cfgs.py
# checks. Manifests' target sections are allowed.
allowed='^crates/(display|gpu-memory)/|^crates/(base|app)/src/platform(\.rs:|/)|^([^:]*/)?build\.rs:'
outside=$(printf '%s\n' "$found" | { grep -E "^[^:]*\.rs:[0-9]+:$(pattern windows)" || true; } |
  { grep -v -E "$allowed" || true; })
if [[ -n "$outside" ]]; then
  echo "$outside"
  echo "Platform code belongs in apertrust-display, apertrust-gpu-memory or the base's or the app's platform module (decision 164): move it there, behind an item every platform has, or read a platform fact such as settings::Platform::THIS."
  failed=1
fi
exit "$failed"
