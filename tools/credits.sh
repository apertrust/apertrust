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

# Writes CREDITS.md's list of components: every library the programs Apertrust ships, the
# app and the command line, are built from, on every platform, with its licence, as
# Cargo.lock has them. The rest of the file is written by hand. Writes, too, the full
# texts of their licences with each component's own notice, licences/components.md, with
# cargo-about (about.toml and the template tools/licences.hbs). With --check, changes
# nothing and fails if either is out of date.
set -euo pipefail

cd "$(dirname "$0")/.."

# The cargo-about the configuration and the template are written for, which CI installs.
ABOUT=0.9.3

file=CREDITS.md
texts_file=licences/components.md
begin='<!-- components: written by tools/credits.sh, not by hand -->'
end='<!-- end of components -->'

installed=$(cargo about --version 2>/dev/null | awk '{ print $2 }') || true
if [[ "$installed" != "$ABOUT" ]]; then
    echo "error: cargo-about $ABOUT is needed (found: ${installed:-none}):" >&2
    echo "  cargo install --locked cargo-about --version $ABOUT --features cli" >&2
    exit 1
fi

# One line a library of the app, the CLI and the MCP server: `- name version: licence`.
# Not the workspace's own crates, which cargo shows with their path, nor jiff-static,
# which jiff names only under cfg(any()), a target no build has, to pin its version, so
# it is never compiled, though `--target all` lists it.
list=$(
    cargo tree --locked --edges normal --target all -p apertrust -p apertrust-cli \
        -p apertrust-mcp --no-dedupe --prefix none --format '{p}|{l}' |
        sed -e 's/ (proc-macro)//' |
        grep -v -e ' (/' -e '^jiff-static v' |
        LC_ALL=C sort -u |
        awk -F'|' '$1 != "" { split($1, p, " v"); printf "- %s %s: %s\n", p[1], p[2], $2 }'
)

new=$(LIST="$list" awk -v begin="$begin" -v end="$end" '
    $0 == begin { print; print ""; print ENVIRON["LIST"]; print ""; skip = 1; next }
    $0 == end { skip = 0 }
    !skip { print }
' "$file")

# The licences' texts, from every workspace crate's normal dependencies on every
# platform: the app's, the CLI's and the MCP server's, and a few crates the tests alone use, which
# cargo-about cannot tell apart since cargo resolves the features of the tests'
# dependencies with the rest. Offline, after fetching every crate, so a text is the
# crate's own file as Cargo.lock pins it, or else the licence's standard one, the same on
# every machine; with the notices licences/notices.toml supplies for the crates whose
# package has none, in place of the standard text's placeholder (tools/credits-notices.py);
# with no carriage return or space at a line's end, as git and pre-commit would leave them.
cargo fetch --locked --quiet
about_log=$(mktemp)
trap 'rm -f "$about_log"' EXIT
texts=$(
    cargo about generate --workspace --frozen --fail tools/licences.hbs 2>"$about_log" |
        tr -d '\r' |
        sed -e 's/[[:space:]]*$//' |
        python3 tools/credits-notices.py licences
) || {
    cat "$about_log" >&2
    exit 1
}
cat "$about_log" >&2
# A clarification whose file no longer matches its checksum, after an update, is only a
# warning to cargo-about, which then reads the crate as if unclarified: stop instead.
if grep -q 'failed to validate all files specified in clarification' "$about_log"; then
    echo "error: a clarification in about.toml no longer matches its crate's file:" >&2
    echo "  check the file, then update its checksum" >&2
    exit 1
fi

# Every component CREDITS.md lists has its licence's text there.
missing=$(
    LC_ALL=C comm -23 <(printf '%s\n' "$list" | sed -e 's/: .*//' | LC_ALL=C sort -u) \
        <(printf '%s\n' "$texts" | grep -E '^- [^ `]+ [0-9]' | LC_ALL=C sort -u)
)
if [[ -n "$missing" ]]; then
    echo "error: $texts_file has no licence text for:" >&2
    printf '%s\n' "$missing" >&2
    exit 1
fi

if [[ ${1:-} == --check ]]; then
    stale=false
    if [[ "$new" != "$(cat "$file")" ]]; then
        echo "$file's components are out of date: run tools/credits.sh" >&2
        diff <(cat "$file") <(printf '%s\n' "$new") >&2 || true
        stale=true
    fi
    if [[ ! -f "$texts_file" || "$texts" != "$(cat "$texts_file")" ]]; then
        echo "$texts_file is out of date: run tools/credits.sh" >&2
        diff <(cat "$texts_file" 2>/dev/null) <(printf '%s\n' "$texts") | head -40 >&2 || true
        stale=true
    fi
    if [[ "$stale" == true ]]; then
        exit 1
    fi
    exit 0
fi
printf '%s\n' "$new" >"$file"
mkdir -p "$(dirname "$texts_file")"
printf '%s\n' "$texts" >"$texts_file"
echo "$file: $(printf '%s\n' "$list" | wc -l | tr -d ' ') components"
echo "$texts_file: $(grep -c '^````text$' "$texts_file") licence texts"
