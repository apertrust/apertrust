# Data

The data files Apertrust is built with (architecture decision 45), kept as darktable keeps its own in its `data/`. Two kinds live here:

- darktable's files, under darktable's names and unchanged;
- files that several crates, or readers outside Rust, read;
- the built-in themes, `themes/`, Apertrust's own design data (decision 36).

Each file arrives with its first consumer, never before. It is embedded at build time, with `include_str!` or by a build script, by the one crate that parses it; other crates reach what it parsed through that crate. Nothing is read from an installed folder at run time. Icons, fonts and locales stay in `apertrust-ui` (decision 36).

| File | Provenance | Licence | Read by |
| --- | --- | --- | --- |
| `settings.schema.toml` | Apertrust's own: every setting declared once (decision 43) | GPL-3.0-or-later | `apertrust-base`'s generator, `settings::codegen`, through the app's, the engine's and `apertrust-export`'s `build.rs` |
| `themes/dark.toml`, `grey.toml`, `light.toml`, `high-contrast.toml` | Apertrust's own: the built-in themes' tokens and their accent's rules (decision 36) | GPL-3.0-or-later | `apertrust-ui`'s `theme.rs`, with `include_str!` |
| `themes/touch.toml` | Apertrust's own: Touch mode's sizes, in place of a theme's own in Touch mode (decision 94) | GPL-3.0-or-later | `apertrust-ui`'s `theme.rs`, with `include_str!` |
| `workspaces/default.toml` | Apertrust's own: the Default workspace, built in, from decision 38's tabs and lists (decision 96), and the Toolbar's default list (decision 92); a test holds it to them | GPL-3.0-or-later | The app's `workspaces.rs`, embedded with `include_str!` |
| `workspaces/essentials.toml` | Apertrust's own: the Essentials workspace, built in: Photos, Adjust with the tools most edits need, History, every other tool hidden (decision 96), and the Toolbar's default list (decision 92); a test holds it to them | GPL-3.0-or-later | The app's `workspaces.rs`, embedded with `include_str!` |
| `presets/export/for-sharing.appreset` | Apertrust's own: Export's built-in For sharing, JPEG within 2048 × 2048 px in sRGB, the rest at darktable's defaults (decisions 90 and 106; darktable ships no export presets); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/export/full-size-jpeg.appreset` | Apertrust's own: Export's built-in Full size JPEG, JPEG with no size limit in sRGB, the rest at darktable's defaults (decisions 90 and 106); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/essentials.appreset` | Apertrust's own: the Metadata tool's built-in Essentials, a short view for culling: File name, Rating, Colour labels, Copy, Date taken, Exposure time, Aperture, ISO, Lens, Focal length and Title, every other row hidden (`metadata.shown_only`), Basic, Exposure, Lens and Content open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/everything.appreset` | Apertrust's own: the Metadata tool's built-in Everything, every row of every group, Basic, Exposure and Content open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/iptc-for-agencies.appreset` | Apertrust's own: the Metadata tool's built-in IPTC for agencies, the rows shown at first and every row of IPTC Core's five groups, Basic and those groups open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-luminance.apstyle` | Apertrust's own, from darktable's preset of Colour calibration monochrome › luminance-based at `release-5.6.2`, the reference release (`src/iop/channelmixerrgb.c`, `init_presets`), its values as that sets them: Built-in Styles › Black and white › Black and white (decision 106); a test holds it to the preset control by control | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-hp5.apstyle` | The same, from Colour calibration's monochrome › ILFORD HP5+: Black and white › HP5+ | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-acros-100.apstyle` | The same, from Colour calibration's monochrome › Fuji Acros 100: Black and white › Acros 100 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/natural-colour.apstyle` | The same, from Colour balance RGB's basic colorfulness › natural skin (`src/iop/colorbalancergb.c`): Natural colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/vibrant-colour.apstyle` | The same, from Colour balance RGB's basic colorfulness › vibrant colors: Vibrant colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/punchy.apstyle` | The same, from AgX's blender-like › punchy (`src/iop/agx.c`): Punchy | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/open-shadows-highlights.apstyle` | The same, from Tone equalizer's compress shadows/highlights › EIGF › medium (`src/iop/toneequal.c`): Open shadows and highlights | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/lomo.apstyle` | The same, from Vignetting's lomo (`src/iop/vignette.c`): Lomo | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `wb_presets.json` | darktable's `data/wb_presets.json` at master's 19b8bd7bcd, the commit White balance's processing follows (decision 27), which adds the OM System PEN to the reference release's file (blob e62d04040c, 4,582,230 bytes, SHA-256 e869cc4369bb7f6d16f9bb7a66f91085395e57272dcb35aa6190e59df7cf9681): the cameras' white balance presets, which began as UFRaw's table by Udi Fuchs and moved to JSON in darktable in 2022 | GPL-3.0-or-later, as darktable carries it (UFRaw's table GPL-2.0-or-later) | `apertrust-raw`'s `white_balance_presets.rs`, with `include_str!`, into the image context (decisions 24 and 27) |

A darktable file's row gives the darktable tag it was copied from, its git blob, its size in bytes and its SHA-256, which a test in the crate that embeds it holds, so a later release's file is a deliberate change.
