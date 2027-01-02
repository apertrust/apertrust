# Input Colour Profile

## In short

Input Colour Profile is the tool `input_colour_profile`, version 1. It is darktable's input color profile in the first pass (decision 2). The person uses it to choose the colour space the camera's colours are read in before every later tool works in the working space. It is usually left at the camera's own matrix. The tool works on the background only and has no Auto. Its page has no tabs, sections or presets, and shows darktable's three controls in darktable's order under British labels (decision 29).

The tool drives one operation, `colorin` (camera RGB 28, [../ports/colorin.md](../ports/colorin.md)), which every photo runs, so the tool adds no operation. It has no first step. At its defaults it sets nothing and leaves the plan as it was. It owns every parameter of the operation. darktable has it on by default with no on/off button, so a new photo's history holds its default step, after Demosaic's and before Output Colour Profile's ([history.md](../history.md#original-and-the-default-steps)). Its tab is the Complete workspace's Raw, after Demosaic and before Output Colour Profile (decision 38). Essentials hides it.

### The controls and what they own

| Control id | Label | Choices | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| `input_profile` | Input profile | The photo's own matrix first, then darktable's fifteen built-in input profiles | colorin's and darktable's `reload_defaults` choice for the photo: the embedded matrix on a DNG whose image context holds its own, the standard colour matrix on another colour raw, linear Rec2020 RGB otherwise | `type` |
| `working_profile` | Working profile | darktable's eleven working profiles | linear Rec2020 RGB, darktable's `$DEFAULT` and the operation's | `type_work` |
| `gamut_clipping` | Gamut clipping | Off, sRGB, Adobe RGB (compatible), linear Rec709 RGB, linear Rec2020 RGB | Off, darktable's `$DEFAULT` | `normalize` |

- **Input profile** lists the embedded matrix on a DNG with its own, or the standard colour matrix on another raw with a matrix, then the built-in profiles in darktable's order. Colorin ports only the photo's own matrix, linear Rec709 RGB and linear Rec2020 RGB. The other thirteen are refused as commands and drawn disabled, "Coming in a later version".
- **Working profile** has one value an edit can choose, its default, linear Rec2020 RGB, because every operation after colorin assumes it. So it is unavailable (`ProcessingTool::available`, decision 30) and its box is drawn disabled.
- **Gamut clipping** has all five options ported: colorin clamps each channel to 0 to 1 in the chosen profile's linear RGB.
- **Not shown:** the intent (`intent`) and blue mapping (`blue_mapping`), which darktable's page has no widget for. The tool owns them at the operation's values, perceptual and off.
- **Main controls:** Input profile. More (1) holds Gamut clipping (decision 152).
- **Option ids** are the labels' words in snake_case (decision 136), such as `linear_rec709_rgb`. The binding writes the operation's choice by a table the two colour profile tools share (`processing/colour_profiles.rs`).
- **A script** sends `SetControl { tool: "input_colour_profile", control: "input_profile", value: … }`, and `apertrust-cli edit --set input_colour_profile.input_profile=linear_rec709_rgb` does the same.

### Rules a change keeps

