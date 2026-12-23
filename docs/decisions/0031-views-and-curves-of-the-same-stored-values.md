# 0031. Views and curves of the same stored values

## Context

darktable draws some stored values twice: White Balance's coefficients as temperature and tint, colour calibration's illuminant as hue and chroma, the tone equalizer's bands as sliders and as a curve. Some of its controls write others to keep one quantity consistent. And a curve row must draw the curve its operation renders, not straight lines between points. How does a panel drawn from definitions do this with nothing stored twice and no maths in the app?

## Decision

**A lossless view is a second row** over the same stored values: an exact, invertible change of coordinates the tool gives as pure methods of `ProcessingTool`, `view` (the coordinates from the stored values) and `unview` (back).

- A coordinate is addressed like a control: `SetControl`, `ResetControl` and `Keep` take it, the session holding the view's other coordinates through a gesture (`edit::Held`) and reporting every view's coordinates with the values (`CoordinateState`).
- Nothing is stored under a coordinate's id. Marks and reset belong to the stored controls; once every coordinate is back at its default, the stored values are reset exactly.
- A view may have fewer coordinates than controls (temperature and tint over three coefficients), writing the controls as darktable's GUI does, normalised, and may read the camera through the photo's image context.
- While a change is pending, the app shows the view's controls and coordinates as the session will, through the tool's own `view` and `unview`.
- Built: White Balance's temperature and tint, Colour Calibration's hue and chroma ([0027](0027-both-of-darktables-white-balances.md)).

**The tone equalizer's graph** (on its page, one of two views of the bands beside their sliders, chosen by the Show as switch, [0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)) shows the nine bands themselves on their own axes, the identity view. It is a custom row naming the band controls (`Widget::Equalizer`), with no coordinates of its own. A drag sends `SetControl` on the bands and its release ends the gesture on each band moved, sent together as one `Step { source: You }`, so a drag is one history step; a reset of the nine bands is one `Step` too ([0078](0078-undo-redo-and-the-edits-history.md)). The colour equalizer's graph of a curve's nodes (`Widget::HueCurve`) is the same kind of view, one of two views of the nodes beside their sliders, chosen by the Show as switch, opening in the graph as darktable's default layout does. Colour Balance's wheels (`Widget::ColourWheels`, planned) are a third, its Colour grading tab's second view of its twelve wheel controls, a point's drag one `Step` on a wheel's hue and chroma ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)). `ProcessingDefinition::check` allows these widgets alone as such a second row, so a control named twice by mistake is still refused.

**Curves drawn as rendered: `ProcessingTool::curve(control, values)`**, provided as `None` (straight lines), returns the curve a curve row or band graph draws, from the tool's own values, pending ones included, so the curve follows a drag with no round trip. It runs on the CPU to draw, never to process a pixel. The tone equalizer's curve comes from the fit `apertrust-color` shares between the operation's setup and the graph (`tone_equalizer`), `None` where the fit fails, drawn in the warning colour. A drag settles the bands on it after each step, as darktable's does. `ProcessingTool::curve_width(control, values)` gives the width σ of its Gaussians, how far a drag reaches, darktable's √2 by default. The colour equalizer's curve is the operation's periodic RBF, from `apertrust-color` too (`colour_equalizer`); `ProcessingTool::curve_offset` places its first node, Range shift, and `ProcessingTool::curve_paint` gives the colours behind it.

**A curve control stores every point, its ends included,** as darktable stores its nodes, and the binding passes them on unchanged. Each curve starts with two points, at (0, 0) and (1, 1), stored like the rest and movable like the rest, so an end lifts black or lowers white as darktable's end nodes do. Curves' curves hold 2 to 20 points, `rgbcurve`'s nodes, x strictly increasing and at least 0.0025 apart (darktable's `DT_IOP_RGBCURVE_MIN_X_DISTANCE`), each coordinate 0 to 1. An end is never removed: a double-click on it resets it to its corner, as darktable's right-click on an end node does (`rgbcurve.c:1406-1416`), so a curve always keeps two points. Curves draws darktable's graph, with its compensate middle grey and graph scale ([curves.md](../tools/curves.md)). Built, with Curves.

**Follow writes: `ProcessingTool::follow`.** Where darktable's GUI writes other parameters with a control to keep one quantity consistent, the tool gives those writes, pure. The session applies them in the same change and history step (`Edit::follow`), never rewriting the control the command set but where the definition declares it ([0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)). A wrong one refuses the change whole (`EditError::FollowFailed`). Controls set the same quantity last-wins, as two views of one value do. A preset row's option takes none: it writes every control itself (`ProcessingTool::preset`). There are two exceptions:

- An option that turns a picker on (`PresetRow::pickers`) writes nothing and leaves the writing to the pick.
- A row that declares `PresetRow::follows` has options that take the follow writes of each control whose value they changed, after them, in the same change. A write that leaves a value as it was takes none, as darktable's callback for Crop's aspect sets the frame at it (`crop.c:1035`, `:1071`; built, Crop's Aspect).

darktable's session memory is not mirrored, but for White Balance's user-modified coefficients ([0027](0027-both-of-darktables-white-balances.md)).

## Options considered

- The renderer converting stored values for a view: leaves scripts and remote clients without temperature and tint.
- Storing a view's coordinates: stores the light twice.
- The tone equalizer's graph as a view whose nine coordinates are the bands: nine coordinate ids beside nine controls of the same values.
- The session sampling the curve and reporting it: a pass and a readback per change, lagging a drag.
- A declarative interpolation in the definition, evaluated by the app: moves the operation's maths into the app.
- Ends fixed at (0, 0) and (1, 1), not stored, the binding adding them: a darktable edit with a moved end would not import, and its value would not survive the round trip ([0051](0051-importing-darktables-edits.md)). Black and white could not be set on the curve, as darktable's can.
- Every control independent: a temperature move would keep "as shot to reference", a state darktable never reaches.

## Consequences

- A remote client cannot call `curve`, `view` or `follow`; it gets them with the description of the tools for remote clients, still to design.
- The app calls every tool method guarded, so a panic draws no curve and moves nothing.
