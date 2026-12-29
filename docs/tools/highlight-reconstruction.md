# Highlight Reconstruction

## In short

The Highlight Reconstruction is the tool `highlight_reconstruction`, version 1. It is darktable's highlight reconstruction in the first pass (decision 2). The person uses it to keep clipped highlights from turning magenta and to try to recover their colour, when the brightest areas look flat or tinted. The tool works on the background only, as the whole raw stage does, and has no Auto. It is on by default, so its table has off rows (decision 115). Planned: off by default on a raw with no clipped photosite, its photo's default (decision 174).

### The page

- **No tabs, sections or presets:** every control is in darktable's `gui_init` order under darktable's labels, each shown for the methods darktable shows it for (decision 29). darktable's `highlights.c` has no presets.
- **The tab** is the Complete workspace's Raw, after Raw Black/White Point and before Demosaic, in processing order (decision 38; [README.md](README.md), Raw).
- **No first step.** The tool drives `highlights` (raw 4, [../ports/highlights.md](../ports/highlights.md)), which every raw runs, with inpaint opposed its one method ported. So it adds no operation, and at its defaults it sets nothing and leaves the plan as it was.
- **A change runs demosaic again,** as every raw-stage control does (decision 12; [../engine.md](../engine.md), Where the viewport's scale applies).
- **On a photo that is not a colour raw,** every control is unavailable, drawn disabled.

### The controls

The tool owns every parameter of the operation: the method and the clipping threshold. Only those two controls are built. The others are darktable's page too and follow its methods, but their methods are not ported, so they own no parameter yet and take only darktable's default (`Control::unported`). Ids are the labels' words in snake_case (decision 136).

| Control id | Range or options | Default | Parameter owned |
| --- | --- | --- | --- |
| `method` | Inpaint opposed (`inpaint_opposed`); not ported: Reconstruct in LCh, Clip highlights, Segmentation based, Guided laplacians | Inpaint opposed | `mode` |
| `clipping_threshold` | 0 to 2, three decimals, step 0.01 | the photo's: the lower of 1 and its linear response limit | `clip` |
| `combine`, `candidating`, `rebuild`, `strength` | not ported, shown for Segmentation based | darktable's | none yet |
| `noise_level`, `iterations`, `inpaint_flat_colour`, `diameter_of_reconstruction` | not ported, shown for Guided laplacians (Noise level also for Segmentation based with Rebuild on) | darktable's | none yet |

- A script sends `SetControl { tool: "highlight_reconstruction", control: "clipping_threshold", value: 0.95 }`, and `apertrust-cli edit --set highlight_reconstruction.clipping_threshold=0.95` does the same. `--param highlights.clip=0.95` is refused, since the tool owns it.
- **Clipping threshold** is where clipping starts, as a fraction of each colour's white point. Inpaint opposed counts a photosite as clipped at 0.987 of it, times its colour's white balance coefficient.

### Rules a change keeps

- **Only Clipping threshold can move.** The method takes only inpaint opposed, and the other controls only their defaults. Row K0 and the unit tests hold this.
- **Its default is the operation's for the photo** (rule 4, decision 21): darktable's `reload_defaults`. The tool restates it from the image context, and tests hold the two together. The binding sets `clip` only while the control is off it.
- **At its defaults the tool sets nothing,** and the plan, instances, cache keys and frames are those of no edit (K0).
- **One owner per parameter** (decisions 4, 28 and 29). The other methods' parameters come with their methods (decision 51), and this tool owns them then.
- **A method not ported is drawn disabled** and refused as a value (rule 8 of [README.md](README.md)).
- **Off is the default pipeline without the operations** (decision 115). Turned off and on again, the tool renders as before. Reset while off renders as no edit, the tool on.
- **The tool's threshold matches darktable's.** Row K3 holds the default, the parameters and the clipping levels to darktable's, bit for bit.

### Built and planned

- **Built:** the tool, Method and Clipping threshold, its binding, its invariant rows K0 to K3 and the off rows, and its panel.
- **Planned:**
  - the method's list per sensor, through `ProcessingTool::options` (decision 30);
  - the other methods and their controls, with their ports (decision 51);
  - the showmask buttons, as `View` end items (decision 107), once the renderer draws their quad;
  - clip highlights alone on an image that is not a raw, with the tool's RGB pass (decision 111).
  - off by default on a raw with no clipped photosite, with no history step, and the reason in its header's tooltip (decision 174), not in 0.1.

  All are in [Gaps](#gaps).

### Where the code and tests are

- `crates/tools/src/processing/highlight_reconstruction.rs`: the definition and the binding, in `TOOLS` after Raw Black/White Point. Its test `its_sliders_are_darktable_s` is in `crates/tools/src/processing/highlight_reconstruction/tests.rs`.
- `crates/tools/tests/highlight_reconstruction.rs`: every invariant row, as the tests `k0_…` to `k3_…` and `off_…`.
- The operation: `crates/op/highlights`, specified in [../ports/highlights.md](../ports/highlights.md).
- The app draws the panel from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test highlight_reconstruction` runs the rows. The small raw's rows and K3's values run on CI's software GPUs too. The corpus rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- `apertrust-golden raw-run` holds the raw stage to darktable's render with the parameters an edit renders: 29 of 33 mosaics pass, the other four failing for their decoders or camera matrix.
- `apertrust-golden pipeline --off highlight_reconstruction` checks the tool off against darktable-cli ([Off (decision 115)](#off-decision-115)).

## Details

### Status

Tool `highlight_reconstruction`, version 1. It works on the background only, as the whole raw stage does, and has no Auto.

Its header's tooltip says what it is for (`tool-highlight_reconstruction-description`, [gui.md](../gui.md#the-headers-tooltip)): "Keeps clipped highlights from turning magenta and tries to recover their colour. Reach for it when the brightest areas look flat or tinted."

It is darktable's highlight reconstruction in the first pass (decision 2). darktable's page has no tabs, sections or presets of its own. Every control is in `gui_init`'s order under darktable's labels, each shown for the methods darktable shows it for (decision 29). Its tab is the Complete workspace's Raw, after Raw Black/White Point and before Demosaic, in processing order (decision 38; [README.md](README.md), Raw).

It drives one operation, `highlights` (raw 4, [../ports/highlights.md](../ports/highlights.md)), which every raw runs, with inpaint opposed its one method ported. So it adds no operation: it has no first step, and at its defaults it sets nothing and leaves the plan as it was. It owns every parameter of the operation, the method and the clipping threshold. A change runs demosaic again, as every raw-stage control does (decision 12; [../engine.md](../engine.md), Where the viewport's scale applies).

**Status:** built, in `crates/tools/src/processing/highlight_reconstruction.rs`, in `TOOLS` after Raw Black/White Point. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions) in the Complete workspace's Raw tab (decision 38).

- Its rows are tests in `crates/tools/tests/highlight_reconstruction.rs`; [Results](#results) gives what they measured.
- Every row is exact or darktable's own match, so none has a proposed tolerance.
- The [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

### Controls

Each control is darktable's parameter as its slider shows it ([Sliders against darktable](#sliders-against-darktable)):

- darktable's hard range is the control's, in the units shown: a percentage is the parameter times 100 where darktable's `"%"` format multiplies a factor whose hard maximum is within ±10.
- There is no soft range, as darktable sets none.
- The digits are darktable's, and the step is what `dt_bauhaus_slider_get_step` gives over the range.

Control and option ids are the labels' words in snake_case (decision 136); the Parameter column gives the `highlights` parameter each binds. The method takes only inpaint opposed, the operation's default, and sets nothing; the table binding its options to the operation's choices comes with `ProcessingTool::options` ([Gaps](#gaps)).

| Control | Parameter | Range or options | Step | Default | Shows |
| --- | --- | --- | --- | --- | --- |
| Method (`method`) | `mode` | Inpaint opposed (`inpaint_opposed`); Reconstruct in LCh (`reconstruct_in_lch`), Clip highlights (`clip_highlights`), Segmentation based (`segmentation_based`), Guided laplacians (`guided_laplacians`), not ported | none | Inpaint opposed | Always |
| Clipping threshold (`clipping_threshold`) | `clip` | 0 to 2, three decimals | 0.01 | The photo's: the lower of 1 and its linear response limit | Always |
| Combine (`combine`) | none yet | 0 to 8, no decimals; not ported | 0.1 | 2 | Segmentation based |
| Candidating (`candidating`) | none yet | 0 % to 100 %, no decimals; not ported | 1 % | 40 % | Segmentation based |
| Rebuild (`rebuild`) | none yet | Off, Generic, Flat generic, Small segments, Large segments, Flat small segments, Flat large segments; not ported | none | Off | Segmentation based |
| Strength (`strength`) | none yet | 0 % to 100 %, no decimals; not ported | 1 % | 0 % | Segmentation based, Rebuild not off |
| Noise level (`noise_level`) | none yet | 0 to 0.5, three decimals; not ported | 0.005 | 0 | Guided laplacians; segmentation based with Rebuild not off |
| Iterations (`iterations`) | none yet | 1 to 256, a whole number; not ported | 1 | 30 | Guided laplacians |
| Inpaint a flat colour (`inpaint_flat_colour`) | none yet | 0 % to 100 %, no decimals; not ported | 1 % | 0 % | Guided laplacians |
| Diameter of reconstruction (`diameter_of_reconstruction`) | none yet | 2 px to 4096 px, darktable's twelve (128 px and 256 px "slow", 512 px and 1024 px "very slow", 2048 px and 4096 px "insanely slow"); not ported | none | 128 px (slow) | Guided laplacians |

**Method** lists darktable's methods for a Bayer raw, as its `reload_defaults` builds the list: from inpaint opposed to guided laplacians in its enum's declaration order. Inpaint opposed is ported and the default; the others are drawn disabled and refused as values (rule 8 of [README.md](README.md)).

darktable's list depends on the sensor:

| Photo | darktable's methods |
| --- | --- |
| Bayer raw | All five |
| X-Trans raw | Inpaint opposed, reconstruct in LCh, clip highlights and segmentation based |
| Linear raw | Inpaint opposed and clip highlights |
| Not a raw, or a four-colour sensor's raw | Clip highlights alone, the default there too |

darktable's enum's last value, reconstruct colour, is listed for no sensor, so the tool lists it nowhere.

**For now** the tool lists darktable's Bayer list on every photo. So an X-Trans raw shows guided laplacians too, disabled as on a Bayer raw. Method stays enabled on a colour raw, as darktable's combobox is, though it has one option to choose, as Exposure's Mode does.

**Planned:** the tool lists each photo's own through `ProcessingTool::options` (decision 30: a choice lists the options darktable lists for the photo). Then:

- **each photo lists darktable's methods,** as in the table above;
- **Method defaults to clip highlights** where darktable's `reload_defaults` does, an image that is not a raw or a four-colour sensor's raw, and to inpaint opposed elsewhere;
- **a stored method the photo does not list** binds as darktable's `gui_changed` rewrites it:
  - clip highlights on an image that is not a raw or a four-colour sensor's raw;
  - inpaint opposed for guided laplacians on a raw that is not Bayer;
  - inpaint opposed for reconstruct in LCh or segmentation based on a linear raw;
- **Method is unavailable** where the photo lists one option only (decision 30).

`available` reads a raw with no colour filter array (`cfa: None`) as monochrome, which darktable shows "not applicable" for. A linear raw has none either, and lists two methods, so the image context must tell the two apart before the lists come.

**Clipping threshold** is where clipping starts, as a fraction of each colour's white point. Inpaint opposed counts a photosite as clipped at 0.987 of it, times its colour's white balance coefficient (`docs/ports/highlights.md`, Setup).

Its default is the operation's for the photo (rule 4, decision 21), darktable's `reload_defaults`: the lower of 1 and the raw's linear response limit, a DNG's LinearResponseLimit, 1 when the raw records none, at least 0. The tool cannot call the operation's `defaults`, so it restates it from the image context (`threshold`). Its unit tests hold the two together on limits below, at and above 1, below 0 and not finite, and K0 on every corpus raw. The binding sets `clip` only while the control is off it, as it is.

A script sends `SetControl { tool: "highlight_reconstruction", control: "clipping_threshold", value: 0.95 }`, and `apertrust-cli edit --set highlight_reconstruction.clipping_threshold=0.95` does the same. `--param highlights.clip=0.95` is refused, since the tool owns it.

**The other methods' controls**, segmentation based's and guided laplacians', are darktable's page too (rule 3). Their rows follow the method, and within segmentation based the rebuild mode, as darktable's `gui_changed` shows its widgets; Noise level has a row under each method that shows it.

Their methods are not ported, so these controls are not either (`Control::unported`). Each takes only darktable's default, a value refused otherwise, and their rows never show, since their methods cannot be chosen. The operation's schema holds only the method and the threshold, which inpaint opposed reads. The other parameters come with their methods (decision 51), and the tool owns them then.

**On a photo that is not a colour raw** every control is unavailable, drawn disabled.

- An image that is not a raw runs no raw stage until the tool's RGB pass comes with the images other than raws. The tool then lists clip highlights alone, as darktable's does (decision 111, planned).
- On a monochrome raw darktable shows a "not applicable" page in place of the controls (`reload_defaults`, `gui_init`), and the operation refuses it.

**Not shown:** darktable's showmask buttons beside Clipping threshold, Combine, Candidating and Strength. They show the clipped highlights or the segments in false colours and store nothing, and wait for the renderer's quad, a `View` end item of decision 107 ([Gaps](#gaps)).

**Presets:** darktable's `highlights.c` has none.

The words are darktable's labels and tooltips from its `en@truecase` catalogue, in British English ("colour", "favour"), a tooltip's lines joined into sentences, with a full stop. Ukrainian and Polish are from darktable's `uk.po` and `pl.po` at the tag, capitalised as the other tools' are.

#### Sliders against darktable

Audited against darktable's `src/iop/highlights.c`, its params and `gui_init` ([README.md](README.md), Sliders against darktable). It is also audited against darktable's panel as it draws it for a raw. There "method" is at "inpaint opposed" and "clipping threshold" at "1.000", the track at its middle, with the showmask button. darktable's side is in its parameters' units, with the factor its slider shows them by.

`its_sliders_are_darktable_s`, in `crates/tools/src/processing/highlight_reconstruction/tests.rs`, holds the definition to this table.

| Slider | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Clipping threshold | 0 to 2; none | as it is | 3 (`dt_bauhaus_slider_set_digits`) | 0.01 | No |
| Combine | 0 to 8; none | as it is | 0 (`dt_bauhaus_slider_set_digits`) | 0.1 | No |
| Candidating | 0 to 1; none | "%", × 100 (`dt_bauhaus_slider_set_format`) | 0 (`dt_bauhaus_slider_set_digits`) | 1 % | No |
| Strength | 0 to 1; none | "%", × 100 | 0 (`dt_bauhaus_slider_set_digits`) | 1 % | No |
| Noise level | 0 to 0.5; none | as it is | 3 (`dt_bauhaus_slider_from_params`) | 0.005 | No |
| Iterations | 1 to 256 (an `int`); none | as it is | 0 | 1 | No |
| Inpaint a flat colour | 0 to 1; none | "%", × 100 | 0 (`"%"` takes two of `dt_bauhaus_slider_from_params`' two) | 1 % | No |

The steps:

- **The threshold's** range, 2, is under 100, so darktable takes a hundredth of it, 0.02, to the power of ten below it, 0.01, as 0.02 lies less than half a decade above.
- **Combine's** 8 gives 0.08, so 0.1 from the power just above it, within a tenth of a decade. Its row shows no decimals, so a key moves it by at least 1, darktable's `min_visible`.
- **A percentage's** range of 1 shows as 100, so 1 %.
- **Noise level's** 0.5 gives 0.005, half a decade above 0.001, so 5 times it.

No slider differs.

### Main controls

None: the tool is always shown whole, Main controls first or not (decision 152; [README](README.md#the-rules), rule 16).

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), but the first step, since the tool adds no operation, and the layer row, since it works on the background only.

- Only Clipping threshold can move: the method takes only inpaint opposed and the other controls only their defaults, which K0 and the unit tests hold.
- No control's unit is Apertrust's: the threshold is darktable's parameter as it is, and K3 holds it to darktable's parameters.
- The tool acts on the raw stage, so every row renders from a mosaic: the small raw's, which clips in a corner, or a corpus raw's.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| K0 | None: every control at its default for the photo, written at it or kept there | | The tool's defaults against the operation's for the photo; `bind`; the plan's instances and cache keys; the frame, on one pipeline that the threshold one step off its default passes through first | Every default is the operation's; `bind` returns nothing; instances, keys and frames as with no edit | Exact | The small raw through the export and the viewport; every corpus raw (defaults, instances and keys) |
| K1 | Clipping threshold, moved and reset | From the photo's default: one step down and one up, down by 0.5, where far more photosites count as clipped, and up by 1, to 2, where none does; each reset by `ResetControl` and by the header's reset (`ResetTool`) | The plan's operations and cache keys; the frame | Each move changes the frame; each reset as K0 | Exact | The small raw through the export and the viewport; 90D through the viewport and the export |
| K2 | Order | Clipping threshold down 0.05 with Raw Black/White Point's White point down 100, either first; and the threshold set through a value 0.3 above first | Frame | The same whichever came first, and whatever the threshold held before | Exact | The small raw through the export; 90D through the viewport and the export |
| K3 | Clipping threshold, the darktable match | 0, 0.5, 0.9, 0.987, 1, 1.3 and 2, on a photo with no linear response limit and one whose limit is 0.9 | The default; the parameters the edit renders; the history entry `apertrust-golden raw-run` writes for them; the kernel's clipping levels through the operation's `prepare` | darktable's default, parameters and clipping levels, bit for bit (below) | Exact | The values, on the CPU; every corpus raw, for the default |

K3 must hold:

- **The default** is darktable's `reload_defaults` threshold, the lower of 1 and the limit, on those photos and on every corpus raw.
- **The edit** renders inpaint opposed, darktable's value 5, and the threshold bit for bit, at darktable's offsets in its highlights v4 entry.
- **Each colour's clipping level** is darktable's `_process_opposed` one, `0.987f × clip` times its coefficient, bit for bit.

K3 is how the tool matches darktable. `apertrust-golden raw-run` writes the parameters an edit renders into darktable's history and holds the raw stage to darktable's render with them: 29 of 33 mosaics pass, the other four failing for their decoders or camera matrix (`docs/ports/highlights.md`, Results). K3 holds the tool's threshold, at its default and moved, to give exactly darktable's parameters and clipping levels.

#### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `highlights` disabled in its history | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Panasonic DC-S5M2, `P1126458_mechanical.RW2` (`apertrust-golden pipeline --off highlight_reconstruction`) |

Results:

- Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`).
- Their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode.
- darktable's match off holds: mean 0.001, max 0.77, 0% over 2.3.
- Turning the tool off moves Apertrust's own render by mean 0.044, 0.69% over 2.3 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/highlight_reconstruction.rs`. The small raw's rows and K3's values run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| K0 | Holds, exactly (below) |
| K1 | Holds, exactly, on the small raw through the export and the viewport, and on the 90D through the viewport and the export. Every move changes the frame, each one step among them, and resets render as no edit |
| K2 | Holds, exactly, on the small raw and on the 90D through the viewport and the export |
| K3 | Holds, exactly, for every value on both photos (below) |

- **K0:** every default is the operation's, on synthetic contexts with limits below, at and above 1, below 0 and not finite, and on all 31 corpus raws the pipeline takes. `bind` sets nothing with every control written at its default or kept there. Frames are byte-identical to no edit on the small raw through the export and the viewport, each on one pipeline that a moved threshold passes through first. On all 31 corpus raws, the same instances and cache keys as no edit.
- **K3:** inpaint opposed and the threshold bit for bit in the edit's parameters and in darktable's highlights v4 entry, and darktable's clipping levels in the kernel's inputs. On all 31 corpus raws the default is 1, darktable's: none records a linear response limit below 1.

### In the panel

- **No tabs and no group labels:** Method and Clipping threshold, then, when their method is ported and chosen, its rows, in darktable's order.
- **Method** is a `Choice` list, inpaint opposed the one option live, the others drawn disabled.
- **Clipping threshold** shows three decimals, "1.000", in the language's number format; its track is plain over 0 to 2, filled from 0, as darktable's. A key steps by 0.01, Shift by 0.1, Alt by 0.001, the last decimal shown; a value is rounded to three decimals before it is sent.
- **On a photo that is not a colour raw** every row is drawn disabled.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **The showmask buttons** beside Clipping threshold, Combine, Candidating and Strength, to be named Show clipping, Show segments, Show candidates and Show added detail (decision 134). The renderer draws no quad of that kind yet, planned as `View` end items (decision 107). The false-colour views they toggle need the engine to render a mask. They store nothing, so no edit waits on them.
2. **The method's list per sensor,** planned through `ProcessingTool::options` (decision 30). darktable leaves guided laplacians out of an X-Trans raw's list. It lists two methods for a linear raw, and clip highlights alone for an image that is not a raw or a four-colour sensor's raw. Until the tool gives each photo its own list, it lists the Bayer list there too, every method but inpaint opposed disabled, as every method not ported is. What changes then is under [Controls](#controls):
   - each photo's list;
   - clip highlights as the default where darktable's is;
   - `gui_changed`'s rewrites for a stored method the photo does not list;
   - Method unavailable where one option is listed.

   The image context has to tell a linear raw from a monochrome one first.
3. **The other methods,** and their controls with them, wait for their ports (decision 51): reconstruct in LCh, clip highlights, segmentation based and guided laplacians.
4. **Off where nothing is clipped** (decision 174, planned, not in 0.1). darktable 5.8 switches the module off with a history item on a raw with a clean history when its first full-pipe render finds no clipped photosite (`a42d70c8bc`). The tool will be off by default on such a raw instead, with no history step and no edit entry:
   - The flag, `ImageContext::clipped`, comes from the raw and its as-shot data alone: a GPU pass over the full-resolution mosaic in the first render's submission, at the photo's default clipping threshold, cached by the raw's fingerprint ([../ports/highlights.md](../ports/highlights.md#deliberate-differences)). A change of White Balance never flips it, since its coefficient scales the level too.
   - It holds at the raw's own levels alone: while a control of Raw Black/White Point is off its photo's default, a lower white point able to clip photosites the pass did not count, the tool is on by its kind, with no reason, and off by default again once they are back.
   - `ProcessingTool::off_by_default` answers `nothing_clipped` there. The rocker is Off and the header's tooltip says "Nothing in this photo is clipped."
   - The person turns it on with the rocker or by moving one of its controls; its reset leaves it off.
   - Its rows: off by default renders byte for byte as the tool on at its defaults on each raw with nothing clipped, the flag agrees with a count of rawprepare's and temperature's output on the corpus, stays the same under a change of White Balance, and gives way to on while Raw Black/White Point is off its defaults.
5. **A drag's frame time.** A change restarts the viewport at the uploaded mosaic and runs highlight reconstruction's statistic and demosaic at full resolution, as Raw Black/White Point's do (`docs/tools/raw-black-white-point.md`, Gaps).

### Design choices

- **Tool id and control ids:** the labels' words in snake_case (decision 136); the operation is `highlights`, its `clip` set by the binding off its default, the method setting nothing until its table comes with `options` ([Gaps](#gaps)). The method's options take their labels' words; Rebuild's and the diameter's take darktable's descriptions as ids (`flat_generic`, `px_128`).
- **The method's options:** darktable's list for a Bayer raw, in its order, on every photo for now, until each photo lists darktable's own through `ProcessingTool::options` (decision 30; [Controls](#controls)). Reconstruct colour is left out, as darktable lists it for no sensor.
- **The other methods' controls:** controls not ported, at darktable's defaults, in rows following their method as `gui_changed` shows them, owning no parameter until their methods come, as the `tool-bindings` skill's rule 6 allows.
- **Noise level:** one control in two rows, one under each method that shows it, never shown at once, with the control's own words, as the `tool-bindings` skill's rule 3 and `docs/engine.md`'s tool layer allow. One row under a condition of both methods is something `Row::When` cannot say.
- **The default threshold:** the operation's for the photo, restated in the tool from the image context, as Raw Black/White Point restates its levels, with tests holding the restatement to the operation's own.
- **Method's availability:** enabled on a colour raw, as darktable's combobox is, though only inpaint opposed can be chosen, as Exposure's Mode.
- **A photo that is not a colour raw:** every control unavailable, drawn disabled, where darktable shows "not applicable" for a monochrome raw and a list of clip highlights alone for an image that is not a raw.
- **The showmask buttons:** left out until the renderer draws such a quad.
- **Order in `TOOLS`:** after Raw Black/White Point.
- **Words:** darktable's labels and tooltips from its `en@truecase` catalogue, a tooltip's lines joined, with British spelling ("colour", "favour", "power lines"); Ukrainian and Polish from its `uk.po` and `pl.po` at the tag, capitalised. The Polish draft corrects darktable's `pl.po` where it is wrong:
  - "wiąż się" to "wiąże się";
  - Combine's tooltip without its second sentence, about a mask button, which translates an older msgid;
  - the speed qualifiers `pl.po` drops on 256, 1024 and 2048 px restored, as on the other diameters;
  - "1024 pikseli" to "1024 piksele".
- **Row ids:** K, for the clipping it reconstructs.
- **The rows:** K0 to K3. No first step, as the tool adds no operation, and no layer row, as it works on the background only; K1 and K3 for the threshold, the one control that can move.
