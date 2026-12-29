# 0173. A tool's defaults for a photo read its operations' defaults

## Context

A tool's defaults for a photo decide what an edit keeps. A value equal to its default is untouched and follows each photo; a value off it is kept and goes with the edit ([0028](0028-tools-bound-to-operations.md), [0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)). `ProcessingTool::defaults(image)` worked them out from the image context alone, since `apertrust-tools` reaches no operation crate (28). Where an operation's own defaults come from the photo, the tool restated them from the same context, as Crop restates a DNG's user crop.

Lens Correction's Lensfun method is the first whose operation works its defaults out from more than the context. `reload_defaults` in `apertrust-op-lens` looks the camera and the lens up in lensfun's database ([0165](0165-the-lensfun-method-its-database-beside-the-program-and-the-lens-from-rawlers-exif.md)) for the camera's crop factor, a fixed lens's name, the lens's type as the target geometry and the automatic scale. The tool gave the EXIF's values, so for a photo whose camera and lens the database lists:

- the tool on at its defaults did not bind the operation's defaults, and `check::switched_defaults` failed ([0032](0032-tools-off-until-first-touched.md));
- a value set by hand equal to the EXIF's, Scale 1.0 or Rectilinear on a fisheye, was not kept, and the photo rendered the operation's automatic scale or the lens's own projection in its place.

The session already resolves every operation's `defaults(image)` over its schema into `Base`, which each binding reads (28).

## Decision

**`ProcessingTool::defaults(&self, image: &ImageContext, base: &Base) -> Controls`.** A tool's defaults for a photo read its operations' defaults from `base`, the same `Base` its binding gets. A control whose default its operation works out from more than the image context takes the operation's value from `base`, mapped back to the control through the tool's own binding (`mapping::unbind`). Every other control keeps the default the tool gives from the context.

- **One `Base` a photo.** The session builds it with `Base::new(operations, image)` in the open's job, off the engine thread, holds it on the open photo (`Open::base`), and builds it again where the decode's image context replaces the metadata's. Every tool's defaults, binding, values report, history description, style and batch change on that photo reads it. `edit::instances_over(edit, operations, tools, image, base)` turns an edit into instances over it. `edit::instances` builds a `Base` of its own for callers that hold none: the export's preview and the tests.
- **Other clients.** The app takes a tool's defaults from the session's values report (`ToolState`'s defaults) and never calls `defaults` itself. The CLI, which links the operations, builds a `Base` for its photo where it builds the image context. `check::switched_defaults` and the tools' other checks build one over the operations they are given.
- **`off_values(values, image, base)`**, a tool's values while off, reads the same `base`, since its provided body is the defaults.
- **Lens Correction.** `lensfun::defaults` reads `camera`, `lens`, `crop`, `target_geom` and `scale` of `lens` from `base`. Focal length, aperture and distance stay the EXIF's, which the operation gives as they are, and so does every control where `base` holds no `lens` or a value no option of the control holds, as a lens of unknown type. The gate that keeps Lensfun database from applying stays until the lens list rows land; `Ungated`'s defaults equal the operation's.
- **Every other tool** keeps the defaults it gives now and ignores `base`.

## Options considered

- **The operation's computed values** (`Operation::computed`, [0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)) as the defaults: they arrive only after a render, so what counts as kept would change after the photo's first frame.
- **A flag on a control that it follows its operation:** "default" would gain a second meaning, a control at its default that binds another value.
- **The database's results in the image context:** one operation's lookups would sit in the context every operation and tool reads.

## Consequences

- Every implementation of `defaults` and `off_values` takes `base`. A tool that restates an operation's default from the context (Crop's margins, White Balance's coefficients, Raw Black/White Point's levels, Highlight Reconstruction's clipping threshold) may read it from `base` instead; each is its own change.
- The engine's `Edit` methods that read a tool's defaults (`set_control`, `clamp`, `follow`, `pick` and the rest) take the photo's `base`. `history::Described` no longer builds a `Base` of its own.
- The open's job builds every operation's defaults once for the photo; a values report, a history description and a binding no longer build them each time.
- A value set by hand is stored whatever the base, and only its binding is compared with the base's default: reopened where the base differs, as with or without lensfun's database, it still binds, and a value never set follows the new base.
- Lens Correction's N1 holds `check::switched_defaults` on a photo whose camera and lens the database lists, and N16 holds Scale and Target geometry set by hand to the EXIF's values as kept and bound (`docs/tools/lens-correction.md`, Invariants).
