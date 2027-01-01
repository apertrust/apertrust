# Output Colour Profile

## In short

Output Colour Profile is the tool `output_colour_profile`, version 1. It is darktable's output color profile in the first pass (decision 2). The person uses it to choose the colours of the file they export: it converts the finished picture into that profile. It is usually left at sRGB, which suits screens and the web. It works on the background only and has no Auto. Its page has one control and no tabs, sections or presets (decision 29).

### The control

| Control id | Label | Choices | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| `export_profile` | Export profile | darktable's twelve export profiles, in its order | sRGB (web-safe), on every photo | `type`, and the operation's other parameter, `intent`, fixed at perceptual |

- **The list** is darktable's export profiles in the order `dt_colorspaces_init` numbers them, under darktable's names. Each option's id is its label's words in snake_case (decision 136): `srgb`, `adobe_rgb`, `linear_rec709_rgb` and so on, listed under [Controls](#controls).
- **The tool owns both parameters** of the operation `colorout`: `type` through the control, and `intent` at the operation's own perceptual, never set by any edit, script or `--param`.
- **Not shown:** darktable's Output intent, which it shows only while its preference to always use LittleCMS 2 for export is on. Linear XYZ and Lab, which darktable lists only while its `allow_lab_output` preference is on, are left out.
- **The promise** (the tooltip) is Apertrust's own: "The colour space of the exported file. sRGB suits screens and the web." (decision 172). darktable's tooltip names folders of ICC profiles that Apertrust does not read.
- **Main controls:** none. The tool is always shown whole ([Main controls](#main-controls)).
- **The tab** is the Complete workspace's Raw, last, after Input Colour Profile (decision 38).

### Rules a change keeps

- **Every photo runs `colorout`,** so the tool adds no operation and has no first step. At its default it sets nothing and leaves the plan as it was: `bind` returns nothing, and instances, keys and frames are those of no edit (row O0 of the [invariants](#invariants)).
- **sRGB is the only profile an edit can choose.** The operation ports sRGB, linear Rec709 and linear Rec2020. But the viewport draws its output as sRGB and the CLI tags its PNG sRGB, so a linear profile would show and save wrong. Decision 26 makes the display path's conversion from the edit's profile the condition for choosing another. That conversion is not built ([Gaps](#gaps)).
- **The control is unavailable** (`ProcessingTool::available`, decision 30): drawn disabled at sRGB (web-safe), because its one value is its default and it can change nothing on any photo. A disabled box does not open, so the held-back profiles are not seen yet.
- **Every other profile is refused as a command,** the two linear ones held back and the nine the operation does not port. The edit stays as it was. The binding still writes every profile by its name (row O2), so a profile becomes choosable by leaving the definition's `unported` list once the display converts.
- **Allowing the linear profiles raises the tool's version,** so an older build opens such an edit for viewing only (decision 48).
- **One owner per parameter.** `--param colorout.type=…` is refused as owned, and `--param colorout.intent=…` as fixed. An edit holding a `colorout` value at operation level, under `param:`, loses it with a warning when it is read.
- **Background only:** the tool is never offered on a layer, as `colorout` encodes the whole image for its output (row O4).
- **The viewport keeps the edit's profile** (decision 26, principle 2), where darktable's darkroom renders to the display's. With sRGB the only choice, the two agree on an sRGB display ([Deliberate differences](#deliberate-differences)).
- **Row ids are O,** for Output Colour Profile.

### Commands

- A script sends `SetControl { tool: "output_colour_profile", control: "export_profile", value: … }`.
- `apertrust-cli edit --set output_colour_profile.export_profile=srgb` does the same. `--set output_colour_profile.export_profile=linear_rec2020_rgb` is refused as not ported.

### Built and planned

- **Built:** the tool, its list, its binding of every profile, its refusals, its invariant rows and its panel.
- **Planned:** the two linear profiles, once the display path converts from the edit's profile and the CLI's PNG carries a tag of the profile it holds. Then the control becomes available and each is checked through the edit.
- **Gaps:** the profiles `colorout` does not port, ICC files, and softproofing and the gamut check ([Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/output_colour_profile.rs`: the definition and the binding.
- `crates/tools/src/processing/colour_profiles.rs`: the table the two colour profile tools share, binding options to `apertrust_color::PROFILE_TYPES`.
- `crates/tools/tests/output_colour_profile.rs` and the tool's source: the invariant rows.
- `crates/app/src/tool_panel/processing/tests.rs`: the panel's test, `output_colour_profile_draws_export_profile_at_srgb_disabled`.
- The operation: `crates/op/colorout`, specified in [../ports/colorout.md](../ports/colorout.md).

### Checking a change

- `cargo test -p apertrust-tools --test output_colour_profile` runs the rows. The small-image and CPU rows run on any GPU, software ones included. The corpus rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- Row O5 relies on `apertrust-golden pipeline`, which compares `colorout`'s default sRGB output with darktable-cli's 16-bit sRGB export. It renders each raw with its defaults, so the tool cannot move it ([Invariants](#invariants)).

## Details

### Status

Tool `output_colour_profile`, version 1. It works on the background only and has no Auto.

Its header's tooltip says what it does (`tool-output_colour_profile-description`, [gui.md](../gui.md#the-headers-tooltip)): "Converts the finished picture into the colours of the file you export." It adds when to reach for it (`tool-output_colour_profile-when`): "Usually left at sRGB."

It is darktable's output color profile in the first pass (decision 2). darktable's page has no tabs, sections or presets, and shows one control, Export profile, here under its label in British English (decision 29). Its tab is the Complete workspace's Raw, last, after Input Colour Profile (decision 38; [README.md](README.md), Raw).

It drives one operation, `colorout` (display 70, [../ports/colorout.md](../ports/colorout.md)), which every photo runs, so it adds no operation. It has no first step, and at its default it sets nothing and leaves the plan as it was. It owns both parameters of the operation.

**Status:** built, in `crates/tools/src/processing/output_colour_profile.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions) in the Complete workspace's Raw tab, last (decision 38).

- Its rows are tests in `crates/tools/tests/output_colour_profile.rs` and the tool's source, and the panel's in `crates/app/src/tool_panel/processing/tests.rs`; [Results](#results) gives what they measured.
- Every row is exact or darktable's own default, so none has a proposed tolerance; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

### Controls

| Control | Parameter | Shown as | Default | Ported |
| --- | --- | --- | --- | --- |
| Export profile (`export_profile`) | `type` | a list of darktable's twelve export profiles (below) | sRGB (web-safe), darktable's `$DEFAULT` and the operation's, on every photo | sRGB; linear Rec709 and linear Rec2020 ported by the operation but held back (below); unavailable |

**The list** is darktable's export profiles, in the order `dt_colorspaces_init` numbers them (`src/common/colorspaces.c`, their `out_pos`), under darktable's names:

- sRGB (web-safe)
- Adobe RGB (compatible)
- Linear Rec709 RGB
- Rec709 RGB
- Linear Rec2020 RGB
- PQ Rec2020 RGB
- HLG Rec2020 RGB
- PQ P3 RGB
- HLG P3 RGB
- Display P3 RGB
- Linear ProPhoto RGB
- BRG (for testing)

Each option's id is its label's words in snake_case (`srgb`, `adobe_rgb`, `linear_rec709_rgb`, `rec709_rgb`, `linear_rec2020_rgb`, `pq_rec2020_rgb`, `hlg_rec2020_rgb`, `pq_p3_rgb`, `hlg_p3_rgb`, `display_p3_rgb`, `linear_prophoto_rgb`, `brg`), decision 136. The binding writes the operation's choice of it through the table the two colour profile tools share.

Linear XYZ and Lab, which darktable lists only while its `allow_lab_output` preference is on, off by default, are left out (rule 12). darktable lists every built-in profile on every photo, so the list does not follow the photo.

**sRGB is the only profile an edit can choose.** colorout ports sRGB, linear Rec709 and linear Rec2020 (`docs/ports/colorout.md`). But the viewport draws colorout's output as sRGB, and the CLI tags its PNG sRGB, so a linear profile would show and save wrong. Decision 26 makes the display path's conversion from the edit's profile the condition for letting an edit choose another profile, and that conversion is not built ([Gaps](#gaps), 1).

So the two linear profiles are refused as commands, as the nine the operation does not port are. The control, whose one value is its default, can change nothing on any photo: it is unavailable (`ProcessingTool::available`, decision 30), its box drawn disabled at sRGB (web-safe), as Raw Black/White Point's flat field correction is.

A disabled box does not open, so its list is not seen until the control is available. Then every profile still refused shows in it drawn disabled, "Coming in a later version". The binding already writes every profile by its name ([O2](#invariants)), so once the display converts, a profile becomes choosable by leaving the definition's `unported` list, and the control becomes available.

**Commands.**

- A script sends `SetControl { tool: "output_colour_profile", control: "export_profile", value: … }`, and `apertrust-cli edit --set output_colour_profile.export_profile=srgb` does the same; `--set output_colour_profile.export_profile=linear_rec2020_rgb` is refused as not ported.
- `--param colorout.type=…` is refused, since the tool owns it, and `--param colorout.intent=…` as fixed by the tool.
- An edit holding a `colorout` value at operation level, under `param:`, loses it with a warning when it is read, and it is gone from the file after its next save.

**Not shown** (rule 12): Output intent (`intent`), which darktable shows only while its preference to always use LittleCMS 2 for export is on, off by default (`gui_init`, `_preference_changed`). The tool owns it at perceptual, the operation's, which a matrix profile ignores, and never sets it, so no edit, script or `--param` moves it. **Presets:** darktable's output color profile has none.

The words are darktable's label and option names from its catalogue, in British English, the names capitalised as the other tools' are; Ukrainian and Polish from darktable's `uk.po` and `pl.po` at the tag. darktable's tooltip names the folders it loads export ICC profiles from, which Apertrust does not read. So the promise is Apertrust's own, saying what the control does: "The colour space of the exported file. sRGB suits screens and the web." ([Gaps](#gaps), 2). Its Ukrainian and Polish are Apertrust's drafts, not darktable's strings.

### Main controls

None: the tool is always shown whole, Main controls first or not (decision 152; [README](README.md#the-rules), rule 16).

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), but the first step, since every photo runs colorout, and order, since the tool has one control; then the binding, what an edit cannot choose, layers and darktable's match. No control's unit is Apertrust's.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| O0 | Export profile at its default | sRGB, written or kept | `bind`; the plan's instances and cache keys; the frame | `bind` returns nothing; instances, keys and frames as with no edit | Exact | The small Bayer raw and the sweep through the export and the viewport; every corpus raw |
| O1 | Export profile, moved and reset | Each profile an edit can choose, sRGB today, then reset by `ResetControl` and by `ResetTool`; each profile held back, linear Rec709 and linear Rec2020, bound directly, as a held-back control's rows are (`tool-bindings`, Testing a module), then gone | The profile colorout renders; the frame on one pipeline updated as the session updates it | The profile chosen is the one rendered; once reset, or the held-back profile gone, the frame and its keys are no edit's; while sRGB is set too, and a held-back profile's frame is not sRGB's | Exact | The small Bayer raw and the sweep through the export and the viewport; the 90D through the viewport and the export |
| O2 | The binding | Each of the twelve profiles | `bind`'s settings | Each profile but sRGB writes colorout's `type` as the operation's choice of its name, and nothing else; sRGB writes nothing | Exact | CPU, a colour raw's context and an image that is not a raw |
| O3 | What an edit cannot choose | Each profile but sRGB; `--param colorout.type` and `colorout.intent` | The edit; the operation's `prepare` | Each command refused, the edit unchanged: the two linear profiles held back, which the operation prepares, and the nine others, which it refuses as not ported; the profile refused at operation level as owned, the intent as fixed | Exact | CPU |
| O4 | On a layer | | The definition | Background only: never offered on a layer, as colorout encodes the whole image for its output | Exact | CPU |
| O5 | The darktable match | None | The definition's list; the profile and intent an unedited photo, and each untouched edit, renders | darktable's export profiles in `dt_colorspaces_init`'s order with its preferences at their defaults; colorout at darktable's `$DEFAULT`s, sRGB and perceptual, which `apertrust-golden pipeline` holds to darktable-cli's sRGB export | Exact | CPU; the small raw and the sweep; every corpus raw |

O5 is how the tool matches darktable. An untouched tool binds nothing, so colorout runs its defaults, darktable's, and the whole-pipeline exit test compares that sRGB output with darktable-cli's 16-bit sRGB export, 27 of the corpus's 29 raws passing. The exit test renders each raw with its defaults and never reads an edit, so the tool cannot move it. No golden case moves colorout's profile.

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/output_colour_profile.rs` and the tool's source. The small-image and CPU rows run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| O0 | Holds, exactly: `bind` sets nothing with Export profile written at sRGB or kept there, and the frames are byte-identical to no edit on the small raw and the sweep through the export and the viewport. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| O1 | Holds, exactly, on the small raw and the sweep through the export and the viewport, and on the 90D through the viewport and the export (below) |
| O2 | Holds for all twelve profiles on both contexts |
| O3 | Holds, exactly: eleven profiles refused as not ported, the edit unchanged; of them the operation prepares exactly linear Rec709 and linear Rec2020; `--param colorout.type` refused as owned and `colorout.intent` as fixed, as `apertrust-cli edit` reports them |
| O4 | Holds: the definition works on the background only, with no Auto |
| O5 | Holds: the list is darktable's twelve in its order; the small raw, the sweep and all 31 corpus raws render colorout at sRGB and perceptual, with no edit and with each untouched one |

O1 in detail: sRGB set renders as no edit, and so does each reset. Linear Rec709 and linear Rec2020, bound, render in their own profiles, not sRGB's, and once they are gone the pipeline renders no edit's bytes and keys again.

### In the panel

- **No tabs:** Export profile alone, a list drawn disabled at sRGB (web-safe), as darktable's page has only it with its preferences at their defaults (`output_colour_profile_draws_export_profile_at_srgb_disabled`). Disabled, it does not open, so the other profiles are not seen yet.
- **Once the control is available**, when the display converts from the edit's profile, its list opens: each profile an edit still cannot choose drawn disabled with "Coming in a later version", the nine colorout does not port among them.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **The linear profiles.** linear Rec709 and linear Rec2020 wait for the display path to convert colorout's output from the edit's profile (decision 26; `docs/gui.md`, Display colour), and the CLI's PNG for a tag of the profile it holds, not sRGB's. Then they leave the definition's `unported` list, the control becomes available, and O1 checks each through the edit, as it checks sRGB now.
2. **ICC files.** darktable lists the ICC profiles in its `color/out` folders after the built-in ones, chosen by `type` file and their `filename`, and its tooltip names those folders. The operation reads no ICC file and has no `filename` parameter (`docs/ports/colorout.md`, Parameters), and a definition's options are static. So the list holds the built-in profiles alone, and the promise says what the control does. The files come with an ICC port, their options with a choice whose list follows what is installed.
3. **The profiles colorout does not port:** Adobe RGB (compatible), Rec709 RGB, the PQ and HLG profiles, Display P3 RGB, linear ProPhoto RGB and BRG (for testing), refused, and drawn disabled in the list once it opens.
4. **Softproofing and the gamut check,** darktable's darkroom toggles, which colorout reads from the pipe, not from its parameters: out of this tool, with the display colour work.

### Deliberate differences

- **sRGB only** ([Controls](#controls)): darktable lets every edit choose any export profile it lists. Here the two linear profiles the operation ports are held back until the display converts from the edit's profile, as decision 26 requires.
- **The viewport keeps the edit's profile** (decision 26, principle 2): darktable's darkroom renders colorout to the display's profile whatever the module holds. Apertrust's viewport renders the edit's, so the screen shows what the export holds. With sRGB the only choice, the two agree on an sRGB display.

### Design choices

- **The held-back profiles:** linear Rec709 and linear Rec2020 are refused as commands and the control is unavailable until the display path converts from the edit's profile, as decision 26 orders. Otherwise the viewport, the scopes and the CLI's sRGB-tagged PNG would show and save a linear profile's values as sRGB.
- **Allowing the linear profiles raises the tool's version,** so an older build, which still holds them back, opens an edit holding `linear_rec2020_rgb` or `linear_rec709_rgb` for viewing only (decision 48). Without the raise, such a build would leave the value out with a warning as not ported (`sidecar`'s `an_option_not_ported_is_left_out_with_a_warning`), render sRGB, and drop the profile at its next save.
- **Tool and control ids:** the labels' words in snake_case (decision 136), `output_colour_profile` and `export_profile`; the operation is `colorout`, its parameter `type`. The options are `srgb`, `adobe_rgb`, `linear_rec709_rgb`, `rec709_rgb`, `linear_rec2020_rgb`, `pq_rec2020_rgb`, `hlg_rec2020_rgb`, `pq_p3_rgb`, `hlg_p3_rgb`, `display_p3_rgb`, `linear_prophoto_rgb` and `brg`, bound to the operation's choices by the table the colour profile tools share.
- **Option ids:** the labels' words, bound to the operation's choices (`apertrust_color::PROFILE_TYPES`) by the table the two colour profile tools share (`processing/colour_profiles.rs`).
- **The list:** darktable's twelve built-in export profiles in its order. Lab and linear XYZ are left out, as darktable's preference leaves them out (rule 12); ICC files are a gap.
- **The promise:** "The colour space of the exported file. sRGB suits screens and the web.", since darktable's tooltip names folders Apertrust does not read and would promise files.
- **Rows:** O0 to O5. No first step, since every photo runs colorout, and no order row, since there is one control. O1 binds the held-back profiles directly, so their binding is tested before they are choosable.
- **The panel's test:** in `crates/app/src/tool_panel/processing/tests.rs`, beside every other tool's.
- **Row ids:** O, for Output Colour Profile.
- **In `TOOLS`:** after Dynamic Range, before White Balance.
