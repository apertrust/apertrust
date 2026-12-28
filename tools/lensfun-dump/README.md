# lensfun-dump

A development-only helper that writes lensfun 0.3.4's own answers as text, for `apertrust-lensfun`'s tests to hold the port to (decision 165; the port spec, `lens-lensfun` in `docs/ports/`). It is a reference tool, as Exiv2's dumps are. It is built by hand on a developer's machine against Homebrew's lensfun 0.3.4, outside the Cargo workspace. Neither cargo nor CI builds it, and no package ships it.

## Building it

On macOS, with Homebrew's lensfun 0.3.4 (`brew install lensfun`, which brings GLib):

```sh
c++ -std=c++11 -O1 -Wall tools/lensfun-dump/lensfun-dump.cpp \
  $(pkg-config --cflags --libs lensfun glib-2.0) -o /tmp/lensfun-dump
```

Check that it links lensfun 0.3.4 (`otool -L /tmp/lensfun-dump`, "current version 0.3.4"): lensfun 0.3.95 and later read another database version and search differently. Build it outside the repository, so its binary is never committed.

## Writing the fixtures

From the repository's root, over the database Apertrust ships:

```sh
/tmp/lensfun-dump lookup data/lensfun tools/lensfun-dump/queries.tsv > crates/lensfun/tests/fixtures/lookup.txt
/tmp/lensfun-dump names data/lensfun > crates/lensfun/tests/fixtures/names.txt
/tmp/lensfun-dump unicode > crates/lensfun/tests/fixtures/unicode.txt
```

- **`lookup`:** each query of `queries.tsv` (its first lines say how they are written), then lensfun's answers in its order, with their scores: `FindCamerasExt`, `FindLenses` with the pattern `GuessParameters` fills, and a camera search followed by a lens search on its first camera, as darktable's defaults search. `crates/lensfun/tests/lookup.rs` holds the port to them.
- **`names`:** each lens of the database, in its order, its model alone through `GuessParameters`: the focal range and the aperture the name gives.
- **`unicode`:** every code point GLib's `g_unichar_tolower` or `g_utf8_casefold` changes, or `g_unichar_isspace` reads as white space, which lensfun's comparisons of names use. `crates/lensfun/src/strings/tests.rs` holds the port's to them for every code point.

The database is read file by file in name order with `lfDatabase::Load (filename)`, so no system database, update folder or person's lensfun folder is read. Each fixture's first lines name the command, lensfun's version and GLib's.

A query added to `queries.tsv` needs the fixture written again, and the count in `every_lookup_answers_as_lensfun_does` raised. A line ends in no white space, since the pre-commit hooks strip it: a query ends with its flags.
