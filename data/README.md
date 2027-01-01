# Data

The data files Apertrust is built with (architecture decision 45), kept as darktable keeps its own in its `data/`. Two kinds live here:

- darktable's files, under darktable's names and unchanged;
- files that several crates, or readers outside Rust, read;
- the built-in themes, `themes/`, Apertrust's own design data (decision 36).

Each file arrives with its first consumer, never before. It is embedded at build time, with `include_str!` or by a build script, by the one crate that parses it; other crates reach what it parsed through that crate. Nothing is read from an installed folder at run time, but lensfun's database, `lensfun/` (below). Icons, fonts and locales stay in `apertrust-ui` (decision 36).

| File | Provenance | Licence | Read by |
| --- | --- | --- | --- |
| `settings.schema.toml` | Apertrust's own: every setting declared once (decision 43) | GPL-3.0-or-later | `apertrust-base`'s generator, `settings::codegen`, through the app's, the engine's and `apertrust-export`'s `build.rs` |
| `update-keys.toml` | Apertrust's own: the minisign public keys each update channel's app trusts, Apertrust Nightly's and Apertrust's apart (decision 149), made and changed by `tools/update-key.sh`; a test holds every key to be a valid SLH-DSA key of one channel alone | GPL-3.0-or-later | `apertrust-base`'s `update::keys`, embedded with `include_str!` |
| `themes/dark.toml`, `grey.toml`, `light.toml`, `high-contrast.toml` | Apertrust's own: the built-in themes' tokens and their accent's rules (decision 36) | GPL-3.0-or-later | `apertrust-ui`'s `theme.rs`, with `include_str!` |
| `themes/touch.toml` | Apertrust's own: Touch mode's sizes, in place of a theme's own in Touch mode (decision 94) | GPL-3.0-or-later | `apertrust-ui`'s `theme.rs`, with `include_str!` |
| `workspaces/complete.toml` | Apertrust's own: the Complete workspace, built in, from decision 38's tabs and lists (decision 96), the Toolbar's default list (decision 92), its panels' positions and `main_controls_first = false` (decision 152); a test holds it to them | GPL-3.0-or-later | The app's `workspaces.rs`, embedded with `include_str!` |
| `workspaces/essentials.toml` | Apertrust's own: the Essentials workspace, built in: Complete's tabs but Raw with the tools a proper edit needs, in Complete's order, every other tool hidden (decision 96), the Toolbar's default list (decision 92), its panels' positions and `main_controls_first = true` (decision 152); a test holds it to them | GPL-3.0-or-later | The app's `workspaces.rs`, embedded with `include_str!` |
| `presets/export/for-sharing.appreset` | Apertrust's own: Export's built-in For sharing, JPEG within 2048 × 2048 px in sRGB, the rest at darktable's defaults (decisions 90 and 106; darktable ships no export presets); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/export/full-size-jpeg.appreset` | Apertrust's own: Export's built-in Full size JPEG, JPEG with no size limit in sRGB, the rest at darktable's defaults (decisions 90 and 106); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/essentials.appreset` | Apertrust's own: the Metadata tool's built-in Essentials, a short view for culling: File name, Rating, Colour labels, Copy, Date taken, Exposure time, Aperture, ISO, Lens, Focal length and Title, every other row hidden (`metadata.shown_only`), Basic, Exposure, Lens and Content open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/everything.appreset` | Apertrust's own: the Metadata tool's built-in Everything, every row of every group, Basic, Exposure and Content open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/metadata/iptc-for-agencies.appreset` | Apertrust's own: the Metadata tool's built-in IPTC for agencies, the rows shown at first and every row of IPTC Core's five groups, Basic and those groups open (decision 110); a test holds it read and in the one layout | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/exposure/magic-lantern-defaults.appreset` | Apertrust's own, from darktable's preset of exposure magic lantern defaults at `release-5.6.2`, the reference release (`src/iop/exposure.c`, `init_presets`), its values as that sets them, every control written by the tool's tables: Exposure's built-in Magic Lantern defaults (decision 106); a test holds it to the preset control by control | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/vignetting/lomo.appreset` | The same, from vignetting's lomo (`src/iop/vignette.c`): Vignetting's Lomo | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_balance/standard-colour.appreset` | The same, from color balance rgb's basic colorfulness › standard (`src/iop/colorbalancergb.c`): Colour balance's Standard colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_balance/natural-colour.appreset` | The same, from its basic colorfulness › natural skin: Natural colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_balance/vibrant-colour.appreset` | The same, from its basic colorfulness › vibrant colors: Vibrant colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_balance/legacy-colour.appreset` | The same, from its basic colorfulness › legacy: Legacy colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/monochrome-luminance.appreset` | The same, from color calibration's monochrome › luminance-based (`src/iop/channelmixerrgb.c`): Colour calibration's Monochrome \| Luminance-based | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/ilford-hp5.appreset` | The same, from its monochrome › ILFORD HP5+: Monochrome \| ILFORD HP5+ | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/ilford-delta-100.appreset` | The same, from its monochrome › ILFORD DELTA 100: Monochrome \| ILFORD DELTA 100 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/ilford-delta-400-3200.appreset` | The same, from its monochrome › ILFORD DELTA 400 - 3200: Monochrome \| ILFORD DELTA 400 - 3200 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/ilford-fp4.appreset` | The same, from its monochrome › ILFORD FP4+: Monochrome \| ILFORD FP4+ | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/fuji-acros-100.appreset` | The same, from its monochrome › Fuji Acros 100: Monochrome \| Fuji Acros 100 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/basic-channel-mixer.appreset` | The same, from its basic channel mixer: Basic channel mixer | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/swap-g-and-b.appreset` | The same, from its channel swap › swap G and B: Channel swap \| G and B | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/swap-g-and-r.appreset` | The same, from its channel swap › swap G and R: Channel swap \| G and R | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_calibration/swap-r-and-b.appreset` | The same, from its channel swap › swap R and B: Channel swap \| R and B | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_equalizer/bleach-bypass.appreset` | The same, from color equalizer's bleach bypass (`src/iop/colorequal.c`): the Colour equalizer's Bleach bypass | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_equalizer/kodachrome-64.appreset` | The same, from its Kodachrome 64 like: Kodachrome 64 like | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_equalizer/kodak-portra-400.appreset` | The same, from its Kodak Portra 400 like: Kodak Portra 400 like | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/colour_equalizer/teal-and-orange.appreset` | The same, from its teal & orange: Teal & orange | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/simple-tone-curve.appreset` | The same, from tone equalizer's simple tone curve (`src/iop/toneequal.c`): the Tone equalizer's Simple tone curve | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/compress-soft.appreset` | The same, from its compress shadows/highlights › EIGF › soft: Compress shadows and highlights \| Soft | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/compress-medium.appreset` | The same, from its compress shadows/highlights › EIGF › medium: Compress shadows and highlights \| Medium | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/compress-strong.appreset` | The same, from its compress shadows/highlights › EIGF › strong: Compress shadows and highlights \| Strong | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/contrast-soft.appreset` | The same, from its contrast tone curve › soft: Contrast tone curve \| Soft | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/contrast-medium.appreset` | The same, from its contrast tone curve › medium: Contrast tone curve \| Medium | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/contrast-strong.appreset` | The same, from its contrast tone curve › strong: Contrast tone curve \| Strong | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/tone_equalizer/fill-light.appreset` | The same, from its relight: fill-in: Fill light | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/contrast-compression.appreset` | The same, from rgb curve's contrast › compression (`src/iop/rgbcurve.c`): Curves' Contrast \| Compression | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/linear.appreset` | The same, from its linear (gamma 1.0): Linear (gamma 1.0) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/contrast-medium-linear.appreset` | The same, from its contrast › medium (linear): Contrast \| Medium (linear) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/contrast-high-linear.appreset` | The same, from its contrast › high (linear): Contrast \| High (linear) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/contrast-medium-gamma.appreset` | The same, from its contrast › medium (gamma 2.2): Contrast \| Medium (gamma 2.2) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/contrast-high-gamma.appreset` | The same, from its contrast › high (gamma 2.2): Contrast \| High (gamma 2.2) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/gamma-2.appreset` | The same, from its non-contrast curve › gamma 2.0: Non-contrast curve \| Gamma 2.0 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/gamma-0-5.appreset` | The same, from its non-contrast curve › gamma 0.5: Non-contrast curve \| Gamma 0.5 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/logarithm.appreset` | The same, from its non-contrast curve › logarithm (base 2): Non-contrast curve \| Logarithm (base 2) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/curves/exponential.appreset` | The same, from its non-contrast curve › exponential (base 2): Non-contrast curve \| Exponential (base 2) | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-unmodified.appreset` | The same, from agx's unmodified base primaries (`src/iop/agx.c`): Dynamic range's AgX \| Unmodified base primaries, the method AgX | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-blender-like.appreset` | The same, from its blender-like › base: AgX \| Blender-like \| Base | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-blender-like-punchy.appreset` | The same, from its blender-like › punchy: AgX \| Blender-like \| Punchy | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-sigmoid-like.appreset` | The same, from its sigmoid-like › default: AgX \| Sigmoid-like \| Default | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-sigmoid-like-smooth.appreset` | The same, from its sigmoid-like › smooth: AgX \| Sigmoid-like \| Smooth | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/agx-smooth.appreset` | The same, from its smooth: AgX \| Smooth | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/sigmoid-neutral-grey.appreset` | The same, from sigmoid's neutral gray (`src/iop/sigmoid.c`): Dynamic range's Sigmoid \| Neutral grey, the method Sigmoid | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/sigmoid-aces-100-nit-like.appreset` | The same, from its ACES 100-nit like: Sigmoid \| ACES 100-nit like | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/sigmoid-reinhard.appreset` | The same, from its Reinhard: Sigmoid \| Reinhard | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `presets/dynamic_range/sigmoid-smooth.appreset` | The same, from its smooth: Sigmoid \| Smooth | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-luminance.apstyle` | Apertrust's own, from darktable's preset of Colour calibration monochrome › luminance-based at `release-5.6.2`, the reference release (`src/iop/channelmixerrgb.c`, `init_presets`), its values as that sets them: Built-in Styles › Black and white › Black and white (decision 106); a test holds it to the preset control by control | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-hp5.apstyle` | The same, from Colour calibration's monochrome › ILFORD HP5+: Black and white › HP5+ | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/bw-acros-100.apstyle` | The same, from Colour calibration's monochrome › Fuji Acros 100: Black and white › Acros 100 | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/natural-colour.apstyle` | The same, from Colour balance RGB's basic colorfulness › natural skin (`src/iop/colorbalancergb.c`): Natural colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/vibrant-colour.apstyle` | The same, from Colour balance RGB's basic colorfulness › vibrant colors: Vibrant colour | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/punchy.apstyle` | The same, from AgX's blender-like › punchy (`src/iop/agx.c`): Punchy | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/open-shadows-highlights.apstyle` | The same, from Tone equalizer's compress shadows/highlights › EIGF › medium (`src/iop/toneequal.c`): Open shadows and highlights | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `styles/lomo.apstyle` | The same, from Vignetting's lomo (`src/iop/vignette.c`): Lomo | GPL-3.0-or-later | `apertrust-library`'s `presets`, embedded with `include_str!` |
| `tool-photos/<tool>.jpg`, `tool-photos/photos.toml` | Apertrust's own renders, 480 × 320, of raws from discuss.pixls.us's Play Raw: each processing tool's header tooltip photo (decision 180). `photos.toml` gives each one's author, post, licence, raw and settings, and lists the tools without one; `tools/render-tool-photos.py` renders them from it; `CREDITS.md` credits them | The photos: CC BY-SA 4.0, each raw's licence, as `photos.toml` gives it; `photos.toml`: GPL-3.0-or-later | `apertrust-ui`'s `about`, embedded with `include_bytes!` and `include_str!` |
| `lensfun/` | lensfun's database, the version 1 snapshot darktable 5.8.0's macOS arm64 package ships in `Contents/Resources/share/lensfun/version_1`, its 56 XML files and `timestamp.txt` (1796670971) unchanged (below); `COPYING`, the CC BY-SA 3.0 legal code, from creativecommons.org's `legalcode.txt` | CC BY-SA 3.0 (decision 165) | `apertrust-op-lens`'s `lensfun`, which reads the XML files at run time from the package's resources, `lensfun/`, each checked against the SHA-256 its build script writes from here, and `apertrust-lensfun`'s tests, which read every file ([lens-lensfun.md](../docs/ports/lens-lensfun.md#the-database)) |
| `wb_presets.json` | darktable's `data/wb_presets.json` at master's 19b8bd7bcd, the commit White balance's processing follows (decision 27), which adds the OM System PEN to the reference release's file (blob e62d04040c, 4,582,230 bytes, SHA-256 e869cc4369bb7f6d16f9bb7a66f91085395e57272dcb35aa6190e59df7cf9681): the cameras' white balance presets, which began as UFRaw's table by Udi Fuchs and moved to JSON in darktable in 2022 | GPL-3.0-or-later, as darktable carries it (UFRaw's table GPL-2.0-or-later) | `apertrust-raw`'s `white_balance_presets.rs`, with `include_str!`, into the image context (decisions 24 and 27) |

A darktable file's row gives the darktable tag it was copied from, its git blob, its size in bytes and its SHA-256, which a test in the crate that embeds it holds, so a later release's file is a deliberate change.

## lensfun's database

The one exception to embedding: lensfun's database is under CC BY-SA 3.0, which GPLv3 does not take in, so it is shipped as files apart from the program, unmodified, and read at run time (decision 165; [lens-lensfun.md](../docs/ports/lens-lensfun.md#the-database)). Its files, as the package has them; the XML files together are 5,223,964 bytes, and their SHA-256 taken over them concatenated in name order is bb512dd94fbb294cdbda6da40b0be6f68c3cadb9a6ca36ded74977d0b4c2e19d. `COPYING`, the legal code, is 22,240 bytes, SHA-256 3f941b3b89cf7b8370ceb83cc76d2120d471b58735d8ca60238a751a48d7f72f. A test in `apertrust-op-lens` holds this section to the files and to the table its build compiles in.

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `6x6.xml` | 29284 | 362f65c154569c2ade3b4a26caf0f9abff9b95c42b268465c2c3f1981028ef67 |
| `actioncams.xml` | 17133 | 3ae126dddd6c088900f90819c93dbb3e6d0c88ac61f4db93c84b21df452b8c00 |
| `compact-canon.xml` | 246775 | 439dd0461a2cafe7d8e9812ac7a440efa72bf79ec8dd10adda99946c69e9a534 |
| `compact-casio.xml` | 6816 | d72a081e17cf298686d9c6e1e9db0cd2e4db811ef4b151c51ae153f15c43a9cd |
| `compact-fujifilm.xml` | 67833 | 6cf114f9e8ce33e292701d8057404f454e07aa79a07d1fee5e8a96bc2e3a8540 |
| `compact-kodak.xml` | 2031 | c051290a596d5b1db04b33ff822e33b29476476367c21fbf983a760ab46b6425 |
| `compact-konica-minolta.xml` | 13265 | ea0494fc573118dec5cdd3f450d12b07b8a5c53c2e5f6df9926ea331f6cf666f |
| `compact-leica.xml` | 9294 | d6301d904bb6eb78c337483581a0152962cc2c898eb58aead5d5cdc0f1a6f16c |
| `compact-nikon.xml` | 39891 | 61fa0310baa6cb854be4acfcb4f42c52f4a088bfd5d2d0aacd667df4d40015fb |
| `compact-olympus.xml` | 34349 | edd7690f8e23ca408598940adccf77ffc909eae790f2e343ae2a7cafcd86fd58 |
| `compact-panasonic.xml` | 70727 | 2881fb293b66a824d8d9776d607def51fb33b0f5e056b7a717c77ba3acec6070 |
| `compact-pentax.xml` | 6620 | 0d200c0fb347176c2176a6c45a562cda8c01d5753f610d237050c2e196546488 |
| `compact-ricoh.xml` | 18301 | ba43001079bf9507ba491dddbd7d36c7290624d118477f9bff27b5388eb1d7d3 |
| `compact-samsung.xml` | 13806 | 7fabafe3e25a418ff531ffffaa7c11863ab8a463720e24d4e9d353422e7fb21c |
| `compact-sigma.xml` | 2330 | 08120df55607c0953bd0daf1a689de37ff0c9627c79060b5697b5ee548283948 |
| `compact-sony.xml` | 126018 | 01cf8026666f10635796ecf88b557ff5e27c30e4b35a288a4edb87c5570244f1 |
| `contax.xml` | 1635 | 2148fe843a2ec89a28a01362dddae30ba754b376936b5008cd609331616e2f93 |
| `generic.xml` | 5123 | 4a295326dbdd899420e3feaee5dbcd800ccdde9017b93b8d6bd0fb858ded1e17 |
| `mil-canon.xml` | 247403 | 15bd6c37d86f7883533bb9e402b1a18563cb152103429e183e52637143c90062 |
| `mil-fujifilm.xml` | 213506 | 160e3f3fd4cce8a47f715b0bde701d3b14b7fb6996628b7771b55e41d89d8636 |
| `mil-hasselblad.xml` | 987 | 2cb710b716201d3d1cc54ee51138303c43ac92d08a3ac2bbffbe69c22484d3d3 |
| `mil-leica.xml` | 11560 | 051c31ac05d5cba5000305d9cb6b73f809e87f7105c0b8a7ea70b1efd139d01f |
| `mil-nikon.xml` | 187943 | 49ba6572e414bd3e9353ad14b8896974fee564bb37f50c3f4389d8de5fec3fe9 |
| `mil-olympus.xml` | 146952 | 120e558f514806f7be48f05d37b820a4b9b8db18c509e07cdca06b1e6ce23218 |
| `mil-panasonic.xml` | 298759 | 8cbb1cd7ecdf65d53618d0c93a9faf427af32eeeb8b8f173d7547efe61925968 |
| `mil-pentax.xml` | 1320 | 1f740150143b777057b3954daaa3171036c88e1abdfa12d3f5a6c4963f4c89be |
| `mil-samsung.xml` | 12925 | 9149bbe2592cba6fb2bd7a21c3b57f3b11275b601a54a2cedbf278bf8e6d2666 |
| `mil-samyang.xml` | 25927 | fad76dc65088e0539ea510fcedcf57793ce479f12e7eb507c15166e97019dba5 |
| `mil-sigma.xml` | 128758 | f1733cf0d5f85df1fc89f2a229148d6edc7b046ecb4c7964d50ed406e600e235 |
| `mil-sony.xml` | 274236 | a63578e81a09ec8d2708df6de3aaaa6b5b04aba832d37bdc7910dc885ace5553 |
| `mil-tamron.xml` | 107922 | 6bd35c35312a5fcbc8e820616d9148223923f14192cafaca6ec4141b12d8c39a |
| `mil-tokina.xml` | 957 | ba2bc58e87a4af2ead9aa0111a08f5daa4caacf615eb19a6a4e3516d69bd91c8 |
| `mil-zeiss.xml` | 19131 | a067f81c783e994a793a5c5ac1db3dff80d66282b2918e49af83735b849b6d23 |
| `misc.xml` | 177999 | bfb00b6f434ae6ba84ba11694bd39fd703f11ec4a50db1daf3f95145ecd9ec43 |
| `om-system.xml` | 45129 | fbe633c7318e0cfc4a10ec3bfc2a229f1335a38632da6ba688cb514bfe459481 |
| `rf-leica.xml` | 6636 | d1be897beca1a12270503c98aeac346d47671de640edb1b71e645dd4d70db7d3 |
| `slr-canon.xml` | 789267 | 72296fe96420b140a6f7e16b3cee59941423e9bedeff19412086cfbc4e56069f |
| `slr-hasselblad.xml` | 583 | c66fefb90c1e4c09e3f4e8ab56ee8328558f7a820552534adf65e9faedfde7e2 |
| `slr-konica-minolta.xml` | 47126 | 7e2700556a611c670e86cb71f0f8470457c17d17d8c8b1f784cc0feef300ef30 |
| `slr-leica.xml` | 375 | 5193b7be8e016db99eef2efc789546b5f3d4a052393533c9cf84232712bf8c09 |
| `slr-nikon.xml` | 550502 | 95e2581274aa0222aadf211c46f2cbfb01171038b6fc1f94dc581a3bfdee9e5f |
| `slr-olympus.xml` | 116492 | 644943849b354388f0d9f9d7e6e989ad62787558bbe71189fd1fb97b10448598 |
| `slr-panasonic.xml` | 362 | cb3a2f42759b08e10ce1c9b13b1ef84bac1ef1a4e915559221c938edf536cb40 |
| `slr-pentax.xml` | 209998 | b3e448e994086c688b21ba7061b537b0e656e3092b45762b77fcacf8a522f67d |
| `slr-ricoh.xml` | 2811 | c4baaae66dfbb95816ea1dd89fc19ea6a24b16c5a807056e629b3ff50b872a2b |
| `slr-samsung.xml` | 1051 | 69de6f648e62b2f1fc7586c36e707f497432bf32137f1414db8a755ae107dce1 |
| `slr-samyang.xml` | 16739 | 01c9a07c1a1f747b6798ad646b9fe77089abc0c67600c4d533409704880f14ba |
| `slr-schneider.xml` | 5810 | 620f704c599e76c4bd93791d2ad4ba601d46c9596903e8de662245f5176d6a23 |
| `slr-sigma.xml` | 444862 | 3827f1bb42ace1df7aa78a606dcec47570f9686ec389847ae8d32e3edbde09e6 |
| `slr-soligor.xml` | 517 | d9387f7f4cd37f6d89f4bf9a904d2de30b7c555ae2a49cdd65c7acd3ba9777fe |
| `slr-sony.xml` | 88755 | 640aec917d1392108fab308627e2cc74260fe8cb23227b544273993adab6f923 |
| `slr-tamron.xml` | 201841 | 5e007f4fde172b3710623a90f45440d59cbd0befaec67e43f2d8f707fb7daa47 |
| `slr-tokina.xml` | 91842 | 037390b1be08534d66ec6c106c837053b3f4e3998ddb3b7f982e7b56bbdb5c89 |
| `slr-ussr.xml` | 18741 | df5124813bd6a03b75807c3cfb3637fc71da971e2d26ea7ccfcba4649de08b78 |
| `slr-vivitar.xml` | 2100 | 853975ed7ac50c379b72483278f54ba7570f2b218f68e4c5be3b9671213e217e |
| `slr-zeiss.xml` | 14909 | 9b6ecda670c43c224d0b3541bab59190b06e86bf2380348664ccd4cc2d9ca9b5 |
| `timestamp.txt` | 10 | ba278bda078f34cc40b92786ead0e8d444fc8cc99f9ae5051db2125fdaa94a46 |
