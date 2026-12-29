# 0032. Tools off until first touched

## Context

darktable leaves most modules off on a new photo, and turning one on applies its defaults, which change the image: grain 25 %, soften's mix 50 %, vignetting's brightness and saturation −0.5, haze removal 0.2, local contrast's detail 125 %. Some operations, bloom and denoise among them, have no setting that leaves the image unchanged at all. How does a tool that darktable leaves off start, turn on and go off again?

- What does it keep while off?
- How does that look?

The first pass mirrors darktable ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and a tool that is off must change nothing.

## Decision

**A tool darktable leaves off on a new photo is switched** (`ProcessingDefinition::switched`). It is off until a command writes one of its controls or turns it on. Then it is on with darktable's defaults for every control not set. The person turns it off with `Enable` ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md), which the rocker at its header's start sends), keeping its values, or its reset turns it off and clears them. **A tool that is off is a no-op**, whatever values it holds, covered by an invariant test. It adds nothing of its own. `check::accept` refuses a switched tool over an operation an unedited photo runs.

**The other two kinds are darktable's too** ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). A tool darktable has on by default or its workflow turns on, with an on/off button, is **on by default**. Such tools are White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and the tone mapper. A tool on by default is untouched at its defaults ([0028](0028-tools-bound-to-operations.md)). `Enable` turns it off with its values kept, its operations then skipped as darktable's pipe skips a module off. Its reset turns it back on, as darktable's reset does. Highlight Reconstruction is off by default on a raw with no clipped photosite, its photo's default ([0174](0174-a-tools-default-on-state-per-photo-highlight-reconstruction-off-where-nothing-is-clipped.md), planned).

A tool darktable gives no on/off button is **always on** (`ProcessingDefinition::always_on`, darktable's `hide_enable_button`). Such tools are Raw Black/White Point, Demosaic, Input Colour Profile and Output Colour Profile. An always-on tool is untouched at its defaults and never off.

**On an image that is not a raw** (planned, [0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)), a tool over an operation every raw runs but darktable leaves off there is switched. Such tools are Exposure, Colour Calibration, White Balance, Highlight Reconstruction and the tone mapper. A tool's kind follows the photo's, as darktable's `default_enabled`, `hide_enable_button` and its auto-applied presets follow it.

**From darktable:**

- every module is off until it sets `default_enabled` (`dt_iop_load_module_by_so`, `src/develop/imageop.c:382`) or an auto-applied preset turns it on;
- `dt_iop_gui_changed` enables a module on every slider and combobox callback, without comparing values, so a click at the same value turns an off module on;
- its on/off button turns a module off keeping its parameters (`_gui_off_callback`);
- its history stores `enabled` with the parameters.

**The edit:** `ToolValues::enabled`, the tool's own state beside its values and marks, written in `.apxmp` version 1 as `apertrust:enabled="true"` on a switched tool's entry while on, absent meaning off. A tool the person turns off keeps its values, written with `apertrust:enabled="false"` (0115); a value off its defaults with no `enabled`, which no build writes, is repaired on reading, as on with a warning. A tool on by default writes `false` while off, at its defaults or not, absent meaning on (0115). Planned: on a photo that sets it off by default, absent means that default, off, and it writes `true` while on ([0174](0174-a-tools-default-on-state-per-photo-highlight-reconstruction-off-where-nothing-is-clipped.md)). `enabled` on an always-on tool, or holding anything but `true` or `false`, makes the photo view-only; builds before 0115 read `false` so too, and builds before its step 115.5 any `enabled` on a tool they do not switch.

**Planning:** `edit::instances` plans an optional operation while a switched tool owning one of its parameters is on, but for a tool that runs nothing at its defaults, Levels ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)). It is bound with its values off its defaults, possibly none, so the operation runs at its own defaults, which `check::switched_defaults` holds equal to the tool's: on at darktable's defaults is darktable's new instance. A tool that is off is never bound, whatever it holds; a tool on by default that is off leaves each operation it owns a parameter of out of the plan ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)).

**Commands:**

