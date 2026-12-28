# 0169. A text kind of parameter, its value an owned string

## Context

darktable stores some parameters as text. Its lens correction holds `camera` and `lens` as `char[128]`, the names lensfun's lookup searches by, and other modules hold text too (lut3d's file and LUT names, watermark's text). Lens Correction offers the names from lists (`Operation::text_choices`, decision 165) and takes a typed name, and an edit must keep the one chosen. `apertrust-plugin`'s parameters are numbers, whole numbers, choices and booleans ([0021](0021-the-operation-interface.md)), and `Value` is `Copy`, so the lens schema leaves the names out and always uses the photo's.

The kind must keep decision 21's rules: a caller's bad value refused, a saved edit's made usable, so a photo always opens. It must keep [0043](0043-settings-and-apertrusts-folders.md)'s: an addition never raises a version, and an older build opens an edit holding what it lacks for viewing only. Kernels are fp32 only and never read text.

## Decision

**The kind:** `Kind::Text { default: &'static str, max_bytes: usize }` in `crates/plugin/src/params.rs`, the most bytes its UTF-8 may take. `Kind` stays `Copy`. Lens correction's `camera` and `lens` are each `Kind::Text { default: "", max_bytes: 127 }`, darktable's `char[128]` without its terminator; `defaults(image)` gives the photo's names.

**The value:** `Value::Text(String)`. `Value` loses `Copy` and keeps `Clone` and `PartialEq`; so does `apertrust_tools::Setting`, which holds one. The API changes only where a value is passed by value:

- `ParamValues::get` still returns `Option<Value>`, a clone, so comparisons such as `get(name) == Some(Value::Float(1.0))` stay as they are;
- `ParamValues::iter` yields `(&str, &Value)`;
- `Param::check(&Value)`, `Param::text(&Value)` and `Param::clamp(Value)`;
- `ParamValues::text(name) -> &str` beside `float`, `int`, `choice` and `flag`, panicking as they do on a value that is not resolved.

On the wire it is `{"type":"Text","data":"…"}`, an addition to the session protocol's values.

**The check,** in a module of its own, `crates/plugin/src/params/text.rs`, which the tools' text control and the lens crate's name handling use too:

- the text's UTF-8 takes at most `max_bytes` bytes;
- it holds no control character (`char::is_control`, U+0000 to U+001F and U+007F to U+009F). A NUL would end darktable's string early, a tab or a line end would turn into a space when the XMP is read back, and most of the C0 range cannot be written in XML 1.0;
- the empty text is a value, darktable's "no name";
- nothing is trimmed or normalised, and values compare byte for byte.

A value set from the CLI, a script, MCP or the session protocol that is too long is refused with `ParamError::TooLong { name, bytes, max_bytes }`, and one with a control character with `ParamError::Invalid`. A value read from a saved edit that is too long is cut at the last character boundary within `max_bytes`, with a warning, as a number out of range is clamped (`Param::clamp`); the lens crate's `lensfun::defaults::fixed` becomes this cut. A control character stays refused there too, and the value is left out as any value the edit cannot read.

**As text:** `Param::parse` takes the text as it is and `Param::text` writes it as it is, so they round-trip exactly; `Display` writes it unquoted. In the `.apxmp` sidecar the value is the attribute's text, escaped by `apertrust_library::sidecar`'s XMP layer (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`) as the build record already is. With control characters refused, XML's attribute normalisation cannot change it on reading.

**Defaults and history:** a text value equal to its default is not kept and follows each photo, as any value. Being at the default is byte equality. A change of the text is one change and one history step, as any value's. Keystrokes are never merged into steps, because the lens list row writes only when a name is chosen or a typed one confirmed; typing filters the list and sets nothing.

**In tools** (built, with the lists of decision 171): `ControlKind::Text { default: &'static str, max_bytes: usize }` and `ControlValue::Text(String)` in `apertrust-tools`. The control's `parse`, `text` and `clamp` use the plugin's text module. `Map::Same` binds it to a `Kind::Text` parameter with the same `max_bytes`, which `check` holds. `check`'s values for a text control are the empty text, its default and one of `max_bytes` bytes ending on a multi-byte character, so decision 32's invariant, a tool that is off is a no-op, covers it. The only row that will draw one is Lens Correction's lens list row, its choices from `Operation::text_choices` (decision 165). Until those rows are built, Lens Correction fixes `camera` and `lens` at the photo's names (`ProcessingTool::fixed`), as it fixes the other Lensfun fields.

**Kernels never see text.** `prepare` reads `params.text(…)` on the CPU, for the lookup, and writes only numbers into uniforms and tables. The CLI's drag and reference matching take float parameters alone and pass text parameters by.

**darktable's text fields:** a decoder reads a `char[N]` up to its first NUL, or all of it where there is none, as UTF-8, then cuts it to the parameter's `max_bytes`. Bytes that are not UTF-8, or a control character, refuse the entry with `DarktableParamsError::NotPorted`, naming the field.

**An older build** (decision 43): adding a text parameter or a text control is an addition, so neither the schema's version nor the tool's rises. A build without the kind, or without the parameter or control, reads an edit holding it as any parameter or control it lacks: left out with a warning, and the edit opened for viewing only, so a save never loses the name.

**Built:** the kind in `apertrust-plugin`, with its check and cut in `apertrust_plugin::text`; lens correction's `camera` and `lens`, filled by `defaults(image)` and searched by the automatic scale; Lens Correction fixing both; `ports/lens.rs`'s reading of darktable's names; and the tools' text control, with decision 171's lists. **Planned:** Lens Correction's lens list rows, which draw it.

**Out of scope:** text over several lines, a general text field row, lists of texts, text in third-party plugins' declarative schemas (which comes with them), and a shared or interned string type.

## Options considered

- **A text map beside `ParamValues`,** `Value` staying `Copy`: every path that walks the values (the sidecar, the session's values, `Setting`, the mapping, the golden harness, the CLI) would need a second one, and a path that missed it would drop the names silently.
- **An interned handle,** a `Copy` index into a table for the whole process: global state shared by parallel tests, every distinct text kept for the process's life (an MCP server's included), and serde made to write the text instead of the index.
- **A fixed inline buffer** (`[u8; 127]` and a length), `Copy` as darktable's layout is: every `Value` would grow from 16 bytes to about 136, and one size would have to serve every future text parameter, watermark's 512-byte text among them.
- **`Arc<str>`,** cheap to clone: it needs serde's `rc` feature and an API of its own, for no measurable gain on two names of at most 127 bytes cloned once a plan. It can replace `String` later without changing the sidecar or the wire.
- **Each byte as a whole-number parameter** (`camera_0` to `camera_126`), as arrays are named: 254 parameters for two names, unreadable in the sidecar and the CLI.
- **A choice with options known at run time:** a choice is an index into a list fixed in the schema, while the database's names are known only at run time, and the edit must hold the name, not its place in a list.

## Consequences

- Lens correction's schema gains `camera` and `lens`, still version 1; `defaults(image)` writes them, and the setup and the automatic scale search by the parameters' names. The golden harness's lens decoder reads darktable's names and no longer refuses a set Lensfun entry for them ([docs/ports/lens-lensfun.md](../ports/lens-lensfun.md), Slices, task 23).
- `apertrust-plugin`'s parameter tests cover the check, the cut and the round trip; the sidecar's cover a name with `&`, `<`, `"`, a multi-byte character and exactly 127 bytes, read back equal.
- The compiler finds every place that relied on `Value` or `Setting` being `Copy`; most of the code that builds or matches values compiles unchanged.
- [docs/plugins.md](../plugins.md#parameters) describes the kind.
