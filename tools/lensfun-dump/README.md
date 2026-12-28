# lensfun-dump

A development-only helper that writes lensfun 0.3.4's own answers as text, for `apertrust-lensfun`'s tests, and `apertrust-op-lens`'s of the Lensfun method's defaults and its tool's lists, to hold the port to (decision 165; the port spec, `lens-lensfun` in `docs/ports/`). It is a reference tool, as Exiv2's dumps are. It is built by hand on a developer's machine against Homebrew's lensfun 0.3.4, outside the Cargo workspace. Neither cargo nor CI builds it, and no package ships it.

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
/tmp/lensfun-dump interpolate data/lensfun crates/lensfun/tests/fixtures/synthetic.xml \
  crates/lensfun/tests/fixtures/interpolate.tsv 2>/dev/null > crates/lensfun/tests/fixtures/interpolate.txt
/tmp/lensfun-dump modifier data/lensfun crates/lensfun/tests/fixtures/synthetic.xml \
  crates/lensfun/tests/fixtures/modifier.tsv 2>/dev/null > crates/lensfun/tests/fixtures/modifier.txt
/tmp/lensfun-dump maps > crates/lensfun/tests/fixtures/maps.txt
/tmp/lensfun-dump defaults data/lensfun crates/op/lens/tests/fixtures/defaults.tsv \
  > crates/op/lens/tests/fixtures/defaults.txt
/tmp/lensfun-dump choices data/lensfun crates/op/lens/tests/fixtures/choices.tsv \
  > crates/op/lens/tests/fixtures/choices.txt
```

- **`lookup`:** each query of `queries.tsv` (its first lines say how they are written), then lensfun's answers in its order, with their scores: `FindCamerasExt`, `FindLenses` with the pattern `GuessParameters` fills, and a camera search followed by a lens search on its first camera, as darktable's defaults search. `crates/lensfun/tests/lookup.rs` holds the port to them.
- **`names`:** each lens of the database, in its order, its model alone through `GuessParameters`: the focal range and the aperture the name gives.
- **`unicode`:** every code point GLib's `g_unichar_tolower` or `g_utf8_casefold` changes, or `g_unichar_isspace` reads as white space, which lensfun's comparisons of names use. `crates/lensfun/src/strings/tests.rs` holds the port's to them for every code point.
- **`interpolate`:** for each lens of `crates/lensfun/tests/fixtures/interpolate.tsv`, `InterpolateDistortion`, `InterpolateTCA`, `InterpolateFov` and `InterpolateRealFocal` at focal lengths on, between and beyond its calibrations, and `InterpolateVignetting` over focal lengths, apertures and distances. `crates/lensfun/tests/interpolate.rs` holds the port to them.
- **`modifier`:** for each query of `crates/lensfun/tests/fixtures/modifier.tsv`, an `lfModifier`'s constants, what `Initialize` returns, its callbacks in order with their priorities, functions and data, `GetAutoScale` both ways, and `ApplySubpixelGeometryDistortion` and the vignetting factor at a grid of pixels. `crates/lensfun/tests/modifier.rs` holds the port to them.
- **`maps`:** each of lensfun's map functions called directly on a table of points: the twenty projections at three focal lengths, distortion and TCA forward and inverse, the scale and vignetting. `crates/lensfun/tests/maps.rs` holds the port to them.
- **`defaults`:** for each photo of `crates/op/lens/tests/fixtures/defaults.tsv`, its EXIF's names and numbers and its size, the Lensfun method's defaults as darktable 5.8.0's `reload_defaults` computes them, its lensfun calls made as it makes them: the camera `FindCamerasExt` finds first, the lens's name after `_lens_sanitize` or a fixed-lens camera's shortest, the target geometry, the crop factor, the distance and the automatic scale, with the lens it is computed for. The C++ restates `reload_defaults`, `_lens_sanitize` and `_get_autoscale_lf` from `src/iop/lens.cc` at darktable's `release-5.8.0` tag. `apertrust-op-lens`'s `src/lensfun/defaults/tests.rs` holds the port to them.
- **`choices`:** for each query of `crates/op/lens/tests/fixtures/choices.tsv`, the camera and lens lists darktable 5.8.0's GUI shows and what a choice writes, its lensfun calls as it makes them: the cameras the photo's model finds and every camera, the lenses the photo's lens finds on the stored camera, every lens for that camera and a typed name's on every mount, each with its maker, model, mounts, ranges, crop factor and type; a camera's crop factor, and a lens's focal length for a prime and its automatic scale. Searching by the model alone, as the render does, it leaves out the maker `_camera_autosearch_clicked` passes unset. `apertrust-op-lens`'s `src/lensfun/choices/tests.rs` holds the Lensfun method's `text_choices` and `text_chosen` to them.

`interpolate` and `modifier` read the database with `crates/lensfun/tests/fixtures/synthetic.xml` after it: made-up lenses for the paths the shipped database does not reach, such as calibrations out of order, of model `none`, a second model, zero terms and every lens type. The C++ reads `lfModifier`'s private members and static map functions by defining `private` as `public` around `lensfun.h`, and restates the callback structures of lensfun's private header, which Homebrew does not install; both are 0.3.4's. `InterpolateFov` is deprecated in 0.3.4, so the two commands print its warnings, sent to `/dev/null` above.

The database is read file by file in name order with `lfDatabase::Load (filename)`, so no system database, update folder or person's lensfun folder is read. Each fixture's first lines name the command, lensfun's version and GLib's.

A query added to `queries.tsv`, the fixtures' `interpolate.tsv` or `modifier.tsv`, `defaults.tsv` or `choices.tsv` needs its fixture written again, and the count its test asserts raised: `every_lookup_answers_as_lensfun_does`, `every_interpolation_answers_as_lensfun_s`, `every_modifier_answers_as_lensfun_s`, `the_defaults_are_reload_defaults_with_lensfun_s_answers` or the counts in `src/lensfun/choices/tests.rs`; a point added to `maps`, the counts in `every_map_computes_as_lensfun_s`. A line ends in no white space, since the pre-commit hooks strip it: a lookup query ends with its flags, and `choices` reads the empty fields a line leaves out at its end.
