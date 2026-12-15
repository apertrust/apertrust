#!/usr/bin/env python3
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

"""Puts the notices Apertrust supplies into licences/components.md's text.

Reads cargo-about's output on standard input and writes it with the notices of
licences/notices.toml in place of the standard text of each crate it names: cargo-about
gives a crate whose package has no licence file the licence's standard text, whose line for
the holder is a placeholder. A published text with no holder line at all (ntapi's) gets its
entry's notice the same way, though a crate under one that no entry names is let be: many
crates ship the licence that way. Exits 1, saying why, for a crate under a placeholder text
that no entry names, and for an entry that names no crate under either (tools/credits.sh).
"""

import re
import sys
import tomllib
from pathlib import Path

PLACEHOLDER = re.compile(r"<year>|<copyright holders>|<owner>")
HOLDER = re.compile(r"^\s*(copyright|\(c\)|©)", re.I | re.M)
# A list of crates, a blank line, and the text they share, fenced with four backticks.
BLOCK = re.compile(r"((?:- [^\n]+\n)+)\n````text\n(.*?)\n````\n", re.S)


def lacks_holder(text: str) -> bool:
    """Whether a licence text has no holder: a placeholder in its place, or no line for one."""
    return bool(PLACEHOLDER.search(text)) or not HOLDER.search(text)


def notice_text(path: Path) -> str:
    """A notice file's text, without its header of `# ` lines."""
    lines = path.read_text().split("\n")
    while lines and lines[0].startswith("# "):
        lines.pop(0)
    return "\n".join(lines).strip("\n")


def main() -> int:
    folder = Path(sys.argv[1])
    entries = tomllib.loads((folder / "notices.toml").read_text())["notice"]
    file_of = {crate: entry["file"] for entry in entries for crate in entry["crates"]}
    texts = sys.stdin.read()
    blocks = list(BLOCK.finditer(texts))
    # The crates with a text of their own, which a placeholder text may repeat.
    own = {
        line[2:].rsplit(" ", 1)[0]
        for block in blocks
        if not lacks_holder(block.group(2))
        for line in block.group(1).splitlines()
    }
    named, unnamed = set(), []

    def supply(block: re.Match) -> str:
        if not lacks_holder(block.group(2)):
            return block.group(0)
        placeholder = PLACEHOLDER.search(block.group(2))
        by_file: dict[str, list[str]] = {}
        kept = []  # a crate under a text with no holder line that no entry names
        for line in block.group(1).splitlines():
            crate = line[2:].rsplit(" ", 1)[0]
            if crate in file_of:
                named.add(crate)
                by_file.setdefault(file_of[crate], []).append(line)
            elif not placeholder:
                kept.append(line)
            elif crate not in own:
                unnamed.append(crate)
        parts = [
            "\n".join(lines) + "\n\n````text\n" + notice_text(folder / "notices" / file) + "\n````\n"
            for file, lines in sorted(by_file.items())
        ]
        if kept:
            parts.append("\n".join(kept) + "\n\n````text\n" + block.group(2) + "\n````\n")
        return "\n".join(parts)

    out = BLOCK.sub(supply, texts)
    stale = sorted(set(file_of) - named)
    if unnamed or stale:
        for crate in sorted(set(unnamed)):
            print(
                f"error: {crate} has the licence's standard text with a placeholder for its "
                f"holder: add its notice to {folder}/notices.toml",
                file=sys.stderr,
            )
        for crate in stale:
            print(
                f"error: {folder}/notices.toml names {crate}, which has a text with its holder: "
                "drop it from its entry",
                file=sys.stderr,
            )
        return 1
    sys.stdout.write(out)
    return 0


sys.exit(main())
