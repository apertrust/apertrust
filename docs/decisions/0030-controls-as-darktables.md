# 0030. Controls as darktable's

## Context

A first-pass tool shows darktable's controls ([0029](0029-a-tool-is-darktables-page.md)). How far does each control follow darktable?

- What are its range and steps?
- Can it act on this photo?
- Which options does a choice list?
- What happens when another control moves its range?

A definition is static data, while darktable's widgets change with the photo and the module's values.

## Decision

**Every slider is darktable's, as its `gui_init` sets it:**

- The control's range is darktable's hard range in the units its slider shows (the params' `$MIN` and `$MAX`, times its factor, plus its offset).
- The row's track spans darktable's soft range (`Slider::soft`).
- Where darktable's parameters store more than its slider takes, as White Balance's coefficients store what Temperature and Tint give past 8, the control's range is what the operation holds and the row carries darktable's hard range (`Slider::hard`). A drag, a key and a typed value keep to it, a value past it shown as itself.
- Its digits are the row's decimals and its step is darktable's.
- A slider darktable's master gives a reciprocal step (`dt_bauhaus_slider_set_step_reciprocal`) steps `1 / value` by it, rounded to its decimals, `Slider::step_reciprocal`: White Balance's and Colour Calibration's Temperature by 1 mired ([0027](0027-both-of-darktables-white-balances.md)).

Each tool's page records them, and `testing::slider_differences`, run per tool, finds no difference. Widening a range raises no tool version; narrowing one does.

**Exposure is darktable's slider:** the control is `exposure.exposure`, its default the photo's (+0.7 EV on a colour raw, 0 on a monochrome one, plus a DNG's baseline exposure; 0 on an image that isn't a raw), over darktable's −18 to +18 EV with its track over −3 to +4 EV. Black level correction is an offset over the photo's own black, within darktable's ±1, its track over −0.1 to +0.1. A black that reaches the white the photo renders is put 0.01 below it, the margin darktable's `gui_changed` restores. So the kernel never divides by zero, and no control writes another.

**Availability: `ProcessingTool::available(control, values, image)`**, provided as true, recomputed by the session after every change from the tool's own values and the photo, and reported with each control (`ControlState::available`). A control is drawn disabled and keeps its value when:

- it can change nothing on this photo (Temperature and Tint without the camera's matrix);
- another control's value disables it (vignetting's width/height ratio while automatic ratio is on; colour calibration's adaptation while the illuminant is as shot in camera).

A pasted edit or a script never fails on it. Visibility stays data (`Row::When`); availability is the tool's code. The one exception is Exposure's two camera rows, Undo exposure compensation on a photo with no bias and Undo highlight protection where the camera held nothing back. They are hidden rather than drawn disabled, by the tool's `ProcessingTool::visible(control, image)`, read from the photo alone, as the photo opens and again where its decode's context replaces the metadata's, never from the values ([0088](0088-exposures-page-as-redesigned.md)). Every other control a photo cannot use, Temperature and Tint among them, stays drawn disabled; hiding another needs a decision of its own. Lens Correction's Lensfun rows are the other exception: while the database finds no camera or lens they stay live, as darktable 5.8.0 leaves them, and the tool's readout and warning line say that nothing is corrected ([0165](0165-the-lensfun-method-its-database-beside-the-program-and-the-lens-from-rawlers-exif.md)).

**A choice lists darktable's options for the photo: `ProcessingTool::options(control, image)`**, by default every option, gives a subset of the definition's, in its order (demosaic: Bayer's nine methods, X-Trans's seven, Bayer4's three, monochrome's one).

- The definition holds every option darktable lists on some photo, each with an id from its label, permanent from the first release ([0136](0136-ids-follow-the-interfaces-english-words.md)). A stored choice indexes the definition's list, never the photo's, so an edit means the same on every photo. Options darktable lists on no photo are left out.
- The session computes the list once as the photo opens, under `catch_unwind`, and reports it (`ControlState::options`); a panic or an inconsistent list gives every option, with a warning. Another option is refused (`EditError::NotListed`), in the session and the CLI alike.
- An option the edit holds but the photo does not list (from another photo) is kept, shown last, chosen and disabled, "Not available for this photo". It is rendered as darktable's darkroom renders it, through the operation's fallback or the binding's correction.
- A choice whose photo lists only the option it holds is unavailable, and a list draws it disabled. A choice listed per photo is a list, never segments. The exception is Exposure's Mode, a segmented switch whose Automatic is drawn disabled with its reason on an image that is not a raw. Unavailable that way, it draws the held option as anywhere and the others disabled rather than dimming whole ([0088](0088-exposures-page-as-redesigned.md)).

**A range may follow other controls: `ProcessingTool::range(control, values)`** gives a number's range, track and step for the tool's values, by default the definition's (AgX's Subject exposure, darktable's pivot, over Black point to White point, its step by darktable's `dt_bauhaus_slider_get_step`).

- It reads only the tool's values, never its own control's or the photo's. The session reports it (`ControlState::range`), recomputed after every change under `catch_unwind`.
- A command outside the current range is refused (`OutOfRange`). After every change a value its moved range leaves outside is clamped to the nearer end and stored in the same change, as darktable's bauhaus does; a moved soft range keeps the value and the track widens to show it.
- `check::clamp` is the one clamp the edit and the app share. Reading a saved edit clamps a value outside its range with a warning (`Edit::clamp_read`).

**A failing proposed bound** of a tool's invariant table stays unchanged in an `#[ignore]`d test, named and explained, until the maintainer decides; CI checks the parts that hold.

## Options considered

- Narrower first-pass ranges, or a control's unit changed into exact stops: departs from darktable's slider and render.
- darktable's coupling of Exposure and Black level, one writing the other: the result depends on the order controls were set.
- The renderer special-casing a tool's photo facts, or a declarative condition language: client code knowing a tool's rules, or a language that cannot state darktable's.
- Every option listed, those the photo lacks disabled: 16 of demosaic's 17 disabled on a Bayer raw.
- Rewriting a stored option the photo lacks, or dropping it: a write the user did not make.
- Darktable's own storage of the pivot as a fraction of the range: moves its exposure with the range.
- Loosening a bound to what was measured: decides a tolerance without the maintainer.

## Consequences

- Exposure is tool version 2: an edit's version 1 Exposure, which no release wrote, is left out with a warning.
- `check::sweep` holds every range finite, inside the definition's, with the default inside and one clamp pass enough.
- Open: a disabled control's tooltip saying why it is disabled.
