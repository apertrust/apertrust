# Plugins

## In short

An operation is one engine algorithm, what darktable's iop is without its GUI. Every operation, built-in or third-party, is a plugin behind one interface (decision 20). A built-in one is a crate compiled in, and a third-party one is to come as a declarative package, never a native shared library. The GUI's job goes to tools, which bind to the parameters of one or more operations (decision 4). darktable's modules are never loaded; darktable's code is the reference for reimplementing them. This area covers the operation interface in `apertrust-plugin`, one crate per operation, manifests and parameter schemas, the passes an operation runs, and how third-party plugins are to load.

The pipeline that runs operations is [engine.md](engine.md). The tools people edit with, bound to operations' parameters, are its [tool layer](engine.md#the-tool-layer) and [tools/README.md](tools/README.md). Each crate's state is in [crates.md](crates.md).

### The rules a change keeps

- **One crate per operation** (decision 20), `apertrust-op-<id>` in `crates/op/<id>`, listed in `apertrust-operations`. The engine depends only on `apertrust-plugin`; the binaries hand it the list ([Loading](#loading)).
- **No darktable code at run time.** Modules are never loaded and there is no compatibility bridge; each port follows darktable's four steps ([darktable's role](#darktables-role)).
- **A plugin declares its slot and cannot reorder the pipeline.** No two operations share a slot, and the numbers rise with the stages. `crates/operations/tests/order.rs` holds the rules ([Slots](#slots)).
- **One owning tool per parameter.** A tool that owns a parameter another tool owns, or one that does not exist, is reported as failed and left out (decision 28).
- **Parameters cross the interface as data,** checked against the schema. A value from the CLI, a script, MCP or the session protocol is rejected when out of range; one loaded from a saved edit is clamped with a warning ([Parameters](#parameters)).
- **Schema versions and migrations are mandatory.** A version rises for a removal or a change, never for an addition (decision 43).
- **Kernels keep data on the GPU.** Only a readout's counts and, once per photo, the raw's histogram are read back (decisions 19 and 87).
- **Kernels never write a local at a run-time index,** which FXC fails or may fail to compile; the engine's naga test checks every built-in kernel (decision 10). Built-in kernels write their workgroup memory before reading it, and the engine does not zero it (decision 80).
- **A differentiable operation exports its derivative entry points,** and only differentiable plugins take part in reference matching and other optimisation features (decision 11).
- **Generated WGSL is committed and never edited by hand.**
- **The interface has no wgpu,** so a declarative package can implement it later ([The interface](#the-interface)).
- **A readout runs in the viewport alone,** only while a client asks, and no export, tile, fusion or derivative ever sees it ([Readouts](#readouts)).
- **A render that leaves out what its parameters ask says so in a note,** never as a silent copy. A note depends on the parameters and the photo alone and changes no pixel (decision 171; [Notes](#notes)).

### The parts of an operation

| Part | What it is | Detail |
| --- | --- | --- |
| Manifest | ID, version, domain, slot, layer support, differentiable flag, `radius`, `default_enabled`, views and readouts | [What an operation has](#what-an-operation-has) |
| Parameter schema | Operation parameters with ranges, units and meaning; versioned, with migrations | [Parameters](#parameters) |
| Kernels | Slang source with one entry point per pass, and its generated WGSL | [One crate per operation](#one-crate-per-operation) |
| `prepare` | From the parameters and the image's context to uniforms and tables, as darktable's `commit_params` does | [The interface](#the-interface) |
| Pass | One kernel dispatch: per-pixel, spatial (`PassKind::Spatial`) or whole-image (`PassKind::Reduction`) | [Passes](#passes) |
| Readout | What an operation measures of the photo for its tool's panel | [Readouts](#readouts) |
| Note | What `prepare` tells about its render: a correction not applied, or a warning | [Notes](#notes) |
| Slot | The stage whose data the operation reads, then its order number | [Slots](#slots) |
| `ImageContext` | What `prepare` knows of the image: size, scale, the camera's metadata and names, what White Balance applied, the raw's histogram | [The image context](#the-image-context) |
| Geometry | An operation that moves pixels returns darktable's region and point maps from `Operation::geometry` | [The interface](#the-interface) |
| Speed declarations | What an operation can declare so the engine runs it in less time or memory, each off by default but two sizes | [What an operation declares for speed](#what-an-operation-declares-for-speed) |
| Tests and provenance | Golden cases, the gradient check and invariant tests; the darktable module, its source files and its release | [What an operation has](#what-an-operation-has) |

### How a plugin loads

1. **Built-in operations are compile-time plugins,** each its own crate. Modular and type-safe, with no loading at run time.
2. **Third-party plugins come later as declarative packages:** manifest, schema and WGSL kernels as data, any CPU-side logic as a sandboxed WebAssembly component, and a tool definition that binds the package's parameters.
3. **No native shared-library plugins:** Rust has no stable ABI, packaging would be per platform, and a faulty plugin could crash the app.

The engine builds the pipeline from manifests: the operations an unedited photo runs, and the others while a tool's binding sets them. The UI builds tool panels from tool definitions, and MCP exposes them as MCP tools.

### Where its code lives

- **`apertrust-plugin`** (`crates/plugin`): the interface in `src/` (`operation.rs`, `manifest.rs`, `pass.rs`, `params.rs`, `image.rs`, `readout.rs`, `raw_histogram.rs`, `darktable.rs`), and the shared Slang in `slang/` (`components.slang`, `pass.slang`, `box_downscale.slang`, `input_histogram.slang`, `readout.slang`).
- **`apertrust-op-<id>`** (`crates/op/<id>`): `slang/<id>.slang`, `generated/<id>.wgsl`, `src/setup.rs` (`prepare`) and `src/lib.rs` (manifest, schema, provenance, `impl Operation`).
- **`apertrust-operations`** (`crates/operations`): the explicit list of built-in operations in darktable's order, with `order.md`, and the tests `tests/order.rs` and `tests/naga.rs`.
- **`apertrust-color`:** shared colour maths. **`apertrust-golden`:** the golden cases. **`apertrust-raw`:** the camera's names.
- **Read first:** [standards/gpu.md](../standards/gpu.md) and the `slang-kernels` skill for a kernel, [standards/darktable.md](../standards/darktable.md) and the `port-module` skill for a port, the `new-plugin` skill for a new operation, [standards/tools.md](../standards/tools.md) for a tool that binds to it.

### Built and planned

- **Built:** the interface; every built-in operation as a compile-time plugin in a crate of its own, listed in `apertrust-operations`; readouts, including those that take places (decision 139); text parameters (decision 169) and a tool's text control; `Operation::text_choices` and `text_chosen` (decisions 165 and 171), Lens correction's the first; notes from `prepare`, which the plan keeps and the session reports with the tool's state, Lens correction's the first (decision 171); darktable's parameter decoders for exposure, temperature, channelmixerrgb and rgbcurve; `Pass::frozen_in_drag` and `ImageContext::drag_freeze`, with the planner's check and the frozen key, and the colour equalizer's frozen passes and frozen layout (decision 176); `Operation::whole_image_reach`, `ImageContext::round_area` and `round_window`, the interface of a zoomed round run area by area, which the engine uses, the Colour Equalizer the first to declare a reach (decision 99). `ImageContext::defer_setup`, `Prepared::deferred`, `SetupWork` and `Operation::run_setup`, the interface of setup work that may take long, run as a job, Lens correction's search for distort mode's decisions the first (decision 179).
- **Planned:** third-party plugins as declarative packages; `Operation::reach`; the other operations' darktable decoders; the image context's `kind` and `profile` (decision 111); `PassKind::Reduction`'s rename to `WholeImage`; the frozen passes of the heavy operations after the colour equalizer (decision 176).

### Checking a change

- `tools/build-kernels.sh --check` lists stale or orphaned generated WGSL.
- `cargo test -p apertrust-operations` runs the slot-order and naga tests over every built-in kernel.
- `cargo run --release -p apertrust-golden -- run CASE` and `-- gradient CASE` check a kernel against darktable and its derivatives against finite differences ([testing.md](testing.md)).
- `tools/clippy.sh` lints for this platform.

## Details

### Status

**Built:**

- the interface, and every built-in operation as a compile-time plugin in a crate of its own, listed in `apertrust-operations`, under the rules below;
- readouts.

**Planned:**

- third-party plugins as declarative packages.

### What an operation has

| Part | Purpose |
| --- | --- |
| Manifest | ID, version, domain (scene or display), slot (a stage and an order number, darktable's where Apertrust keeps darktable's place; decision 22), a second slot where its tool may move it (`second_slot`, after the tone mappers: `rgbcurve`'s working 46.2 and `rgblevels`' 46.3; decision 151), layer support, differentiable flag, neighbourhood radius at full resolution (`radius`, by which a tile's region grows; the default of the planned `Operation::reach`, decision 13), `default_enabled`: whether an unedited photo runs it, or only a tool's binding adds it (decision 28), and `photo_mode_views`: the views it shows while an Adjust photo mode on asks for one, `uncropped` for rotate and perspective (decision 124), and `views`: those it shows while its tool's `View` end item is on, each a `ViewDef { id, alone }`, `zones` for the tone equalizer, shown alone, and `shadows`, `mid_tones` and `highlights` for colour balance, rendered by the rest of the pipe (decision 107) |
| Parameter schema | Operation parameters with ranges, units and meaning; versioned, with migrations |
| Kernels | Slang source, with one entry point per pass and, for an operation with a continuous parameter a gradient flows through, the derivative entry points, which the raw stage's kernels, crop, flip, colorin and colorout have not (decisions 11 and 21), and its generated WGSL |
| Setup | `prepare`: from the parameters and the image's context to uniforms and tables, as darktable's `commit_params` does |
| Tests | Golden cases, the gradient check and invariant tests |
| Provenance | The darktable module, its source files and the release its port follows: the one it was ported from, or the release a port from a master commit was followed to, that commit named in its port spec |

The engine builds the pipeline from manifests: the operations an unedited photo runs, and the others while a tool's binding sets them. The UI builds tool panels from tool definitions, and MCP exposes them as MCP tools.

### One crate per operation

Decision 20, in `crates/op/`:

```text
crates/op/agx/      apertrust-op-agx
  slang/agx.slang           one entry point per pass, plus agx_backward and agx_forward_diff
  generated/agx.wgsl        committed, validated with naga
  src/setup.rs              prepare(): darktable's commit_params
  src/lib.rs                manifest, schema and its versions, provenance, impl Operation
```

The port spec stays in `docs/ports/<id>.md` and the golden cases in `apertrust-golden`.

### The interface

The interface lives in `apertrust-plugin`, as plain data plus `prepare` and without wgpu, so a declarative package can implement it later:

```rust
pub trait Operation: Send + Sync {
    fn manifest(&self) -> &'static Manifest;
    fn schema(&self) -> &'static Schema;
    fn kernel(&self) -> &'static Kernel;
    fn defaults(&self, image: &ImageContext) -> ParamValues; // the schema's unless overridden
    fn prepare(&self, params: &ParamValues, image: &ImageContext, input: &ImageDesc)
        -> Result<Prepared, PrepareError>;
}
```

**How `prepare` refuses** (decision 170): it returns `PrepareError`, with two variants, each `#[from]` its type so `?` on a helper returning `NotPorted` still works:

- `NotPorted(NotPorted { operation, what })`, "{operation}: {what} is not ported yet", for what the port does not cover yet: a warp interpolator other than bicubic, a demosaic method, dithering;
- `Unavailable(Unavailable { operation, what, why })`, "{operation}: {what} cannot run: {why}", for a ported operation that cannot render without what the install should give it: a file it ships missing or not the build's, or a platform that gives none.

An operation that can still render without it, leaving its correction out, renders and says so in a note instead ([Notes](#notes)). Lens correction's Lensfun method does so where lensfun's database is unavailable (decision 171; [lens-lensfun.md](ports/lens-lensfun.md#the-database)), so no shipped operation refuses as `Unavailable` now. The variant stays for an operation that cannot render at all without what it lacks, as one reading a downloaded model would.

The engine turns each into its own `PlanError` variant, so a client says which, never "not ported" for a broken install (rule 20).

**Setup work that may take long** (decision 179) never runs in a plan the engine thread builds, which sets `ImageContext::defer_setup` ([The image context](#the-image-context)). There `prepare` uses what the operation has kept and renders as it can without the rest, and returns what it left out in `Prepared::deferred`: each a `SetupWork { key: Vec<u8> }`, plain data, the operation's own bytes naming the work. The session runs each as a quiet job, deduplicated by the operation's id and the key, which calls `Operation::run_setup(&self, work: &SetupWork)` on a worker. That keeps the result where `prepare` finds it, with no GPU and no return value; the default does nothing, for an operation that never defers. When it ends the live frame is planned again, and the frame rendered meanwhile is marked pending ([engine.md](engine.md#planning)). Where `defer_setup` is false, an export's plans, the golden harness's and the tests', `prepare` does the work itself and defers nothing. A key and a method, not a closure, keep `Prepared` plain data and the interface one a declarative package can implement. Lens correction's search for distort mode's decisions is the first ([lens-lensfun.md](ports/lens-lensfun.md)).

**darktable's parameters** (decision 51): `Operation::darktable_params(&DarktableParams) -> Result<ParamValues, DarktableParamsError>`, in `apertrust_plugin::darktable`, decodes a darktable blob of the operation's module into the schema's values. The blob is its `version` and `bytes` as darktable's history stores them, at any version darktable can store, and the decoding goes through darktable's `legacy_params` chain. Each operation implements it in its crate's `src/darktable.rs`; the default refuses with `NoDecoder`. It refuses:

- a version it has no decoder for (`Version`);
- bytes of another size than the version's (`Size`);
- a value whose processing is not ported or that the operation's tool fixes at another value (`NotPorted`, naming what).

Built for exposure, temperature, channelmixerrgb and rgbcurve, whose sidecar entries the golden harness reads through them. Planned: the other operations' decoders, and the import of darktable's edits, which reads darktable's sidecars through them and leaves a refused module out with the reason.

**Geometry** (decision 16): an operation that moves pixels returns a `Geometry` from `Operation::geometry`, darktable's region and point maps as pure CPU functions:

- `extent`, `input_region`, `tile_region` (decision 25), `forward` and `backward`;
- `whole_pixels`, whether it is a turn or a mirror;
- `makes_any_region(input)`, with no default: whether it makes any region of its output, the whole output among them, from its bounds alone.

A warp that clamps its positions to its bounds and mirrors its taps at them does, rotate and perspective's. Crop's window, a translation with no pass, and orientation's turn, whose output is exactly what it reads, do not. An export at a size makes the whole stage before its resample where every geometry before the resample does or is of whole pixels. So the whole-image passes there cover the stage they are laid out as (decision 153; `docs/engine.md`, Size and resampling).

**A text parameter's choices** (decisions 165 and 171, built), in `src/text_choices.rs`; the text kind is decision 169's ([Parameters](#parameters)):

- `Operation::text_choices(param, params, image, typed) -> Result<Option<TextChoices>, Unavailable>`, `Ok(None)` by default, gives the values the parameter's tool can offer: `matches` for the photo first, then `all`, each `TextChoice { value, group, label, details }`, the details a tooltip's lines by id. With `typed`, `all` holds the typed name's matches. `Err` says why the operation cannot list them.
- `Operation::text_chosen(param, params, image)`, none by default, gives the follow writes for the value `params` hold, as parameters. The session turns each into the value of the control that owns it, through the tool's binding (decision 29), and writes them in the same change.
- Lens correction's crate answers both for `camera` and `lens` from lensfun's database, which `apertrust-tools` cannot reach (`lensfun/choices.rs`), held to lensfun's own lookups by `tools/lensfun-dump/`'s `choices` command. A client asks for the lists with `Command::TextChoices`, only when it shows them, since they come to about 100 KB ([session-protocol.md](session-protocol.md#commands), [lens-lensfun.md](ports/lens-lensfun.md#tool-binding-notes)).

### Parameters

Parameters cross the interface as data (decision 21): names mapped to numbers, whole numbers, choices, booleans or text, checked against the schema.

- A darktable port uses darktable's field names and ranges, an array's elements with an `_<index>` suffix, and darktable's scene-referred defaults where they differ from its introspection defaults.
- A value set from the CLI, a script, MCP or the session protocol is rejected when out of range; one loaded from a saved edit is clamped with a warning, so a photo always opens.
- Each built-in operation converts the values into its own typed settings.

**Text** (decision 169, built): `Kind::Text { default, max_bytes }`, its value `Value::Text(String)`, for darktable's `char[N]` fields, lens correction's `camera` and `lens` first, each at most 127 bytes.

- **The check** (`apertrust_plugin::text`, `crates/plugin/src/params/text.rs`): at most `max_bytes` bytes of UTF-8 and no control character (`char::is_control`); the empty text is a value; nothing is trimmed or normalised, and values compare byte for byte.
- **Refused or cut:** from a caller, a text too long is refused (`ParamError::TooLong`) and one with a control character too (`ParamError::Invalid`). From a saved edit, a text too long is cut at the last character boundary within `max_bytes` (`Param::clamp`, through `text::cut`), with a warning, and one with a control character is left out.
- **As text:** `Param::parse` and `Param::text` take and give it as it is. The sidecar holds it as an attribute's text, escaped by the XMP layer.
- **On the CPU alone:** `prepare` reads `ParamValues::text(name)` and writes only numbers for the kernels. The CLI's drag and reference matching pass text parameters by.
- **Not `Copy`:** `Value` and `apertrust_tools::Setting` are `Clone`. `ParamValues::get` returns a clone, `iter` yields references, and `Param::check` and `Param::text` take a reference.
- **A tool binds it** through a text control (built): `ControlKind::Text { default, max_bytes }` and `ControlValue::Text`, checked, cut and read as the parameter is, mapped in one row of the tool's mapping table as it is (`Map::Same`) to a text parameter of the same `max_bytes`, which the tools' check holds. Lens Correction's camera and lens are drawn by lens list rows (`Row::LensList`, [gui.md](gui.md#lens-list-rows)), their choices from `Operation::text_choices`.
- **A darktable decoder** reads a `char[N]` up to its first NUL as UTF-8 and cuts it to `max_bytes`; bytes that are not UTF-8 refuse the entry (`NotPorted`, naming the field).
- **An addition:** a text parameter or control raises no version. A build without it opens an edit holding it for viewing only (decision 43).

### Passes

Three kinds of pass:

- **per-pixel,** which the engine can fuse unless it binds scratch (decision 13);
- **spatial** (`PassKind::Spatial`), with its radius, informational; its operation's reach is planned to decide regions (below);
- **whole-image** (`PassKind::Reduction`, its rename to `WholeImage` planned; decision 15): passes that compute a result from the whole image at the pipe's scale.
  - The image is its stage at that scale, as `ImageContext::whole_image` gives it (`ImageDesc::scaled_extent`).
  - The result goes into the operation's scratch buffers, which its later passes read with no readback, whatever its size.
  - Highlight Reconstruction's statistic writes partial results per workgroup, then combines them; the tone equalizer's mask grid is another.

After demosaic, whole-image passes form runs: the passes that read the operation's input, then those that read only its scratch. Each run is one first round of an export's tiles, for an operation that says its input-reading passes write only what each tile owns (`Operation::tiles_whole_image_passes`). Each tile reads past its right and bottom edges by `Operation::first_round_overlap(params, image, input)`: a pixel by default, Tones' widest cell. Their uniforms hold only what they read, so their result's key, apart from the operation's other passes, ignores parameters only the later passes use (the band curve).

**A zoomed round area by area** (decision 99; [engine.md](engine.md#the-zoomed-view)). An operation that tiles its whole-image passes may say how far the results its later passes read at a place reach into its input, through `Operation::whole_image_reach(params, image)`, in pixels at the pipe's scale, all its whole-image passes together. `None`, the default, says they depend on the whole stage. Where it gives a reach, the zoomed detail's round runs in areas of the stage, the part its region reads first and the rest in the background, each told to `prepare` as `ImageContext::round_area`. Its whole-image passes then write the held results, the buffers its later passes bind, only within the area at their places in the whole stage's layout, lay their working scratch out as the area's window, and write every value bit for bit as over the whole stage. Three things must hold for that:

- each value reads only input within the reach;
- grids, lengths and branches come from the whole stage or the window, never from the area, so a grid's cells keep their places;
- each value is computed in an order fixed relative to its own place, never by a running sum or a recursion along a line.

A statistic of the whole image rules it out, since it is the export's only over the whole stage: such an operation answers `None`. So do running sums (bloom's, soften's and the tone equalizer's box means) and darktable's recursive Gaussian. The Colour Equalizer is the first, where every Gaussian is the short blur ([its port](ports/colorequal.md#neighbourhood-and-scale)).

**Frozen through a drag** (decision 176). The flag, the image context's `drag_freeze`, the planner's check, the engine's skip of a frozen pass and the session that sets `drag_freeze` are built. The colour equalizer is the first operation that marks passes ([its port](ports/colorequal.md#the-frozen-layout)). A whole-image pass may say `Pass::frozen_in_drag`: a slow slider drag upstream may keep its result from the gesture's first frozen step rather than run it again ([engine.md](engine.md#the-live-frame-in-bounded-submissions)).

- **What freezes:** what an operation computes from the whole image, such as a guided filter's means, covariances and coefficients and the blurs between them. The passes that make the per-pixel guide and apply the coefficients to it are not frozen, and rerun at each step. A guided filter that smooths the image itself, not a correction derived from it, never freezes its coefficients: its `b` carries the colour an upstream drag changes, as the colour equalizer's prefilter's would. An operation whose whole-image result is its output, as local laplacian's pyramid, freezes nothing. In every plan, the planner refuses a frozen pass after the operation's last `PassKind::Reduction`, which is not a whole-image pass, and one that binds the output, whose working buffer the next operations reuse (`PlanError::Frozen`).
- **The frozen layout:** where `ImageContext::drag_freeze` is true, `prepare` lays out its scratch so that every frozen result a later pass that is not frozen reads is in a buffer of its own. No pass that is not frozen writes that buffer or takes it as a free one. Its passes are the same as in the ordinary layout, in the same order with the same bytes; only their scratch bindings and the scratch sizes differ. The two layouts render the same frame bit for bit.
- **When:** an operation marks frozen passes only where its port measured that freezing pays. Its crate tests that both layouts have the same passes and bytes. The engine's GPU tests (`tests/drag_freeze.rs`) find every operation of `apertrust-operations` that marks a frozen pass at its defaults and run it at its defaults and its golden cases' settings: both layouts render the same frame, a frozen step over an unchanged input equals a full render, a frozen step runs only the passes not frozen, a frozen step after a change of colour upstream follows it, or lags only within its bound, against the exact render, and the exact render after it equals a fresh one. A new one lists its golden cases' settings and that bound there.

**The zoomed interim** (decision 99; [engine.md](engine.md#the-zoomed-view)). While a zoomed detail's round runs, the session first shows the detail with each due round's result taken from the fitted pipeline's, resampled. An operation opts in through `Scratch::interim`, one for each scratch buffer its passes after the whole-image ones bind:

- `Interim::Resample { width, height, channels }`: a grid of `f32` values over the whole-image stage, channels interleaved, which the engine resamples bilinearly to the detail's grid;
- `Interim::Copy`: a value that does not depend on the scale, as a statistic, which the engine copies;
- `Interim::None`, the default: the operation gives no interim, and the detail waits for its round.

A port declares it only where a resampled result stands for the exact one, as a guided filter's coefficients or a blurred mask do, and measures the interim's ΔE2000 against the exact frame into its spec, and a test holds it to that bound. A pyramid, as local laplacian's, declares none. The Colour Equalizer is the first ([its spec](ports/colorequal.md#the-zoomed-interim)).

A pass may also declare `Strips`, how it runs in row strips where its image is larger than the GPU binds at once. A statistic's strips keep whole workgroup rows, so it stays the whole image's (decision 14). A pass that declares `bands` takes its rows from the pass header with its images bound whole. So a live render may cut it into row strips where it passes the chunk bound, as demosaic's passes and the downscale are (decision 112).

### Readouts

Readouts (decision 19), apart from the passes, are what an operation measures of the photo for its tool's panel, as darktable's GUI does from its preview pipe:

- The manifest lists them (`Manifest::readouts`), each a `ReadoutDecl { id, places }`.
- `prepare` returns, beside its passes, a `ReadoutPass` for each: one pass of its kernel binding what its passes bind and a counts buffer (`Resource::Readout`), writing nothing else, its uniforms only what it reads.
- `Operation::readout(id, words)` decodes the counts on the CPU into plain data (`ReadoutValue`, a `Histogram` first).
- The engine dispatches it in the viewport alone, only while a client asks and its key has changed, and reads it back as the scopes are read; no export, tile, fusion or derivative ever sees it. The tone equalizer's `mask_histogram` comes first, then AgX's `input_histogram` and Sigmoid's `sigmoid_input_histogram`, what each curve reads. Both are counted by the shared `count_input_histogram` in `crates/plugin/slang/input_histogram.slang` ([engine.md](engine.md#readouts)).
- **A readout that takes places** (decision 139; built):
  - The manifest lists it with the most places one pass reads (`ReadoutDecl { id, places }`, 0 for a whole-image readout).
  - Its pass also binds `Resource::ReadoutPlaces`, each place a box in the operation's input pixels the engine writes, a point the pixel it falls in, its bytes in the readout's key.
  - Its decode gives `ReadoutValue::Places`, each place's `PlaceStats { mean }` in its unit.
  - A reading Adjust photo mode asks for it at its places. The tone equalizer's `mask_at`, the zone at the pointer and at a fixed point, is the first, its kernel's places the block of `crates/plugin/slang/readout.slang`.

### Notes

Decision 171. A note says something about a render that is made; a refusal (`PrepareError`) is for one that cannot be made. The interface, the plan, Lens correction's notes, the session's report with the tool's state, an export's and the clients' are built.

- **`prepare` returns them** in `Prepared::notes`, each a `Note { id, kind, text }` (`src/note.rs`). The manifest lists every id it can give (`Manifest::notes`), empty for most operations.
- **`Operation::can_note(params)`** says whether `prepare` with these parameters can give a note, by default whether the manifest lists any. The session's values report plans the edit for its notes only up to an instance that can give one. Lens correction answers true for the Lensfun method alone.
- **The kinds** (`NoteKind`): `NotApplied`, what the parameters ask is left out since the photo lacks what it needs; `Unavailable`, left out since the install lacks it; `Warning`, applied as asked but maybe not what the person wants.
- **A note depends on the parameters and the photo alone.** It reads neither the input's description nor the image context's fields the planner sets for one plan: the pipe's kind, its scale, the output region, the window or the photo mode. So a viewport, a tile and an export give the same notes. It changes no pixel.
- **The plan keeps them** in each operation's `PlannedOperation::notes` (or, for an instance the plan leaves out as having nothing to do, as the Lensfun method that copies its input, in `Plan::left_out_notes`), and `Plan::notes()` gives each instance's once, with its operation and instance, however many tiles prepare it.
- **The session reports them** with the tool's state (`ToolState::notes`), turning on the tool's warning of the same id, and with an export's result for each photo. The CLI prints each as a warning and MCP results carry it ([engine.md](engine.md#limits-and-errors)).
- **`text`** is the operation's own words, in English, for the log, the CLI and MCP. The app words a note from its locales, by its id.
- Lens correction's Lensfun method is the first: `database_unavailable` (kind `Unavailable`), `camera_not_detected`, `camera_not_found`, `lens_not_detected` and `lens_not_found`, each rendering without the Lensfun corrections, and `shading_overcorrected` (`crates/op/lens/src/lensfun/notes.rs`, [lens-lensfun.md](ports/lens-lensfun.md#tool-binding-notes)).

### Statistics of the raw

Decision 87. An operation that needs the raw's histogram, exposure's automatic mode, says so with `Operation::reads_raw_histogram(params)`, `false` by default. The engine then counts it on the GPU once per photo and hands it to every later `prepare` as `ImageContext::raw_histogram`. This is a `RawHistogram` with darktable's percentile search, its conversion to EV and the exposure that puts a percentile at a target ([engine.md](engine.md#the-raws-histogram)). Without it, on an image that is not a raw or before it is counted, the operation renders as it can: exposure as manual mode.

`Operation::computed(id, params, image, input)`, `None` by default, gives a number its setup computes for its tool's panel by id, the one `prepare` applies: exposure's `computed_exposure`, and Lens correction's `corrections_done`, the option of `modify_flags` whose bits it applies (decision 171). A tool shows it as a computed value (`Row::Computed`), and the session reports it with the tool's state. A `Compute` end item can read it too (`ComputeEnd::computed`): the session works it out for the edit as it stands and passes it to the tool's `apply`, as Lens correction's `lensfun_autoscale` reaches Scale's automatic scale. A line of fields' list can read it too (`FieldList::reads`), as Lens correction's `lensfun_min_focal`, `lensfun_max_focal` and `lensfun_min_aperture` reach the lists of its focal length, aperture and distance. It is not a readout (above): nothing is counted for it.

### The reach

Decision 13.

- **Built:** the manifest's `radius`, a fixed neighbourhood at full resolution of the passes a tile runs, 0 for a per-pixel operation (demosaic's 12, highlights' 1). Whole-image passes are left out, since they cover the whole image in rounds of their own: soften's and the colour equalizer's blurs are whole-image passes, so their radius is 0. A tile's region grows by the sum of its operations' radii ([engine.md](engine.md#regions), What is built). A pass's `PassKind::Spatial` radius is its own, informational.
- **Built, the whole-image reach:** `Operation::whole_image_reach(params, image)`, how far the whole-image results a later pass reads at a place reach into the input, or `None` where they depend on the whole stage. It is apart from `reach`, which leaves the whole-image passes out, and serves only the zoomed view's round area by area ([Passes](#passes)).
- **Planned:** `Operation::reach(params, image)`, the pixels beyond its output region at the pipe's scale that an operation's output reads, all its passes but its whole-image ones together, as darktable's `tiling_callback` overlap. By default it is the manifest's fixed radius times the scale; non-local means' comes from its patch size, search radius, scattering and the scale, so the [Denoise port](ports/denoiseprofile.md) needs it. The planner is to call it before `prepare` as it works regions backwards, and each `prepare` to be told its output region, seeing its input region through `ImageDesc`'s extent and origin (decision 16).

### What an operation declares for speed

Each of these is off by default, `whole_image_reach` among them, but for the two whose default is a size: `first_round_overlap`, one pixel, and the planned `reach`, the manifest's radius times the scale. An operation declares one only where its kernel holds what the declaration promises. The engine then runs it in less time or memory, and the exact frame and the export stay the same. The section each row links to says exactly what must hold.

| Declaration | What the engine may then do | Declared by | Decision |
| --- | --- | --- | --- |
| `Pass::strips` | Run a pass in row strips where its image is larger than the GPU binds at once, so a large photo renders at all ([Passes](#passes)) | `highlights`, `rawprepare`, `temperature` | 14 |
| `Pass::bands` | Cut a pass whose images are bound whole into bands of its rows, so a live render's submissions stay short ([Passes](#passes)) | `demosaic` | 112 |
| `Operation::tiles_whole_image_passes`, with `first_round_overlap` | Run an export's whole-image passes in a first round of tiles, not over the whole image at once ([Passes](#passes)) | `bloom`, `colorequal`, `hazeremoval`, `soften`, `toneequal`, `tones` (its overlap its widest cell) | 15 |
| `Operation::whole_image_covers_window` | Compute the whole-image passes over only the window a geometry after them asks for, as darktable's export does | `hazeremoval`, `toneequal` | 16 |
| `Geometry::whole_pixels` | Resample an export at a size on either side of a quarter turn or a mirror | `flip` | 16 |
| `Pass::frozen_in_drag` | Keep a whole-image pass's result through a slow slider drag upstream, not run it again at each step ([Passes](#passes)) | `colorequal` | 176 |
| `Scratch::interim` | Show a zoomed change at once, from the fitted pipeline's results resampled, while the detail's round runs ([Passes](#passes), The zoomed interim) | `colorequal` | 99 |
| `Operation::whole_image_reach` | Run a zoomed round area by area, the part the detail reads first for the exact frame and the rest in the background, not the whole stage at once ([Passes](#passes)) | `colorequal`, where every Gaussian is the short blur | 99 |
| `Operation::reach` (planned) | Size a tile's or a region's margin from the parameters, not a fixed radius ([The reach](#the-reach)) | none yet; `denoiseprofile`'s non-local means first | 13 |

`frozen_in_drag` is declared only where the operation's port measured that freezing pays, and `interim` only where a resampled result stands for the exact one. The others follow from what the kernel reads and writes.

### Slots

Decision 22. A slot is the stage whose data the operation reads (raw, camera RGB, working space, display or output), then its order number (exposure is camera RGB 21; AgX working space 45.5; both darktable's).

- Demosaic and the tone mapper are operations within a stage, not anchors of their own.
- An operation keeps darktable's v5.0 number where it keeps darktable's place. Otherwise it takes a number between its new neighbours in that list, its spec saying why. So does one whose darktable number disagrees with its list position, as lut3d's 36, listed after filmic rgb (46.0), does. The first pass keeps darktable's place for every operation.
- No two operations share a slot, and the numbers rise with the stages. `crates/operations/tests/order.rs` holds the two rules, and every built-in operation to [crates/operations/order.md](../crates/operations/order.md).

### The image context

Decision 21. The image context carries:

- the developed image's size and the processing scale, so spatial operations scale their radii as darktable does with `roi->scale`;
- for a raw, the camera's metadata: sensor size, CFA, black levels, white point, as-shot white balance, D65 matrix, crop, exposure bias and a DNG's linear response limit (highlights' default threshold);
- the camera's identity as darktable's (decision 24): `make`, `model` (the main name, an alias resolved), `alias` (the name the file's camera has) and `iso`, each in darktable's spelling (decision 27), by which denoise finds its noise profile;
- the camera's white balance presets from darktable's `wb_presets.json`, `white_balance_presets`, in the file's order, which temperature's defaults and the White Balance tool read (decision 27);
- what White Balance applied, `applied_white_balance` (decisions 21 and 27):
  - It holds its coefficients, the D65 ones, the late correction, Camera reference and whether it ran, darktable's `pipe->wb` (darktable's master at the commit decision 27 names).
  - It is for `prepare`, and for the tools' pure functions on the context the session hands them, Colour Calibration's lights.
  - The planner asks every instance (`Operation::applied_white_balance`, which `temperature` answers from its parameters as `_wb_from_params` does) before any `prepare`, a detail's raw stage included, and hands the answer to every operation, past colorin too.
  - Where none answers: neutral for a photo's plan, and the whole plan's answer for a part of it planned after temperature, an export's tile or a detail's round.
  - colorin and highlight reconstruction complete the late correction from it, D65 over the applied coefficients, only where it ran;
- for the tools alone, where Colour Calibration takes the light it adapts from, `cat_source` (decision 27):
  - It is none, a light of its own or White Balance's, darktable's `_cat_source`, which White Balance's handed-over state reads.
  - The session asks every instance (`Operation::cat_source`, which `channelmixerrgb` answers from its parameters as `_cat_proxy_source` does) and puts the most of the answers in the context it hands the tools, a plan's context keeping none;
- the lens corrections the raw carries, `lens_correction`, as darktable's `exif_correction_type` and `exif_correction_data` hold them (decision 25);
- what darktable's Lensfun method reads of the EXIF, `exif_lens` (`ExifLens`): the maker and model as written, rawler's lens name with darktable's renamings, the aperture and the focus distance, the focal length and the crop factor being the context's own (decision 165);
- whether the camera applied its own shading compensation, `shading_compensation`, which Lensfun's warning reads (decision 166);
- a DNG's baseline exposure, `baseline_exposure`, in EV: its BaselineExposure and BaselineExposureOffset added and clamped to ±10, as darktable 5.8.0 reads them, 0 where it records neither, which Exposure's default adds ([ports/exposure.md](ports/exposure.md#a-dngs-baseline-exposure-_check_baseline_exposure));
- a DNG's default user crop, `user_crop`, its DefaultUserCrop after darktable's checks, top, left, bottom and right as fractions of the image, `None` where it has none, from which crop's defaults start (decision 24);
- for an operation that reads it, the raw's histogram (`raw_histogram`, decision 87), counted by the engine, not the decoder;
- planned, whether the raw has a clipped photosite at the photo's defaults, `clipped`, `None` until the engine has counted it, which Highlight Reconstruction's default on state reads (decision 174; [engine.md](engine.md#clipped-photosites));
- planned (decision 111):
  - what the image is, `kind` (`Raw`, `Ldr` or `Hdr`, darktable's flags, the camera's metadata present exactly for a raw);
  - for an image that is not a raw, its file's own colour description, `profile` (its ICC profile, cICP, EXIF colour space or own matrix), from which colorin's `defaults` chooses its input profile as darktable's `reload_defaults` does;
- in the viewport's plans alone, the Adjust photo mode on, `photo_mode`, its operation and its view, a word of that operation's `photo_mode_views`:
  - The operation's `prepare` and geometry read it through `photo_mode_view(id)` and give it the meaning they declare, as rotate and perspective's margins full under `uncropped`.
  - It is `None` in every export, thumbnail, still and golden case and with no Adjust photo mode on (decision 124);
- in the viewport's plans alone, the View on, `view`, its operation and its word, one of that operation's `views`:
  - The operation's `prepare` reads it through `view_of(id)`, as the tone equalizer's `main` writes its mask in grey under `zones`.
  - The planner leaves out the operations after it but those that move pixels for a view shown alone (`ViewDef::alone`), and keeps them for colour balance's ranges.
  - It is `None` in every export, thumbnail, still and golden case and with no view on (decision 107);
- in the live frame's plans alone, `marks_gamut`, for colorout's `prepare`: its fourth channel then marks the colours outside the output profile's gamut, 1 or 0, for the Viewer's out of gamut overlay, the colour unchanged; `false` in every export, thumbnail, still and golden case, whose alpha passes through ([colorout's port](ports/colorout.md#per-pixel-process));
- the pipe's output profile as matrices to and from XYZ D50 (`output_profile`, decision 26). colorout reports it through `Operation::output_profile(params)`, and the planner collects it before any `prepare`; `None`, without colorout, means the working profile. It is the edit's in the viewport and an export's chosen one in that export, read by filmic rgb's v6 and v7 and AgX's "export profile", never by `defaults` or a binding.
- `defer_setup`, true in every plan the engine thread builds, the live viewport's, its tiles', the zoomed detail's and its rounds', the live photo's rendered thumbnail's and the values report's plan of the notes: `prepare` then defers setup work that may take long to a job and reports it in `Prepared::deferred` (decision 179; [The interface](#the-interface)). It is false, its default, in an export's plans, the golden harness's, the CLI's own renders and the tests', which wait for the work;
- `drag_freeze`, true only in the viewport plan of a slow drag that freezes, which the session and `preview --change` set: `prepare` then lays out its scratch so that the results of its passes marked `frozen_in_drag` survive the passes that rerun (decision 176, [Passes](#passes)). It is false in every other plan, an export, a detail, a still, a thumbnail and a golden case among them;
- for `prepare` before a geometry that keeps part of its stage, as crop's window, `window`: the region of that stage at the pipe's scale the untiled whole output needs. The whole-image passes of an operation that says so, `Operation::whole_image_covers_window`, cover it in place of the stage, haze removal's and the tone equalizer's (decision 16).

The pipe's input profile is not in the image context, since no `prepare` reads it: colorin reports it through `Operation::input_profile(params, image)`, its `type`'s RGB to XYZ D50. The session hands it to a tool's pick with its reading (`Reading::input_profile`, decision 26).

#### The camera's names

The camera's identification comes from rawler's camera definitions (decision 23). The image context carries it as darktable's names mean it (decision 24):

- `make`;
- `model`, the main camera's name, an alias resolved from rawler's own embedded camera files;
- `alias`, the name the file's camera has;
- `iso`, darktable's `exif_iso`, read from rawler's EXIF by darktable's rule. Maker-note ISOs wait for a maker-note reader.

Where darktable spells a camera differently from rawler (Nikon's `Z 6_2` for rawler's `Z 6 2`, `OM System` for `OM Digital Solutions`, Fujifilm's `GFX100S`), `apertrust-raw` writes darktable's spelling into all three names from a short hand-written list. Tests hold the list to rawler's cameras and darktable's data. So every consumer of darktable's data looks a camera up by `alias`, then `model` (decision 27).

`defaults(image)` uses the context for defaults that come from the file, as darktable's `reload_defaults` does.

### Images, bindings and scratch

Decision 21. `prepare` receives the image it gets and returns the one it produces, so rawprepare can crop and demosaic can turn a mosaic into RGBA. Its description carries what earlier operations did that later ones read, as darktable's buffer descriptor:

- the processed maximum;
- the white balance applied;
- rawprepare's black, its four levels averaged and rounded, and white point (`raw_black`, `raw_white`, decision 87).

Each pass lists exactly what it binds, by convention:

- input 0 and output 1;
- uniforms 2;
- tables 3 to 7;
- scratch buffers 10 up.

An operation's passes share the scratch buffers it asks for, sized in bytes. A pass in row strips binds a window of its input and output, whose starts the 48-byte pass header carries as `input_base` and `output_base`; scratch buffers stay whole (decision 14).

### What an operation does not own

Shared colour maths is in `apertrust-color`, with the numerical helpers ports share, darktable's curve interpolation and box mean among them, each moved there once its second port is scheduled (decision 65). The engine owns the kernels that belong to no operation (downscaling, the resample, the display transform, export packing) and, from Phase 2, the fused kernels it builds from operations' per-pixel functions.

### Loading

1. **Built-in operations are compile-time plugins:** each is its own crate, and `apertrust-operations` lists them explicitly. The engine depends only on `apertrust-plugin`; the binaries hand it the list. Modular, type-safe, with no loading at run time.
2. **Third-party plugins come later as declarative packages:** manifest, schema and WGSL kernels as data, with any CPU-side logic (lookup tables, statistics for Auto) as a sandboxed WebAssembly component, and a tool definition that binds the package's parameters. Portable across platforms and safe to install.
   Built-in kernels write their workgroup memory before reading it, kept by review and the tests, not by a check, and the engine does not zero it (decision 80). A third-party kernel is reviewed by no one here, so whether the engine zeroes its workgroup memory is decided with third-party loading.
3. **No native shared-library plugins:** Rust has no stable ABI, packaging would be per platform, and a faulty plugin could crash the app.

### Rules the engine enforces for every plugin

- A plugin declares its slot; it cannot reorder the pipeline. A slot another operation has, or a number out of step with its stage, will be refused at load (decision 22).
- Kernels keep data on the GPU. Only a readout's counts, a few kilobytes, are read back, by the session, never between operations (decision 19). The one exception is the raw's histogram, 256 KiB, which the engine counts and reads back once per photo before `prepare`, for an operation that asks (`Operation::reads_raw_histogram`, decision 87); every other intermediate result stays on the GPU.
- Kernels never write a local at a run-time index, which FXC fails or may fail to compile. The engine's naga test checks every built-in kernel, and a plugin's are to be checked at load, with the plugin loader (decision 10).
- Schema versions and migrations are mandatory, so old edits keep their look. A schema version rises for a removal or a change, never for an addition, which an older build finds in an edit and opens for viewing only (decision 43; [Edits in another user data folder](settings.md#edits-in-another-user-data-folder)).
- Only differentiable plugins take part in reference matching and other optimisation features.
- One owning tool per parameter holds across plugins: a tool that owns a parameter another tool owns, or one that does not exist, is reported as failed and left out (decision 28).

### darktable's role

Reference source and reference output only, with no loading of compiled darktable modules and no compatibility bridge. Each port follows the same workflow:

1. Extract parameters, maths and edge cases from darktable's source into a short spec, noting where Apertrust deliberately differs.
2. Write the operation's Slang source and setup from the spec.
3. Compare against `darktable-cli` renders in the golden-image harness.
4. Record provenance in the manifest, for traceability when darktable changes a module upstream and for GPL attribution.
