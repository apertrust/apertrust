# 0157. Hue controls keep darktable's hue scales

## Context

Colour balance's wheels showed blue on a short arc while its Hue rows, on the design system's generic hue track, showed seven even hues, blue a sixth of the track. The two disagreed because a tool's hue is darktable's own parameter, in that module's own colour space, and the spaces place hues differently:

| Tool | Its hue |
| --- | --- |
| Colour balance | Filmlight Yrg's angle, turned 30° so red is at 0° (`CONVENTIONAL_DEG_TO_YRG_RAD`, `colorbalancergb.c:45`). Built on cone responses (LMS), so cyan and green take a wide arc and blue to violet a narrow one |
| Colour calibration | CIE Lch of the illuminant's xy |
| Colour equalizer | darktable UCS, its nodes at k·45° + 20° |
| AgX, and Sigmoid's rows of the same kind | A hue shift in HSV degrees: a shift, not a position |
| The Vectorscope | darktable's sRGB hue ring |

darktable 5.6.2's color balance rgb has no wheels; Colour balance's are its page of Apertrust's own ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)). The question is whether every hue control shares one scale or each keeps its tool's.

## Decision

**Every hue control keeps its tool's darktable hue scale, painted as darktable paints it.**

- **The value:** every Hue slider, wheel ring and hue axis holds its tool's darktable hue, its degrees the processing's own, so the readout matches darktable's numbers, its manual and imported edits.
- **The painting:** each is painted with the colours darktable puts at each value:
  - Colour balance's Hue rows and its wheels' rings by `paint_hue_sliders` (`colorbalancergb.c:1392-1408`), the ring at its stronger chroma (`chroma_track`'s end) at the same Yrg hue, so a hue sits at the same place on the row and on the ring;
  - Colour calibration's Hue row by `_update_xy_color`, the illuminant's colour at each hue (planned, #1985);
  - the Colour equalizer's, Primaries' and AgX's as their pages say ([colour-equalizer.md](../tools/colour-equalizer.md), [primaries.md](../tools/primaries.md), [agx.md](../tools/agx.md));
  - Sigmoid's hue shifts, the one departure, on AgX's tracks for the same sliders, since they move the primaries as AgX's do ([0146](0146-sigmoids-page-tones-and-colours.md); [sigmoid.md](../tools/sigmoid.md)).
- **No generic hue track for a tool's hue:** no tool's hue control is painted on an evenly spaced sRGB hue track. The generic `Track::Hue` goes once Colour calibration's row has its own (#1985).
- **The narrow arcs** are reached through the exact Hue row under each wheel and the slider's fine drag.

## Options considered

- **One even, perceptually spaced hue scale for every hue control,** converted to each tool's angle by a transfer. Not chosen: each tool's space differs, and AgX's and Sigmoid's hue rows are shifts, not positions; the readout's degrees would differ from darktable's numbers, its manual and imported edits; a curved transfer makes rule 15's exact round trip (`bind(unbind(p)) == p`, [0051](0051-importing-darktables-edits.md); [the tools' rules](../tools/README.md)) harder to hold; and it adds four transfers and their tests. To revisit after the migration, when Apertrust evolves on its own.
- **The generic even sRGB hue track,** as Colour balance's Hue rows had: paints each hue in the wrong place for the tool's space.

## Consequences

- Colour balance's Hue rows are painted on its own hue track (`Track::YrgHue`), its rings at the same hues (#1983).
- Colour calibration's Hue row gets its own painted track, after which `Track::Hue` is removed (planned, #1985).
- Each tool page with a hue control says its hue track follows this decision; a new tool's hue control is painted from its darktable module's own painting.