- **At its defaults the tool changes nothing it renders.** An untouched edit gives the operations and parameters the pipeline gives without the tool. The plan, cache keys and frame are those of no edit (row I0 of the [invariants](#invariants)). Every photo runs colorin, so the tool has no first step.
- **One owner per parameter.** The tool owns `type`, `type_work` and `normalize`, and fixes `intent` and `blue_mapping`. `--param colorin.type`, `colorin.type_work` and `colorin.normalize` are refused as owned, and `colorin.intent` and `colorin.blue_mapping` as fixed (decisions 4, 28 and 29).
- **A choice the photo cannot take is refused, never stored.** `--set input_colour_profile.input_profile=srgb` is refused as not ported, and `embedded_matrix` on a raw that is not such a DNG as not listed (decision 30). The same holds for an edit applied from another photo.
- **An older edit loses the owned parameters.** An edit holding one of colorin's parameters as an operation parameter loses it with a warning when it is read, and stays editable.
- **The tool's default is colorin's.** Input profile's default is colorin's for the photo. The crate cannot call colorin, so it repeats colorin's rule, and I5 holds the two together.
- **The profile shown is the profile rendered.** I5 holds this, and `apertrust-golden pipeline` holds the default render to darktable-cli's export on every colour raw.
- **Background only:** the tool is never offered on a layer, since colorin takes the whole image into the working space before every layer (row I6).
- **Ids** are the labels' words in snake_case (decision 136). Row ids are I, for Input Colour Profile.

### Built and planned

- **Built:** the tool, its three controls, its binding, its invariant rows I0 to I6 and its panel.
- **Planned:** the embedded ICC profile for the images other than raws, JPEG first, read through moxcms and listed first, as darktable lists it (decision 111).
- **Waiting:** the other input profiles and working profiles, refused and drawn disabled until colorin ports each ([Gaps](#gaps)).
- **Also left out:** darktable's own camera tables, ICC files and the four-colour raw's default ([Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/input_colour_profile.rs`: the definition and the binding, with tests beside them such as `its_options_are_darktable_s_in_its_order`.
- `crates/tools/tests/input_colour_profile.rs`: the invariant rows.
- `crates/app/src/tool_panel/processing/tests.rs`: the panel's test `input_colour_profile_draws_darktable_s_three_lists`, with its snapshots `input-colour-profile.png` and `input-colour-profile-list.png` in `crates/app/tests/snapshots/`.
- The operation: `crates/op/colorin`, specified in [../ports/colorin.md](../ports/colorin.md). The tool is in `TOOLS` after Demosaic and before AgX.
- The app draws the panel from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test input_colour_profile` runs the rows. The small-image and CPU rows run on any GPU, software ones included. The corpus rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- `cargo test -p apertrust-tools input_colour_profile` runs the tool's source tests.
- `cargo run --release -p apertrust-golden -- pipeline` checks that every corpus raw at its defaults renders as darktable-cli's export does (I5). The tool cannot move that result.

## Details

### Status

Tool `input_colour_profile`, version 1. It works on the background only and has no Auto.

Its header's tooltip says what it does (`tool-input_colour_profile-description`, [gui.md](../gui.md#the-headers-tooltip)): "Takes the camera’s colours into the working space." It adds when to reach for it (`tool-input_colour_profile-when`): "Usually left at the camera’s own matrix."

It is darktable's input color profile in the first pass (decision 2). darktable's page has no tabs, sections or presets. It shows three controls in its `gui_init`'s order: Input profile, Working profile and Gamut clipping. Here they carry their labels in British English (decision 29). Its tab is the Complete workspace's Raw, after Demosaic and before Output Colour Profile (decision 38; [README.md](README.md), Raw). Essentials hides it.

It drives one operation, `colorin` (camera RGB 28, [../ports/colorin.md](../ports/colorin.md)), which every photo runs, so it adds no operation. It has no first step, and at its defaults it sets nothing and leaves the plan as it was. It owns every parameter of the operation. darktable has it on by default with no on/off button, so a new photo's history holds its default step, after Demosaic's and before Output Colour Profile's ([history.md](../history.md#original-and-the-default-steps)).

**Status:** built, in `crates/tools/src/processing/input_colour_profile.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions) in Edit's Raw tab.

- Its rows are tests in `crates/tools/tests/input_colour_profile.rs` and the tool's source, and the panel's in `crates/app/src/tool_panel/processing/tests.rs`; [Results](#results) gives what they measured.
- Every row is exact or darktable's own default, so none has a proposed tolerance; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

### Controls

| Control | Parameter | Shown as | Default | Ported |
| --- | --- | --- | --- | --- |
| Input profile (`input_profile`) | `type` | a list: the photo's own matrix, then darktable's fifteen built-in input profiles (below) | the photo's, colorin's and darktable's `reload_defaults`: the embedded matrix on a DNG whose image context holds its own, the standard colour matrix on another colour raw, linear Rec2020 RGB otherwise | the photo's own matrix, linear Rec709 RGB and linear Rec2020 RGB |
| Working profile (`working_profile`) | `type_work` | a list of darktable's eleven working profiles (below) | linear Rec2020 RGB, darktable's `$DEFAULT` and the operation's | linear Rec2020 RGB alone; unavailable |
| Gamut clipping (`gamut_clipping`) | `normalize` | a list: Off, sRGB, Adobe RGB (compatible), linear Rec709 RGB, linear Rec2020 RGB, `dt_iop_color_normalize_t`'s `$DESCRIPTION`s | Off, darktable's `$DEFAULT` | all five |

**Input profile** lists the photo's own matrix first, as darktable's `update_profile_list` does:

- **Embedded matrix,** on a DNG whose image context holds its own matrix (`Camera::embedded_matrix`), darktable's `d65_color_matrix`.
- **Standard colour matrix,** on another raw with a matrix, the camera table's: rawler's where darktable's is its own (decision 23). It is listed on a colour raw with no matrix too, where it is the photo's default, which colorin cannot render.

Then come darktable's built-in input profiles, in the order `dt_colorspaces_init` gives them their `in_pos`:

- sRGB
- Adobe RGB (compatible)
- linear Rec709 RGB
- Rec709 RGB
- linear Rec2020 RGB
- PQ Rec2020 RGB
- HLG Rec2020 RGB
- PQ P3 RGB
- HLG P3 RGB
- Display P3 RGB
- linear ProPhoto RGB
- linear XYZ
- Lab
- linear infrared BGR and BRG (for testing)

Of them colorin ports linear Rec709 RGB and linear Rec2020 RGB. The thirteen others are refused as commands and drawn disabled, "Coming in a later version" ([Gaps](#gaps), 3).

**Working profile** lists darktable's working profiles in their `work_pos` order:

- sRGB (web-safe)
- Adobe RGB (compatible)
- linear Rec709 RGB
- Rec709 RGB
- linear Rec2020 RGB
- PQ Rec2020 RGB
- HLG Rec2020 RGB
- PQ P3 RGB
- HLG P3 RGB
- Display P3 RGB
- linear ProPhoto RGB

Every operation after colorin assumes linear Rec2020, so it is the only one ported.

**Gamut clipping** lists darktable's five options, every one ported: colorin clamps each channel to 0 to 1 in the chosen profile's linear RGB ([../ports/colorin.md](../ports/colorin.md)).

Working profile has one value an edit can choose, its default, so it changes nothing on any photo: it is unavailable (`ProcessingTool::available`, decision 30), its box drawn disabled at it, as Output Colour Profile's Export profile is.

Each option's id is its label's words (decision 136): `embedded_matrix`, `standard_colour_matrix`, `srgb`, `adobe_rgb`, `linear_rec709_rgb`, `rec709_rgb`, `linear_rec2020_rgb`, `pq_rec2020_rgb`, `hlg_rec2020_rgb`, `pq_p3_rgb`, `hlg_p3_rgb`, `display_p3_rgb`, `linear_prophoto_rgb`, `linear_xyz`, `lab`, `linear_infrared_bgr` and `brg`; Gamut clipping's are `off`, `srgb`, `adobe_rgb`, `linear_rec709_rgb` and `linear_rec2020_rgb`. The binding writes the operation's choice of each (`apertrust_color::PROFILE_TYPES`, darktable's names) by a table the colour profile tools share.

**Commands.**

- A script sends `SetControl { tool: "input_colour_profile", control: "input_profile", value: … }`, and `apertrust-cli edit --set input_colour_profile.input_profile=linear_rec709_rgb` does the same; `--set input_colour_profile.input_profile=srgb` is refused as not ported, and `--set input_colour_profile.input_profile=embedded_matrix` on a raw that is not such a DNG as not listed (decision 30).
- `--param colorin.type=…`, `colorin.type_work` and `colorin.normalize` are refused, since the tool owns them, and `colorin.intent` and `colorin.blue_mapping` as fixed by the tool.
- An edit from before the tool could own them may hold one of colorin's parameters as an operation parameter, through `--param` or `Command::Set`. Such an edit loses it with a warning when it is read ("the tool input_colour_profile owns it now; left out"), and stays editable.

**Not shown** (rule 12): the intent (`intent`) and blue mapping (`blue_mapping`), which darktable's page has no widget for. The tool owns them at the operation's, perceptual, which a matrix profile ignores, and off. **Presets:** darktable's input color profile has none.

The words are darktable's labels and option names from its catalogue, in British English, the names capitalised as the other tools' are; Ukrainian and Polish from darktable's `uk.po` and `pl.po` at the tag. The promises are Apertrust's own, saying what each control does (decision 172), and their Ukrainian and Polish are Apertrust's drafts. darktable's tooltips for Input profile and Working profile name the folders it loads ICC profiles from, which Apertrust does not read.

### Main controls

Input profile (decision 152; [README](README.md#the-rules), rule 16). More (1) holds Gamut clipping; Working profile, which offers nothing but linear Rec. 2020 yet, is not built and not counted.

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), but the first step, since every photo runs colorin; then the binding, what an edit cannot choose, what the photo lists, darktable's match and layers. No control's unit is Apertrust's.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| I0 | Every control at its default | Untouched, written at the photo's default, or kept | `bind`; the operations and parameters planned; the frame | `bind` returns nothing; the operations and parameters those of the pipeline without the tool; the frame no edit's | Exact | The small Bayer raw and the same as a DNG with its own matrix, through the export and the viewport; every corpus raw |
| I1 | Input profile and Gamut clipping, moved and reset | Each profile the photo lists that an edit can choose, and each clipping profile, then reset by `ResetControl` and by `ResetTool` | The profile colorin renders; the frame | The profile chosen is the one rendered, the frame colorin's with that profile set directly, no edit's for the photo's own matrix and another for each linear one and for sRGB clipping; once reset, no edit's frame and keys | Exact | The small raw and its DNG through the export and the viewport; the 90D through the viewport and the export |
| I2 | The binding | Each option of each choice | `bind`'s settings | Each option off the photo's default writes colorin's parameter as the operation's choice of its name, and nothing else; the default writes nothing | Exact | CPU, a colour raw's context, a DNG's, a linear DNG's, a raw with no colour filters and an image that is not a raw |
| I3 | What an edit cannot choose | Each option not ported; the camera matrix the photo does not list; `--param` on each parameter | The edit; the definition | Each refused, the edit unchanged: thirteen input profiles and ten working profiles as not ported (every gamut clipping is accepted, which I1 checks), the other camera matrix as not listed; the three choices refused at operation level as owned, the intent and blue mapping as fixed | Exact | CPU |
| I4 | What the photo lists | None | Input profile's options; each control's availability | The embedded matrix on a DNG with its own, a linear one among them, the standard matrix on another raw with a matrix or colour filters, neither on a raw with no colour filters and no matrix or an image that is not a raw, then the fifteen built-in profiles; Input profile and Gamut clipping available, Working profile not, on every photo | Exact | CPU, the contexts of I2 and a linear DNG with its own matrix |
| I5 | The darktable match | None | The definition's lists; the profile the tool shows and the one an unedited photo, and each untouched edit, renders | darktable's lists in its order with its preferences at their defaults; the profile shown is colorin's default for the photo and the one rendered, darktable's on every colour raw, which `apertrust-golden pipeline` holds to darktable-cli's export; on a raw with no colour filters, both linear Rec2020 where darktable chooses linear Rec709, a grey image rendering alike ([Gaps](#gaps), 5) | Exact | CPU; the small raw and its DNG; every corpus raw |
| I6 | On a layer | | The definition | Background only: never offered on a layer, as colorin takes the whole image into the working space before every layer | Exact | CPU |

I0 is the check that the tool changes nothing it renders: an untouched edit gives the very operations and parameters the built-in tools without it give, so the same plan, cache keys and frame as before the tool. I5 is how the tool matches darktable: the whole-pipeline exit test compares each corpus raw at its defaults with darktable-cli's export, and the tool cannot move it.

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/input_colour_profile.rs` and the tool's source. The small-image and CPU rows run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| I0 | Holds, exactly: `bind` sets nothing at the defaults, the operations and parameters are those of the pipeline without the tool, and the frames are byte-identical to no edit on the small raw and its DNG through the export and the viewport. On all 31 corpus raws the pipeline takes, the same operations and parameters as without the tool |
| I1 | Holds, exactly, for Input profile and Gamut clipping, on the small raw and its DNG through the export and the viewport, and on the 90D through the viewport and the export |
| I2 | Holds for every option of the three choices on the five contexts |
| I3 | Holds, exactly |
| I4 | Holds on the five contexts |
| I5 | Holds: the lists are darktable's in its order; the small raw, its DNG and all 31 corpus raws render colorin at the tool's defaults, the DNGs with their own matrix at the embedded matrix |
| I6 | Holds: the definition works on the background only, with no Auto |

### In the panel

- **No tabs:** Input profile, Working profile and Gamut clipping, as darktable's page has them (`input_colour_profile_draws_darktable_s_three_lists`). Input profile opens on the photo's profiles, the unported ones drawn disabled with "Coming in a later version"; Working profile is drawn disabled at its default and does not open; Gamut clipping opens on its five options, all enabled.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **darktable's own camera tables.** darktable lists the enhanced, vendor and alternate colour matrices for the cameras its tables hold, and the standard colour matrix beside a DNG's embedded one where its camera table holds that camera. Apertrust has neither those tables nor a camera-table matrix for a DNG, so no photo could list them: the definition leaves the three out, colorin refuses them as not ported, and a DNG with its own matrix lists only it.
2. **Embedded ICC profiles and ICC files.** darktable lists a file's embedded ICC profile, for a JPEG, TIFF or PNG it opens. After the built-in profiles it lists the ICC files in its `color/in` and `color/out` folders, chosen by `type` file and their `filename`. Apertrust reads no ICC file, and colorin has no file name parameters (`docs/ports/colorin.md`, Parameters). So the files are left out, and the promises say what each control does. The embedded profile is planned with the images other than raws, JPEG first, read through moxcms and listed first, as darktable lists it (decision 111).
3. **The input profiles colorin does not port:** sRGB, Adobe RGB (compatible), Rec709 RGB, the PQ and HLG profiles, Display P3 RGB, linear ProPhoto RGB, linear XYZ, Lab, linear infrared BGR and BRG (for testing), refused and drawn disabled.
4. **Working profiles other than linear Rec2020:** not ported, refused, and drawn disabled until each is.
5. **A raw with no colour filters:** darktable's default for a monochrome raw is linear Rec709 RGB; colorin's, and so the tool's, is linear Rec2020 RGB. Both render a grey image alike, the two profiles sharing D65 as white.
6. **The embedded ICC profile's tooltip,** which darktable writes with the profile's name, version and maker: there is no embedded ICC profile to describe.
7. **A four-colour raw** (darktable's Bayer4): darktable's default is linear Rec2020 RGB, the image converted to it before colorin, and it lists no standard colour matrix. Apertrust's demosaic does not take such a raw yet, so the tool shows the standard colour matrix there, colorin's default for a colour raw, which nothing renders.

### Deliberate differences

- **The standard colour matrix on a colour raw with no matrix:** listed, though darktable lists it only where its camera table has a matrix. It is the photo's default there, colorin's, and a choice lists the photo's default (decision 30). colorin cannot render such a raw.
- **Another photo's camera matrix:** an edit from another photo may hold the standard colour matrix. Apply Edit or a style may apply it to a DNG with its own matrix. It is refused as not listed, as `--set` is (decision 30). darktable renders its camera table's matrix there, or linear Rec709 RGB where its table lacks the camera.
  - The embedded matrix applied to a raw without one is refused too. darktable's `commit_params` renders it with the standard matrix.
  - What colorin does with such a choice is in its port spec (`docs/ports/colorin.md`, Deliberate differences).

### Design choices

- **Tool and control ids:** the labels' English words in snake_case (decision 136); the operation is `colorin`, its parameters `type`, `type_work` and `normalize`, which the tool's bindings write.
- **Option ids:** the labels' words, bound to the operation's choices by the table the two colour profile tools share (`processing/colour_profiles.rs`).
- **The lists:** darktable's, in its order, less what no photo in Apertrust can list ([Gaps](#gaps), 1 and 2).
- **Input profile's default** is colorin's for the photo, which this crate cannot call, so it repeats colorin's rule; I5 holds the two together.
- **The promises:** Input profile "How the camera's raw colours are interpreted. The photo's own matrix is the usual choice; another profile changes how every colour looks.", Working profile "The colour space all later tools calculate in. Fixed at linear Rec2020 RGB, the one they are built for.", Gamut clipping "Clips colours that fall outside the chosen space, very bright ones included. Leave it off unless very saturated lights, such as blue LEDs, show black or odd pixels.", where darktable's tooltips for the first two name folders Apertrust does not read and would promise files.
- **Rows:** I0 to I6. No first step, since every photo runs colorin, and no order row, since only Input profile can move.
- **The panel's test:** in `crates/app/src/tool_panel/processing/tests.rs`, beside every other tool's, with its snapshots, the page and its Input profile list open, in `crates/app/tests/snapshots/input-colour-profile.png` and `input-colour-profile-list.png`.
- **Row ids:** I, for Input Colour Profile.
- **In `TOOLS`:** after Demosaic, before AgX, its place in the pipeline among the Raw tab's tools.
