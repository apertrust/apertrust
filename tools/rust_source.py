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

# Rust source with its comments and literals blanked, which the checkers in tools/ read
# so a brace or a word in a string or a comment is never taken for code.

import re

# The start of a string literal: "...", b"...", r#"..."#, br#"..."#, c"..." and the like.
STRING = re.compile(r'(?<![\w])(b|c)?(r(#*))?"')
# A character literal, as 'x', '"', '\'' or '\u{e9}', and not a lifetime's 'a.
CHARACTER = re.compile(r"'(\\'|\\[^'\n]+|[^\\'\n])'")


def code_only(text: str) -> str:
    """`text` with its comments and literals blanked, every newline kept, so an offset or
    a line in it is the same in `text`."""
    out = list(text)
    i = 0
    while i < len(text):
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = len(text) if end < 0 else end
        elif text.startswith("/*", i):
            # Block comments nest.
            depth, end = 1, i + 2
            while end < len(text) and depth:
                if text.startswith("/*", end):
                    depth, end = depth + 1, end + 2
                elif text.startswith("*/", end):
                    depth, end = depth - 1, end + 2
                else:
                    end += 1
        elif string := STRING.match(text, i):
            if string.group(2):
                # A raw string ends at its quote and as many #s, and has no escapes.
                close = '"' + string.group(3)
                end = text.find(close, string.end())
                end = len(text) if end < 0 else end + len(close)
            else:
                end = string.end()
                while end < len(text) and text[end] != '"':
                    end += 2 if text[end] == "\\" else 1
                end += 1
        elif character := CHARACTER.match(text, i):
            end = character.end()
        else:
            i += 1
            continue
        for k in range(i, min(end, len(text))):
            if out[k] != "\n":
                out[k] = " "
        i = end
    return "".join(out)
