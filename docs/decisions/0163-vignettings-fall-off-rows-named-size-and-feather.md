# 0163. Vignetting's fall-off rows named Size and Feather

## Context

In the first pass a darktable tool keeps darktable's controls under darktable's labels ([0029](0029-a-tool-is-darktables-page.md), [0030](0030-controls-as-darktables.md)), unless its page is decided as Apertrust's own ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Vignetting's first two rows, darktable's fall-off start and fall-off radius, name how the module is built, not what the row does to the photo.

## Decision

**Vignetting's first two rows are Size and Feather.**
- **Size** (`size`, the parameter `scale`) is how far from the centre the vignette begins.
- **Feather** (`feather`, the parameter `falloff_scale`) is how wide the fade from the photo to the vignette is.

Both are in percent of half the photo, as darktable's are. Their tooltips say what the row does to the photo: Size's is "How far from the centre the vignette starts. Raise it to keep more of the photo clear."

**The rest of the page stays darktable's:** its other controls, their labels in British spelling, their order and the plain group Position / form.

**No migration:** the ids follow the labels and are renamed in the same change, with no tool version ([0136](0136-ids-follow-the-interfaces-english-words.md)), since there has been no release.

## Options considered

- **darktable's labels:** they say how the fade is built, and "fall-off radius" reads as a radius where the row is a width.
- **A page of Apertrust's own:** the rest of the page already reads plainly, so only the two rows change.
- **Feather alone, Size kept as fall-off start:** a pair named one plain way and one technical way.

## Consequences

- `crates/tools/src/processing/vignetting.rs`, the locales, Lomo's preset and style, and [tools/vignetting.md](../tools/vignetting.md) use Size and Feather.
- [tools/README.md](../tools/README.md) lists Vignetting among the darktable tools that differ from darktable's page.
