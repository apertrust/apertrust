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

# Fails if a file, a struct or an inline test module is past its prompt to look again
# with no reason given, or if a reason is given for one no longer past it, so the list
# only shrinks (decision 119). The prompts: a file over 2,000 lines of code, a struct over
# 30 fields, an inline test module over 300 lines. The reasons are data, each in
# .github/code-size.toml. It reads every crates/**/*.rs but generated code and the tests'
# own files (tests.rs, and anything in a tests/ folder):
#   - lines of code: those neither blank nor starting with //, a #[cfg(test)] inline
#     module's left out;
#   - an inline test module's length: its lines, from `mod` to its closing brace;
#   - a struct's fields: the named fields of its braces, at their first depth.
#   tools/check-code-size.py             every file (pre-commit when Rust or the list changes,
#                                        in CI too)
#   tools/check-code-size.py --verbose   the counts too, the longest file first

import re
import sys
import tomllib
from pathlib import Path

from rust_source import code_only

LIST = ".github/code-size.toml"
FILE_LINES = 2000
STRUCT_FIELDS = 30
INLINE_TEST_LINES = 300
KINDS = {
    "file": ("path",),
    "struct": ("path", "name"),
    "inline-tests": ("path",),
}

# An inline module, with its visibility, whose body starts on this line.
INLINE_MODULE = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*\{")
# An attribute that keeps what follows to the tests: #[cfg(test)], #[cfg(all(test, ...))],
# #[cfg(all(windows, test))]; never #[cfg(not(test))] or a feature named test-....
TEST_ONLY = re.compile(r"#\[cfg\(\s*(all\(\s*([^()]*,\s*)?)?test\b(?!\s*[-=\"])")
STRUCT = re.compile(r"\bstruct\s+([A-Za-z_]\w*)")
# A named field, after its attributes, with its visibility: `pub(crate) name: Type`.
FIELD = re.compile(r"^(pub(\([^)]*\))?\s+)?(r#)?[A-Za-z_]\w*\s*:(?!:)")
ATTRIBUTE = re.compile(r"#\s*\[")
# A where clause's keyword, a word of its own.
WHERE = re.compile(r"(?<![\w])where\b")


def closing(code: str, start: int) -> int:
    """The offset of the brace that closes the one at `start`."""
    depth = 0
    for i in range(start, len(code)):
        if code[i] == "{":
            depth += 1
        elif code[i] == "}":
            depth -= 1
            if depth == 0:
                return i
    return len(code) - 1


def test_modules(code: str) -> list[tuple[int, int]]:
    """Each inline test module's first and last line, counted from 0: a module with a
    body, under an attribute that keeps it to the tests."""
    code_lines = code.split("\n")
    offsets = [0]
    for line in code_lines:
        offsets.append(offsets[-1] + len(line) + 1)
    found = []
    number = 0
    while number < len(code_lines):
        if INLINE_MODULE.match(code_lines[number]):
            # Its attributes: everything since the item before it ended, doc comments
            # (blank in `code`) and attributes over several lines among them.
            start = offsets[number]
            item_end = max(code.rfind(c, 0, start) for c in ";{}")
            if TEST_ONLY.search(code, item_end + 1, start):
                brace = offsets[number] + code_lines[number].index("{")
                last = code.count("\n", 0, closing(code, brace))
                found.append((number, last))
                number = last + 1
                continue
        number += 1
    return found


def struct_fields(code: str) -> dict[str, int]:
    """Each struct with braces, by its name, and its named fields; a name that appears
    twice in one file keeps the larger."""
    fields = {}
    for struct in STRUCT.finditer(code):
        # Past its generics and where clause to `{`, or to `(` or `;` for a tuple or unit
        # struct. `->` in a bound's Fn() is no closing angle bracket, and a `(` once the
        # where clause has begun is a bound's, as in `where F: Fn()`.
        angle, i, bounds = 0, struct.end(), False
        while i < len(code):
            c = code[i]
            if c == "<":
                angle += 1
            elif c == ">" and code[i - 1] != "-":
                angle -= 1
            elif angle == 0 and WHERE.match(code, i):
                bounds = True
            elif angle == 0 and (c in "{;" or c == "(" and not bounds):
                break
            i += 1
        if i >= len(code) or code[i] != "{":
            continue
        body = code[i + 1 : closing(code, i)]
        # The body's pieces between commas at its first depth; a piece that starts with a
        # name and a single colon is a field. A comma inside a type's <...> splits it, but
        # what follows never starts so.
        depth, pieces, piece = 0, [], []
        for c in body:
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
            if c == "," and depth == 0:
                pieces.append("".join(piece))
                piece = []
            else:
                piece.append(c)
        pieces.append("".join(piece))
        count = sum(1 for piece in pieces if FIELD.match(without_attributes(piece).strip()))
        name = struct.group(1)
        fields[name] = max(fields.get(name, 0), count)
    return fields


def without_attributes(piece: str) -> str:
    """`piece` with its leading attributes, #[...], taken off."""
    piece = piece.lstrip()
    while attribute := ATTRIBUTE.match(piece):
        depth = 0
        for i in range(attribute.end() - 1, len(piece)):
            if piece[i] == "[":
                depth += 1
            elif piece[i] == "]":
                depth -= 1
                if depth == 0:
                    break
        piece = piece[i + 1 :].lstrip()
    return piece


def measure(path: Path) -> tuple[int, list[int], dict[str, int]]:
    """A file's lines of code, its inline test modules' lengths and its structs' fields."""
    text = path.read_text(encoding="utf-8")
    code = code_only(text)
    modules = test_modules(code)
    in_tests = set()
    for first, last in modules:
        in_tests.update(range(first, last + 1))
    # Comments, block comments among them, are blank in `code`.
    lines = sum(
        1
        for number, line in enumerate(code.split("\n"))
        if number not in in_tests and line.strip()
    )
    return lines, [last - first + 1 for first, last in modules], struct_fields(code)


def sources(root: Path) -> list[Path]:
    """Every Rust file in crates/ but generated code and the tests' own files."""
    return sorted(
        path
        for path in (root / "crates").rglob("*.rs")
        if "generated" not in path.parts
        and "tests" not in path.relative_to(root).parts[:-1]
        and path.name != "tests.rs"
    )


def main() -> int:
    verbose = "--verbose" in sys.argv[1:]
    root = Path(__file__).resolve().parent.parent
    measured = {
        path.relative_to(root).as_posix(): measure(path) for path in sources(root)
    }

    found = []
    with open(root / LIST, "rb") as file:
        listed = tomllib.load(file)
    entries = {kind: {} for kind in KINDS}
    for kind, items in listed.items():
        if kind not in KINDS:
            found.append(f"{LIST} has [[{kind}]], which is none of {', '.join(KINDS)}")
            continue
        for entry in items:
            keys = KINDS[kind]
            if any(not isinstance(entry.get(key), str) for key in keys):
                found.append(f"{LIST}: a [[{kind}]] entry needs {' and '.join(keys)}: {entry}")
                continue
            key = tuple(entry[key] for key in keys)
            what = " ".join(key)
            if key in entries[kind]:
                found.append(f"{LIST} lists [[{kind}]] {what} twice")
            if not str(entry.get("reason", "")).strip():
                found.append(f"{LIST}: [[{kind}]] {what} has no reason: say why it stays as it is")
            entries[kind][key] = entry

    def check(kind, key, size, prompt, what):
        """`what`, sized `size`, against its prompt and the list."""
        listed = key in entries[kind]
        if size > prompt and not listed:
            found.append(
                f"{what}, over {prompt:,}: split it along its concepts, or give its reason"
                f" in {LIST} as [[{kind}]]"
            )
        elif listed and size <= prompt:
            found.append(f"{what}, {prompt:,} or fewer now: remove it from {LIST}")

    for path, (lines, tests, structs) in measured.items():
        check("file", (path,), lines, FILE_LINES, f"{path} has {lines:,} lines of code")
        longest = max(tests, default=0)
        tests_said = (
            f"{path}'s longest inline test module has {longest:,} lines"
            if longest
            else f"{path} has no inline test module"
        )
        check("inline-tests", (path,), longest, INLINE_TEST_LINES, tests_said)
        for name, count in structs.items():
            check("struct", (path, name), count, STRUCT_FIELDS, f"{path}'s {name} has {count} fields")

    for kind, keyed in entries.items():
        for key in keyed:
            path = key[0]
            if path not in measured:
                found.append(f"{LIST} lists [[{kind}]] {path}, which is no Rust file it reads")
            elif kind == "struct" and key[1] not in measured[path][2]:
                found.append(f"{LIST} lists [[struct]] {key[1]} in {path}, which has no such struct")

    if verbose:
        for path, (lines, tests, structs) in sorted(measured.items(), key=lambda item: -item[1][0]):
            counts = [f"{lines:6,} lines of code"]
            if tests:
                counts.append(f"inline tests {', '.join(f'{length:,}' for length in tests)} lines")
            if structs:
                name, count = max(structs.items(), key=lambda item: item[1])
                counts.append(f"largest struct {name}, {count} fields")
            print(f"{path}: {'; '.join(counts)}")

    for line in found:
        print(line, file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
