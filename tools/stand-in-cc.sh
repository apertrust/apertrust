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

# A stand-in C compiler and archiver for tools/clippy.sh, for another platform than the
# machine's (decision 129): ring's build script compiles BoringSSL's C with the target's
# compiler and C headers, which clippy, never linking, needs nothing of. It runs nothing
# and writes each file it is asked for, empty: a compiler's object (`-o FILE`, MSVC's
# `-FoFILE`), an archiver's library (`-out:FILE`, or the first `.a` or `.lib` named, as
# `ar cq LIB OBJECTS` does), so that cc's build ends as it expects. Asked to preprocess, as
# cc does to tell a compiler's family, it prints nothing.
set -euo pipefail

archive=
written=
while (($#)); do
  case "$1" in
    -o)
      shift
      : >"$1"
      written=1
      ;;
    -Fo?*)
      : >"${1#-Fo}"
      written=1
      ;;
    -out:*)
      : >"${1#-out:}"
      written=1
      ;;
    *.a | *.lib) [[ -n $archive ]] || archive=$1 ;;
  esac
  shift
done
if [[ -z $written && -n $archive ]]; then
  : >"$archive"
fi
