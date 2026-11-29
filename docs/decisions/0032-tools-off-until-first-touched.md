# 0032. Tools off until first touched

## Context

darktable leaves most modules off on a new photo, and turning one on applies its defaults, which change the image: grain 25 %, soften's mix 50 %, vignetting's brightness and saturation −0.5, haze removal 0.2, local contrast's detail 125 %. Some operations, bloom and denoise among them, have no setting that leaves the image unchanged at all. How does a tool that darktable leaves off start, turn on and go off again, what does it keep while off, and how does that look, when the first pass mirrors darktable ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)) and a tool that is off must change nothing?

## Decision

**A tool darktable leaves off on a new photo is switched** (`ProcessingDefinition::switched`): off until a command writes one of its controls or turns it on, then on with darktable's defaults for every control not set, until the person turns it off, keeping its values (`Enable`, [0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md); the rocker at its header's start planned), or its reset turns it off and clears them. **A tool that is off is a no-op**, whatever values it holds, covered by an invariant test. A tool whose operation every photo runs is always on, untouched at its defaults ([0028](0028-tools-bound-to-operations.md)); `check::accept` refuses a switched tool over such an operation.

**On an image that is not a raw** (planned, [0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)), a tool over an operation every raw runs but darktable leaves off there, Exposure, Colour calibration, White balance, Highlight reconstruction and the tone mapper, is switched: whether a tool is switched follows the photo's kind, as darktable's `default_enabled` and its auto-applied presets follow it.

**From darktable:** `dt_iop_gui_changed` enables a module on every slider and combobox callback, without comparing values, so a click at the same value turns an off module on; its on/off button turns a module off keeping its parameters (`_gui_off_callback`); its history stores `enabled` with the parameters.

**The edit:** `ToolValues::enabled`, the tool's own state beside its values and marks, written in `.apxmp` version 1 as `apertrust:enabled="true"` on an on tool's entry, absent meaning off. A tool the person turns off keeps its values, written with `apertrust:enabled="false"` (0115); a value off its defaults with no `enabled`, which no build writes, is repaired on reading, as on with a warning. `enabled` on a tool this build does not switch, or holding anything but `true` or `false`, makes the photo view-only; builds before 0115 read `false` so too.

**Planning:** `edit::instances` plans an optional operation while a switched tool owning one of its parameters is on. It is bound with its values off its defaults, possibly none, so the operation runs at its own defaults, which `check::switched_defaults` holds equal to the tool's: on at darktable's defaults is darktable's new instance. A tool that is off is never bound, whatever it holds.

**Commands:**

- Any write of a control turns a switched tool on, whatever the value, with the values it kept for every control not written: `SetControl` on a control or a view's coordinate, `ApplyPreset`, their follow writes, and Auto and pickers when they come; a picker turned on turns its tool on as darktable's does, before any write ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)). A script turns a tool on at its defaults by setting a control to its default, or with `Enable`.
- `Enable { tool, on }` (0115) turns a switched tool on, with its kept values, or off, keeping them, one history step; refused on a tool the photo does not switch.
- `ResetControl` and `Keep` never turn one on, and leave an on tool on and an off one off.
- `ResetTool` clears its values and marks and turns it off; `Reset` turns every tool off.

**Reported:** `ToolState::enabled`, true for a tool not switched, but while the history's end lies before its default step and darktable leaves it off until its workflow applies it ([0078](0078-undo-redo-and-the-edits-history.md)), and for a switched one while on; `ToolState::edited`, whether a control differs from its default for the photo, the tool on or off (0115); `ToolState::switched`, whether the photo switches the tool (0115); `Values::edited` counting an on switched tool, and one off holding values.

**The panel shows it in the header's rocker** (planned, 0115): on, off, or fixed for a tool every photo runs, by shape and mark, never by colour alone, a click on it turning the tool on or off. The section's rows look as usual, at darktable's defaults or the values kept; no dimming. The header's reset is available while a control differs from its default, on or off. Until the rocker is built, the kept marker beside a changed control and the header's reset, available only while the tool is on, a control is off its default or a change is pending, are the only cues, and screen readers hear "Not applied" in the section's description while it is off (`section-not-applied`).

**Rows every switched tool's table has:** off renders as no edit, exactly, with any values it holds (0115); turned off and on again renders as before; on at darktable's defaults binds the operation's defaults exactly; the first step, the tool on at darktable's defaults, measured and reported without a bound; a move then `ResetTool` renders as no edit, a move then `ResetControl` as on at darktable's defaults; an older edit migrates to the parameters it bound. No row at zero.

**Old edits:** a tool that becomes switched raises its version, and its migration turns an old edit's tool on where a value was off the old defaults, writing those defaults where darktable's differ, and drops the values of one that rendered nothing, so each edit binds what it bound.

**Differences from darktable that remain:** a reset turns a tool off, where darktable's leaves it on; the tools every photo runs cannot be turned off, their rocker fixed, the history's end before a default step leaving one not applied only as darktable's history shows it (0078). Until the rocker is built (0115), no tool is turned off with its values kept, or on at its defaults, from the panel alone.

## Options considered

- A least-effect value as the untouched state, darktable's defaults a preset: bloom's strength 0 still blooms once another control moves, and denoise's 0 is out of range.
- An `on` control in no row: every list, mark and `--set` would show it as a value of the tool, where on and off is the tool's own state, set by `Enable`.
- On while the edit holds a value: on at its defaults and off would differ only by a value written at its default.
- Switched derived from the manifests: switches every tool at once.
- Turning on only for a value that moves: darktable does not, and a script could not turn a tool on at its defaults.
- Dimming an off tool's controls: it reads as disabled. darktable's power button and the other signs of the on state are weighed in [0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md).

## Consequences

- Built: Grain, Soften, Vignetting and Haze removal at darktable's defaults, each version 2 with its migration; Colour balance RGB, RGB primaries and the Tone equalizer switched at the defaults they have, version 2 too; the panel's reset and description; a test holding the switched tools to those darktable leaves off, every tool over optional operations but the Tone curve, which is to become RGB curve. Built with 0115: the off state with values kept, `Enable`, `ToolState::switched` and `edited`, and the off row with values. Planned: `apertrust-cli edit --reset TOOL`; the rocker and `edit --enable` and `--disable` (0115).
- Colour balance rgb, as in darktable, runs only while its tool is on, so an unedited photo has no gamut mapping darktable's lacks; its first step brings that mapping, measured and reported.
