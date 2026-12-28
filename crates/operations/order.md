# Operation order

Every built operation's slot, in pipeline order: the stage it reads and its number (decisions 21 and 22), and an operation's second slot, where its tool may move it, in a row of its own after its first, marked so (decision 151), whether an unedited photo runs it, its place in darktable's v5.0 order (`src/common/iop_order.c`, `v50_order`), and the tool that drives it, of the first pass's tools, darktable's (decision 2, [tools/README.md](../../docs/tools/README.md)). The rules for choosing a slot are in [engine.md, Order](../../docs/engine.md#order).

`crates/operations/tests/order.rs` reads this table and holds every built-in operation's manifest to it, so it changes with the manifests. It lives beside the test, in the crate, so that nothing under `docs/` is read by code and every edit to the documentation skips the code's checks (decision 70); an edit here runs them.

| Operation | Slot | On an unedited photo | darktable, v5.0 | Driven by |
| --- | --- | --- | --- | --- |
| rawprepare | raw 1 | yes | 1 | Raw black/white point |
| temperature | raw 3 | yes | 3 | White balance, darktable's white balance module (decision 27) |
| highlights | raw 4 | yes | 4 | Highlight reconstruction |
| demosaic | raw 8 | yes | 8 | Demosaic |
| lens | camera RGB 13 | no | 13.0, after denoise (profiled), before chromatic aberrations and haze removal | Lens correction |
| hazeremoval | camera RGB 14 | no | 14.0, after lens correction and chromatic aberrations, before rotate and perspective | Haze removal |
| ashift (rotate and perspective) | camera RGB 15 | no | 15.0, after haze removal, before orientation; at no correction it runs no pass and leaves the plan, as darktable copies its input | Rotate and perspective |
| flip (orientation) | camera RGB 16 | yes | 16; at no rotation it runs no pass and leaves the plan, as darktable disables its piece | Orientation |
| exposure | camera RGB 21 | yes | 21 | Exposure |
| toneequal | camera RGB 24 | no | 24.0, before crop and colorin | Tone equalizer |
| crop | camera RGB 24.5 | no, as in darktable (decision 32) | 24.5, after the tone equalizer, before colorin; a window keeping the whole input leaves the plan | Crop |
| colorin | camera RGB 28 | yes | 28 | Input colour profile |
| channelmixerrgb (colour calibration) | working space 28.5 | yes | 28.5, first of its group | Colour calibration, its Adaptation and Mixer tabs included (decision 27) |
| primaries | working space 28.9 | no, as in darktable | 28.5, last of its group | RGB primaries |
| colorequal | working space 41.2 | no | 41.2, after colorbalance, before color balance rgb | Colour equalizer |
| colorbalancergb | working space 41.5 | no, as in darktable (decision 32) | 41.5 | Colour balance |
| rgbcurve | working space 42 | no | 42.0, before rgb levels and the tone mappers | Curves, while it works on Captured light, its default |
| rgblevels | working space 43 | no | 43.0, after rgb curve, before the tone mappers | Levels, while it works on Captured light, its default |
| tones | working space 44.5 | no | none: Apertrust's own (decision 131), after rgb levels (43) and before sigmoid (45.3) | Tones (decision 131) |
| sigmoid | working space 45.3 | no | 45.3, before agx | Dynamic range, while Sigmoid is its method (decision 142) |
| agx | working space 45.5 | yes | 45.5 | Dynamic range, while AgX is its method (decision 142) |
| filmicrgb | working space 46 | no | 46.0, after agx | Dynamic range, while Filmic is its method, once ported (decision 142) |
| rgbcurve (second slot) | working space 46.2 | no | none: after the tone mappers, where darktable's legacy order placed rgb curve (50.5) | Curves, while it works on Final tones (decision 151) |
| rgblevels (second slot) | working space 46.3 | no | none: after the tone mappers and rgb curve's second slot, where darktable's legacy order placed rgb levels (50.2) | Levels, while it works on Final tones (decision 151) |
| bilat (local contrast) | display 54 | no | 54 | Local contrast, planned (Phase 3) |
| bloom | display 61 | no | 61 | Bloom, planned (Phase 3) |
| grain | display 65 | no | 65 | Grain |
| soften | display 66 | no | 66 | Soften |
| vignette | display 68 | no | 68 | Vignetting |
| colorout | display 70 | yes | 70 | Output colour profile |