- Any write of a control turns a switched tool on, and a tool on by default that is off, whatever the value, with the values it kept for every control not written: `SetControl` on a control or a view's coordinate, `ApplyPreset`, their follow writes, and Auto and pickers when they come; a picker turned on turns its tool on as darktable's does, before any write ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)). A script turns a tool on at its defaults by setting a control to its default, or with `Enable`.
- `Enable { tool, on }` (0115) turns a switched tool on, with its kept values, or off, keeping them, one history step. It is refused on an always-on tool alone (`AlwaysOn`), a tool on by default turned off and on as a switched one.
- `ResetControl` and `Keep` never turn one on, and leave an on tool on and an off one off.
- `ResetTool` clears its values and marks and turns a switched tool off, and a tool on by default on; `Reset` turns every switched tool off and every tool on by default on. Planned: a tool its photo sets off by default is reset to that default, off ([0174](0174-a-tools-default-on-state-per-photo-highlight-reconstruction-off-where-nothing-is-clipped.md)).

**Reported:**

- `ToolState::enabled`, whether the tool renders:
  - a switched tool while on;
  - a tool on by default, but while it is off or the history's end lies before its default step and darktable leaves it off until its workflow applies it ([0078](0078-undo-redo-and-the-edits-history.md));
  - an always-on tool where the photo runs it;
- `ToolState::edited`, whether a control differs from its default for the photo, the tool on or off (0115);
- `ToolState::always_on`, whether the tool is always on for the photo (0115);
- `Values::edited` counting an on switched tool, one off holding values, and a tool on by default that is off.

**The panel shows it in the header's rocker** (0115): on, off, or fixed for an always-on tool, by shape and mark, never by colour alone, a click on it turning the tool on or off. The section's rows look as usual, at darktable's defaults or the values kept; no dimming. The header's reset is available while a control differs from its default, on or off. Screen readers hear the state on the rocker.

**Rows every switched tool's table has:**

- off renders as no edit, exactly, with any values it holds (0115);
- turned off and on again renders as before;
- on at darktable's defaults binds the operation's defaults exactly;
- the first step, the tool on at darktable's defaults, measured and reported without a bound;
- a move then `ResetTool` renders as no edit, a move then `ResetControl` as on at darktable's defaults;
- an older edit migrates to the parameters it bound.

No row at zero. A tool on by default's table has the rows every table has and its off rows:

- off renders as the default pipeline without its operations, exactly, with any values it holds ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md));
- turned off and on again renders as before;
- its reset when off renders as no edit (0115).

**Old edits:** a tool that becomes switched raises its version. Its migration turns an old edit's tool on where a value was off the old defaults, writing those defaults where darktable's differ, and drops the values of one that rendered nothing, so each edit binds what it bound.

**Differences from darktable that remain:** a switched tool's reset turns it off, where darktable's reset turns the module on. The rocker at the header's start (0115) turns a tool off with its values kept, and on, at its defaults if it holds none, from the panel alone.

## Options considered

- A least-effect value as the untouched state, darktable's defaults a preset: bloom's strength 0 still blooms once another control moves, and denoise's 0 is out of range.
- An `on` control in no row: every list, mark and `--set` would show it as a value of the tool, where on and off is the tool's own state, set by `Enable`.
- On while the edit holds a value: on at its defaults and off would differ only by a value written at its default.
- Switched derived from the manifests: switches every tool at once.
- Turning on only for a value that moves: darktable does not, and a script could not turn a tool on at its defaults.
- Dimming an off tool's controls: it reads as disabled. darktable's power button and the other signs of the on state are weighed in [0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md).

## Consequences

- Built:
  - Grain, Soften, Vignetting and Haze Removal at darktable's defaults, each version 2 with its migration;
  - Colour Balance, Primaries and the Tone Equalizer switched at the defaults they have, version 2 too;
  - the panel's reset and description;
  - a test holding the switched tools to those darktable leaves off, every tool over optional operations.
- Built with 0115:
  - the off state with values kept, `Enable`, `ToolState::edited`, and the off row with values;
  - the three kinds, `ProcessingDefinition::always_on`, `ToolState::always_on`, a tool on by default turned off and its off rows (step 115.5);
  - the rocker at its header's start (step 115.3);
  - `tool-<tool>-enable` and the History tab's rocker (0115).
- Planned:
  - Curves switched from its first version, as darktable leaves rgbcurve off on a new photo (no `default_enabled`, no auto-applied preset);
  - `apertrust-cli edit --reset TOOL`;
  - `edit --enable` and `--disable`.
- Colour Balance rgb, as in darktable, runs only while its tool is on, so an unedited photo has no gamut mapping darktable's lacks; its first step brings that mapping, measured and reported.
