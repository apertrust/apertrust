# 0182. A level grid while the photo is rotated

## Context

A person rotating a photo is putting a horizon or an edge level or upright. The photo's own lines turn with the photo, so nothing on screen says what level is. The Toolbar's Guides ([0092](0092-the-toolbar.md), [0133](0133-the-viewer-bars-overlays-button.md)) are laid out on the photo, and a person who wants them while rotating has to turn them on and off by hand.

A grid level with the screen gives the eye what to judge against. It has to read on a bright photo and a dark one, stay out of the way of the photo and of the marks a person acts on, and come and go with the rotation itself.

## Decision

**A level grid shows over the photo:**
- while Rotate and Perspective's Rotation slider is dragged, by the pointer, by touch or in its popup, from the drag's first change to its release or the popup's cancel;
- for as long as Freehand rotation is on, not only during its drags.

A key step, a typed value and any other slider's drag, Rotate and Perspective's other sliders included, show nothing. The drag needs no other state than the one the app already holds for a slider popup's cancel, the tool and the control a gesture of `done: false` changes is under way on.

**What it is:**
- square cells of 38 points (`overlay.level_grid_pitch`), the same at every zoom and photo size, with a line through the photo area's centre each way;
- level and upright with the screen, never turned with the photo;
- cut to the photo area the Viewer shows;
- the on-photo overlay's line, its white over its black ([gui.md](../gui.md#on-photo-overlays)), thinner than a mark's: white 0.6 points over a black 1.8 points wide (`overlay.level_grid_line` and `overlay.level_grid_halo`), at the Guides' opacity (`overlay.guide_opacity`), so the photo shows through.

**Freehand rotation declares it** in its `AdjustDef` (`level_grid`), as a photo mode already names its guides ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). The Rotation slider's drag is named in the app, by the tool's id and the control's.

**The Guides and the grid are never drawn together.** While the grid shows, the Toolbar's Guides, and Crop's frame guides, are not drawn, and they come back when the grid goes. The grid is not an eleventh Guide type: those are laid out on the photo and turn with nothing, and a person chooses them; the grid comes with the rotation and goes with it.

## Options considered

- **Dark lines:** a dark line is the usual grid over a photo, but it vanishes on a dark photo, where a grid is needed as much. The overlay's white over black reads on both.
- **Both drawn:** the Guides with the grid put two sets of lines over the photo, and the Guides' would compete with the grid's, which is the one that says what is level.
- **The grid as an eleventh Guide type:** a person would choose it and turn the Guides on to see it, and it would show for every tool, not while rotating.
- **Turned with the photo:** it would say nothing about what level is.
- **A pitch in photo pixels:** the cells would grow and shrink with the zoom and the photo's size, and a photo at Fit would show a few large cells or many small ones.
- **A grid for a key step or a typed value too:** those change the rotation once and leave, so a grid would flash and go.

## Consequences

- **The design system:** `apertrust_ui::level_grid` places and strokes the lines, and the overlay's sizes get the three tokens in every theme.
- **The tools' declaration:** `AdjustDef::level_grid`, true for Freehand rotation alone.
- **The app:** `App::level_grid` says whether it shows, and `App::guides_drawn` where the Guides are drawn, none while it does. The Viewer draws it over the photo area, under the photo mode's marks.
- **The documents:** [gui.md](../gui.md#on-photo-overlays), [rotate-and-perspective.md](../tools/rotate-and-perspective.md) and [cursors.md](../cursors.md) say what it is and when it shows.
