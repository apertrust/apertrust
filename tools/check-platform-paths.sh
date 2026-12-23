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
#                                                        by its list; both lists without
#                                                        --os; paths from the repository's
#                                                        root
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

failed=0
for os in "${oses[@]}"; do
  case "$os" in macos) name=macOS ;; windows) name=Windows ;; esac
  pathspecs "$os"
  missing=$(comm -23 \
    <(grep -l -E "$(pattern "$os")" -- "$@" | sort) \
    <(git ls-files --cached --others --exclude-standard -- "${specs[@]}" | sort))
  if [[ -n "$missing" ]]; then
    echo "$missing"
    echo "These files have a cfg for $name but are not in .github/$os-paths.txt: add them, so a pull request that changes them runs the tests on $name."
    failed=1
  fi
done
exit "$failed"
