# 0123. The warp interpolator, a setting

## Context

Every warp samples its input with darktable's warp interpolator ([0016](0016-geometry-for-operations-that-move-pixels.md)): rotate and perspective, lens correction, and later liquify. darktable chooses it by a preference, "pixel interpolator (warp)" (`plugins/lighttable/export/pixel_interpolator_warp`, `data/darktableconfig.xml.in` 2670 at the reference release). It lists bilinear, bicubic and lanczos2, and bicubic is the default. `dt_interpolation_new(DT_INTERPOLATION_USERPREF_WARP)` looks the name up in darktable's whole table. So a configuration naming lanczos3 gets it, and darktable's test 0112 does.

A preference of the computer changes how an edit renders. That goes against the principles' "an edit looks the same on every computer". darktable's tests render with each of the four, so the golden cases need every one, whatever Apertrust offers a person. Where does the choice live, which interpolators are offered, and who reads it?

## Decision

**A setting, `processing.warp_interpolator`**, in the settings schema's `[processing]` table:

- **Its options:** `bilinear`, `bicubic`, `lanczos2` and `lanczos3`, all four, under darktable's words ("Pixel interpolator (warp)"; Bilinear, Bicubic, Lanczos2, Lanczos3). darktable's preference lists the first three; its configuration accepts lanczos3 by name.
- **Its default:** `bicubic`, darktable's.
- **Its row:** on Settings › Processing, a list with a tooltip of Apertrust's own. The tooltip names the warps that read it, Rotate and Perspective and Lens correction, and the four choices. It adds that Lanczos3 can ring, with light and dark halos at hard edges. darktable's long description is not used: it names cropping and final scaling, which do not read the setting here, and lists three choices. A change applies at once. `--conf processing.warp_interpolator=…` sets it for one run, and its row is then disabled, as every row is ([0043](0043-settings-and-apertrusts-folders.md)).
- **One value for every warp:** the session reads it into every plan's `ImageContext::warp_interpolator`, the viewport's, an export's, a thumbnail's and a still's; `apertrust-cli` reads it from `settings.toml` and `--conf`; the golden harness sets it from each case's darktable settings and never reads `settings.toml`. A warping operation's `prepare` and `Geometry` take it from the context alone, so its margin in `input_region` and its kernel's taps agree.
- **What it means for the quality bar:** a photo renders the same on every computer with the same setting, and differently where the setting differs, as darktable's does, and as an export renders by its own settings. The setting's description says so. The edit does not store it.
- **A change** re-plans the viewport. Every warping geometry's key moves with it, since it is in its uniforms and its region's margin, so the edit cache restarts at the first warp; a plan with no warp keeps its keys. Rendered thumbnails and stills made with another interpolator stay until they are made again, as for any setting that changes a render.
- **The interpolators** are darktable's four `maketaps`, its upsampling kernel and its mirror, in one Slang module of `apertrust-color` with their Rust restatement, shared by rotate and perspective and lens correction ([0065](0065-names-and-crates.md)); `docs/ports/ashift.md` restates them.

## Options considered

- **Bicubic fixed, no setting:** every computer the same, but darktable's tests 0110 to 0112 and a person who prefers sharper or softer warps are left out, and darktable's preference has no place.
- **darktable's three listed, lanczos3 for the golden harness alone:** hides an interpolator the engine has and darktable's configuration accepts, for no gain.
- **The interpolator stored in the edit:** the same edit would then render the same everywhere. But darktable stores none, so an edit imported from darktable or exported to darktable-cli would disagree with the preference it renders by. Each warping tool would also need a row for it.
- **Each warping tool reading the setting itself:** two readers of one value, which could disagree within one plan.

## Consequences

- `data/settings.schema.toml` gains `[processing.warp_interpolator]`, owned by the engine; `docs/settings.md` lists it and `docs/gui.md` the Processing page's row (rotate and perspective's sub-issue 16, #525).
- `apertrust-plugin` gains `ImageContext::warp_interpolator`, with rotate and perspective's setup (sub-issue 6, #515); `apertrust-color` the interpolators (sub-issue 5, #514).
- The session, the CLI and the golden harness set it; `docs/engine.md` (Geometry, Interpolation) describes it.
- Lens correction's port reads the same value ([0025](0025-lens-correction.md)).
