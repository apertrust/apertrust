// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! Apertrust's tools (architecture decisions 4 and 28): what the user edits with. A
//! tool is one editing task, as the tools README lists them (`docs/tools/README.md`),
//! with its controls, its tabs and maybe Auto; an operation is one of the engine's
//! algorithms. A tool implements [`ProcessingTool`]:
//!
//! - its [`ProcessingDefinition`], static data: the controls an edit stores apart from the
//!   rows a panel draws them in, and no text, since every word is a message id that follows
//!   from the ids ([`messages`]);
//! - its defaults for a photo, the definition's unless they come from the photo, and
//!   whether each control can change anything on it while the tool's values stand;
//! - the operation parameters it owns, each owned by one tool only ([`check`]);
//! - its binding: a pure function from its own values, the photo's image context and
//!   [`Base`], each operation's defaults for the photo, to the parameters it sets,
//!   through transfer functions that carry their derivatives ([`transfer`]);
//! - its colour pickers, and what each makes of a reading of the photo ([`pick`]);
//! - migrations from the values an earlier version saved.
//!
//! The engine's session runs the bindings: every client sends tool values, and the
//! session turns them into operation parameters, so the app, the CLI and MCP see the same
//! tools. This crate depends on the operation interface, the shared colour maths and
//! the settings part of `apertrust-base`, for its settings' statics ([`settings`]),
//! only, never on egui, wgpu, the engine or an operation crate; it names operations and
//! parameters by id.

// The settings' generated statics name their choices' types by this crate's name.
extern crate self as apertrust_tools;

pub mod about;
pub mod check;
mod definition;
pub mod help;
pub mod main_controls;
pub mod mapping;
pub mod messages;
pub mod painted;
pub mod photo_modes;
pub mod pick;
pub mod processing;
pub mod settings;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod transfer;
pub mod utility;
mod values;

use std::collections::BTreeMap;

use apertrust_base::wire::Id;
use apertrust_plugin::{ImageContext, Operation, ParamValues, PlaceStats, ReadoutValue, Value};
use serde::{Deserialize, Serialize};

pub use definition::{
    AUTO_ADJUST, ActionEnd, ActionRef, AdjustDef, AutoAdjust, ButtonIcon, ChoiceStyle, ComputeEnd,
    Computed, ComputedRead, Control, ControlError, ControlKind, Coordinate, CursorDef, CursorDoes,
    CursorGroup, CursorGroupDef, Curve, Cut, DefinitionError, End, Excluded, Face, Fact, FactEnd,
    Field, FieldList, FieldOf, FieldRow, Fields, Followed, Gesture, Group, GroupKind, HandBack,
    LineStart, Listed, ListedLabel, Lives, MAX_POINTS, MIN_GAP, MIN_POINTS, MOST_IN_SUBMENU,
    MOST_ON_TOOLBAR, MenuEntry, MenuItem, ModeEnd, NodeChannel, OpensIn, OperationReadout,
    PhotoModeDef, Picker, PickerKind, Place, PresetLayout, PresetRow, ProcessingDefinition,
    Published, Range, ReadoutDef, Reset, Rewrite, Row, SHOW_AS_SLIDERS, Section, Separator,
    SettingRow, SettingWords, ShortcutDef, ShowAsTab, Slider, Space, Surface, Tab,
    TemperatureScale, ToolCursor, ToolDefinition, ToolbarItem, Track, Typed, Unit, View, ViewEnd,
    WellEntry, WellItem, Widget, Word, check_menus, check_section, check_toolbar, slider_step,
};
use photo_modes::{OperationGesture, PlaceRead, Stage};
use pick::{PickKeys, Picked, Reading, Readout};
pub use values::{ControlValue, Controls, Mark, PublishedValues, ToolValues};

/// The built-in tools, in the order the session reports them and an edit saves them:
/// Raw Black/White Point, Highlight Reconstruction, Demosaic, Dynamic Range and Output colour
/// profile, in the Profile tab's order, Input Colour Profile among them after Demosaic;
/// then White Balance, Lens Correction, Rotate and Perspective, Orientation, Exposure, Colour Calibration, Tone Equalizer, Colour
/// balance, the Colour Equalizer, Curves, Levels, Haze Removal, then Primaries,
/// Grain, Soften and Vignetting, as the Tools panel's Profile and Adjust tabs listed them
/// in earlier builds, then Crop, then Tones, Apertrust's own (decision 131); the order
/// the Tools panel shows them in is the app's (decision 38). The first pass's other tools
/// follow (`docs/gui.md`, Build order).
pub const TOOLS: &[&dyn ProcessingTool] = &[
    &processing::raw_black_white_point::RawBlackWhitePoint,
    &processing::highlight_reconstruction::HighlightReconstruction,
    &processing::demosaic::Demosaic,
    &processing::input_colour_profile::InputColourProfile,
    &processing::dynamic_range::DynamicRange,
    &processing::output_colour_profile::OutputColourProfile,
    &processing::white_balance::WhiteBalance,
    &processing::lens_correction::LensCorrection,
    &processing::rotate_and_perspective::RotateAndPerspective,
    &processing::orientation::Orientation,
    &processing::exposure::Exposure,
    &processing::colour_calibration::ColourCalibration,
    &processing::tone_equalizer::ToneEqualizer,
    &processing::colour_balance::ColourBalance,
    &processing::colour_equalizer::ColourEqualizer,
    &processing::curves::Curves,
    &processing::levels::Levels,
    &processing::haze_removal::HazeRemoval,
    &processing::primaries::Primaries,
    &processing::grain::Grain,
    &processing::soften::Soften,
    &processing::vignetting::Vignetting,
    &processing::crop::Crop,
    &processing::tones::Tones,
];

/// The ids of the tools Apertrust has retired (decision 43): an older build wrote
/// their values, so an edit holding one loses them with a warning and still opens for
/// editing, where a tool neither built in nor retired is a newer Apertrust's and opens
/// the photo for viewing only. A tool removed or renamed joins the list once Apertrust
/// is released, and leaves it when a tool takes its id again; before the first release
/// a tool is replaced with no migration, as Curves replaced the Tone curve. Empty.
pub const RETIRED: &[&str] = &[];

/// What a hue curve graph paints behind its curve ([`ProcessingTool::curve_paint`]):
/// colours that are data, encoded sRGB, each channel from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct CurvePaint {
    /// The strip under the graph, evenly spaced from its start to its end.
    pub strip: Vec<[f32; 3]>,
    /// The background, a grid's corners row by row from the top, `columns` a row, evenly
    /// spaced from the graph's start to its end and from its top to its foot.
    pub background: Vec<[f32; 3]>,
    pub columns: usize,
}

/// What AgX's strip draws ([`ProcessingTool::curve_strip`], [`Widget::AgxCurve`]): the
/// curve over the input range and the marks darktable's show curve draws on it
/// (`_agx_draw_curve`, `agx.c`). Plain data: the curve's inputs run from 0 at the black
/// point to 1 at the white point, its outputs display-encoded, from 0 to 1.
pub struct CurveStrip {
    /// The curve the operation renders.
    pub curve: Box<dyn Fn(f32) -> f32>,
    /// The subject, darktable's pivot, as an input and an output.
    pub subject: [f32; 2],
    /// Where the straight part ends in the shadows (darktable's toe start) and in the
    /// highlights (its shoulder start).
    pub shadows: StripEnd,
    pub highlights: StripEnd,
}

/// Where the curve's straight part ends at one side ([`CurveStrip`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripEnd {
    /// The place, an input and an output.
    pub at: [f32; 2],
    /// Whether the curve has lost its S shape on this side and a fallback takes over,
    /// which darktable overdraws in the warning colour.
    pub fallback: bool,
}

/// The contract between the engine's session and a tool (decision 28).
pub trait ProcessingTool: Send + Sync {
    fn definition(&self) -> &'static ProcessingDefinition;

    /// Each control's untouched value for the photo: the definition's, unless it comes
    /// from the photo, as White Balance's as-shot temperature does, or from its
    /// operations' own defaults for the photo in `base`, as Lens Correction's camera and
    /// lens do (decision 173). A control whose operation works its default out from more
    /// than the image context, as lensfun's database, reads it from `base`, so the tool on
    /// at its defaults binds the operation's defaults exactly.
    fn defaults(&self, _image: &ImageContext, _base: &Base) -> Controls {
        self.definition().defaults()
    }

    /// Every operation parameter the tool owns (decision 4). No other tool owns
    /// one of them, and nothing else sets them.
    fn owns(&self) -> &'static [Owned];

    /// The ids of the warning lines ([`LineStart::Warning`]) that the notes of the
    /// operations the tool owns turn on (decision 171), as Lens Correction's six: each is
    /// a note an operation of [`Self::owns`] lists in its manifest, and every such note is
    /// listed here with a warning line of its id, which [`check::accept`] holds. None, as
    /// provided.
    fn noted(&self) -> &'static [&'static str] {
        &[]
    }

    /// The parameters of [`Self::owns`] no control sets, which the tool holds at the
    /// operation's value for the photo, as Raw Black/White Point holds the raw's crop
    /// margins and Colour Calibration darktable's version 3 (rule 12 of
    /// `docs/tools/README.md`): a client asking to set one is told the tool fixes it,
    /// not that it sets it. None, as provided.
    fn fixed(&self) -> &'static [Owned] {
        &[]
    }

    /// The operation parameters these values set: a pure function of the tool's own
    /// values, the photo's image context at full resolution and `base`, never of another
    /// tool, a pipe or any state, so the viewport and the export get the same
    /// parameters and the order controls were used in cannot matter.
    ///
    /// `values` holds only the controls off their defaults for the photo, and the session
    /// binds no tool that has none, so a tool at its defaults sets nothing and leaves
    /// the plan exactly as it was. It sets only parameters it owns, each within its
    /// schema: an operation an unedited photo does not run is planned while some binding
    /// sets one of its parameters, so a binding that needs one at its defaults sets one
    /// of them to its default explicitly. A control relative to the photo's default is
    /// written over `base`.
    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting>;

    /// The controls darktable's values `params` give, the reverse of [`Self::bind`], for
    /// the import of darktable's edits (decision 51): its mapping table's
    /// ([`mapping::unbind`]), and a tool whose binding does more than its table writes that
    /// part by hand around it. [`check::round_trip`] holds the two together.
    fn unbind(&self, params: &mapping::Params) -> Result<Controls, mapping::Unbound> {
        mapping::unbind(self.definition(), params)
    }

    /// The tool's instance of `operation` that darktable's instance holding `params` is,
    /// for a tool over several instances of one operation (decision 140), by the setup
    /// `params` hold, as Curves takes a linked rgb curve preserving colours to Luma's: 0,
    /// the first, for every other tool.
    fn instance_of(&self, _operation: &str, _params: &ParamValues) -> u32 {
        0
    }

    /// Whether the control can change anything on this photo while the tool's controls
    /// hold `values`, every control, the edit's over the defaults: true unless the photo
    /// lacks what it acts on, as Exposure's Use camera bias does on a photo that records
    /// no bias (decision 30), or another of the tool's controls holds a value under
    /// which it acts on nothing, as darktable makes vignetting's width/height ratio
    /// insensitive while automatic ratio is on (decision 30). A panel draws a control
    /// that cannot as disabled, as an action that cannot run is; it still takes a value
    /// and keeps it, so a pasted edit or a script never fails on it. Pure, as
    /// [`Self::bind`] is: the session asks again after each change, and the app on the
    /// values it shows before the session reports them, where they move its answer, on the
    /// image context the session's `Photo` carries (decision 27). The session also asks
    /// it with a lossless view's coordinate's id, as White Balance's temperature and tint,
    /// which can change nothing without the camera's colour matrix; the coordinate is
    /// available where this holds and a control it moves is.
    fn available(&self, _control: &str, _values: &Controls, _image: &ImageContext) -> bool {
        true
    }

    /// Why `id`, a control, a lossless view's coordinate or a picker, can change nothing
    /// while [`Self::available`] says so for `values` on `image`: a reason's id, its words
    /// `tool-<tool>-unavailable-<reason>` ([`messages::unavailable`]), which a panel's
    /// tooltip says in place of the row's promise, as White Balance's Temperature while
    /// Colour Calibration sets the light (decision 27). Pure, as
    /// [`Self::available`] is: the session asks for every one it reports unavailable, and
    /// reports the answer with the tool's state. `None`, as provided: the row keeps its
    /// promise.
    fn unavailable(
        &self,
        _id: &str,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<&'static str> {
        None
    }

    /// Whether the row of `control` shows on this photo at all (decision 88): true, as
    /// provided. Pure, and reading only the photo's metadata, never the tool's values,
    /// so a row never comes or goes as the person edits: the session asks once as the
    /// photo opens and reports it. A hidden control keeps its value and its binding.
    /// Exposure alone overrides it, hiding its two camera rows where the photo gives them
    /// nothing to do; every other control a photo cannot use is drawn disabled
    /// ([`Self::available`]), and hiding another is a decision of its own.
    fn visible(&self, _control: &str, _image: &ImageContext) -> bool {
        true
    }

    /// A value of the photo's that the row of `control` shows after its label, as
    /// Exposure's "Undo exposure compensation −⅔ EV" (decision 88): `None`, as provided.
    /// Pure, and reading only the photo, as [`Self::visible`] is: the session asks once
    /// as the photo opens and reports it, and a client writes it through
    /// `tool-<tool>-control-<control>-label-value` ([`messages::label_value`]) where
    /// the row shows.
    fn label_value(&self, _control: &str, _image: &ImageContext) -> Option<LabelValue> {
        None
    }

    /// The options the choice `control` lists on this photo, by id, in the definition's
    /// order (decision 30): darktable's list for the photo, as demosaic lists its
    /// sensor's methods and colour calibration lists as shot in camera only on a colour
    /// raw. Never empty, and holding the photo's default ([`check::listed`]). Pure, and
    /// reading only the photo, never the tool's values: the session asks once as the
    /// photo opens, reports the list and refuses any other option, which an edit from
    /// another photo may still hold. Provided: every option; none for a control that is
    /// no choice.
    fn options(&self, control: &str, _image: &ImageContext) -> Vec<&'static str> {
        match self
            .definition()
            .control(control)
            .map(|control| control.kind)
        {
            Some(ControlKind::Choice { options, .. }) => options.to_vec(),
            _ => Vec::new(),
        }
    }

    /// The range of the number control `control` while the tool's controls hold
    /// `values`, every control, the edit's over the defaults (decision 30): what a value
    /// may hold, what the track spans at rest and what a key moves, as darktable's slider
    /// has them for those values. The definition's, as provided
    /// ([`ProcessingDefinition::range`]); `None` for a control that is no number. Override
    /// it where darktable's `gui_changed` moves a slider's range with other controls, as
    /// AgX's pivot spans black to white relative exposure: the definition's range is then
    /// the widest any values give, and its soft range and step those at the tool's
    /// defaults. Pure, as [`Self::bind`] is, reading the tool's values but never
    /// `control`'s own, nor the photo. The session reports it, refuses a command outside
    /// it, and after every change clamps a number a moved range leaves outside, written at
    /// its nearer end in the same change ([`check::clamp`]).
    fn range(&self, control: &str, _values: &Controls) -> Option<Range> {
        self.definition().range(control)
    }

    /// The curve a curve row draws through the points of `control`, or a band graph
    /// through its bands, named by its first, while the tool's controls hold `values`:
    /// its output at an input, both on the row's axes, so the curve drawn is the curve the
    /// operation renders. `None`, as provided, joins the points with straight lines; a
    /// band graph draws them in the warning colour, as no curve fits its bands.
    fn curve(&self, _control: &str, _values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        None
    }

    /// What the read-only strip of [`Widget::AgxCurve`] draws while the tool's controls
    /// hold `values`: the curve the operation renders and the marks on it. `None`, as
    /// provided, for a tool with no such strip.
    fn curve_strip(&self, _values: &Controls) -> Option<CurveStrip> {
        None
    }

    /// The readout its page draws while the tool's controls hold `values` (decision 19),
    /// one of [`ProcessingDefinition::readouts`]: the first, as provided. Override it where
    /// the values choose among them, as Dynamic Range draws its chosen method's.
    fn drawn_readout(&self, _values: &Controls) -> Option<&'static OperationReadout> {
        self.definition().readouts.first()
    }

    /// What the read-only strip of [`Widget::SigmoidCurve`] draws while the tool's controls
    /// hold `values`: the curve the operation renders, its inputs from 0 at the left of
    /// [`apertrust_color::sigmoid_curve::STRIP_EV`] to 1 at its right, its outputs
    /// display-encoded, 0 to 1 up to the display's white. `None`, as provided, for a tool
    /// with no such strip.
    fn grey_strip(&self, _values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        None
    }

    /// The width σ, in its input's units, of the Gaussians the curve [`Self::curve`] gives
    /// for `control` is a sum of, while the tool's controls hold `values`: how far a drag
    /// on a band graph reaches, as darktable's tone equalizer moves the bands around the
    /// pointer by a Gaussian its curve smoothing widens. `None`, as provided, for a curve
    /// of no such width, where a band graph takes darktable's default, √2.
    fn curve_width(&self, _control: &str, _values: &Controls) -> Option<f32> {
        None
    }

    /// Where a hue curve graph's first node, `control`, sits across the graph while the
    /// tool's controls hold `values`, a share of its width from 0, the others evenly spaced
    /// after it around the hue circle: the colour equalizer's Range shift over 360°.
    /// The curve [`Self::curve`] gives runs from that node. `None`, as provided, for 0.
    fn curve_offset(&self, _control: &str, _values: &Controls) -> Option<f32> {
        None
    }

    /// What a hue curve graph paints for its curve of `control`, while the tool's controls
    /// hold `values`: the hue strip under it and its background, colours that are data.
    /// `None`, as provided, paints the graph's ground and no strip.
    fn curve_paint(&self, _control: &str, _values: &Controls) -> Option<CurvePaint> {
        None
    }

    /// The values option `option` of the preset row `preset`, one of the row's own or one
    /// the photo lists ([`Self::listed`]), writes on this photo, each within its range;
    /// `None` where this photo cannot have it, as As shot on a photo that records no white
    /// balance (decision 2). It writes some or all of the controls the row names, at least
    /// one, and the row's others keep their values, as darktable's `_preset_tune_callback`
    /// changes only a white balance preset's name where the preset has no untuned entry
    /// to reach (decision 27). Pure, as [`Self::bind`] is: it reads only the image context,
    /// so an option may be the controls' defaults for the photo. A tool that declares a
    /// preset row gives its options here. An option takes no follow writes ([`Self::follow`]), as
    /// darktable's presets write their parameters without `gui_changed`, so it writes
    /// itself every control a follow write would otherwise keep in step, as White
    /// balance's Light writes `preset` with its coefficients; but on a row that declares
    /// [`PresetRow::follows`], as Crop's Aspect, the controls it changes take
    /// them.
    fn preset(&self, _preset: &str, _option: &str, _image: &ImageContext) -> Option<Controls> {
        None
    }

    /// The controls `text`, typed in the preset row `preset` and no enabled option's words,
    /// writes on this photo, each within its range, or why the tool refuses it, one of the
    /// row's refusals ([`PresetRow::typed`]): Crop's ratio typed as `7:5` or `1.4`,
    /// darktable's `_event_aspect_presets_changed`. The app sends them as one
    /// `SetControls`, so they take the tool's follow writes once, after all are written.
    /// Pure, as [`Self::preset`] is. Only a row that takes typed text asks; refused, as
    /// provided, with no words.
    fn typed(&self, _preset: &str, _text: &str, _image: &ImageContext) -> Result<Controls, Typed> {
        Err(Typed(""))
    }

    /// The value of its worked field `field` ([`FieldOf::Worked`]) while its controls hold
    /// `values`, every control, the edit's over the defaults, on `image`: Crop's window's
    /// width and height in pixels. Pure, as [`Self::bind`] is; the session reports it with
    /// the tool's state. `None`, as provided, for a field the tool does not work out, drawn
    /// disabled.
    fn worked(&self, _field: &str, _values: &Controls, _image: &ImageContext) -> Option<f32> {
        None
    }

    /// The controls `value`, typed in its worked field `field` ([`FieldOf::Worked`]),
    /// writes on this photo while they hold `values`, every control, the edit's over the
    /// defaults, each within its range, or why the tool refuses it, one of the field's
    /// refusals, its words `tool-<tool>-worked-<field>-refused-<why>`
    /// ([`crate::messages::worked_refusal`]):
    /// Crop's Size typed, its margins about the frame's centre. The app sends them as one
    /// `SetControls`, so they take the tool's follow writes once; refused, it sends
    /// nothing and the field shows why, as a preset row's typed text ([`Self::typed`]).
    /// Pure, as [`Self::bind`] is. Refused, as provided, with no words.
    fn field(
        &self,
        _field: &str,
        _value: f32,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Result<Controls, Typed> {
        Err(Typed(""))
    }

    /// The values the field of the control `control` offers from its chevron
    /// ([`FieldOf::Control::list`]), in the order they are listed, cut to what operations
    /// computed for the photo, `read` by id as its list names them ([`FieldList::reads`]):
    /// `None` for a value no lens, or no photo, gave. Lens correction's lists of focal
    /// length, aperture and distance, from the lens found. Pure, as [`Self::bind`] is;
    /// nothing, as provided, for a control that offers none.
    fn field_list(&self, _control: &str, _read: &[(&str, Option<f32>)]) -> Vec<f32> {
        Vec::new()
    }

    /// Which of its two states the values are in, for an action drawn with an icon of each
    /// ([`Face::Either`]): `Some(false)` its first icon, `Some(true)` its second, and `None`
    /// neither, drawn with the first, as Crop's frame's way up follows the frame's shape.
    /// Pure, as [`Self::action`] is. `None`, as provided.
    fn action_on(&self, _action: &str, _values: &Controls, _image: &ImageContext) -> Option<bool> {
        None
    }

    /// The arguments of the words the preset row `preset` shows as Custom while no option
    /// matches `values`, every control, for a row that says its own
    /// ([`PresetRow::custom`]): each a name in its words and a number, as Crop's Aspect's
    /// `d` and `n` for "7:4". `None`, as provided, shows the shared "Custom". Pure, as [`Self::matching`] is.
    fn custom(
        &self,
        _preset: &str,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<Vec<(&'static str, f32)>> {
        None
    }

    /// The option of the preset row `preset` whose values `values` hold, `values` being
    /// every control, the edit's over the defaults: one of the row's own, or one the photo
    /// lists ([`Self::listed`]); `None` for Custom. As provided, the first, the row's own
    /// before those listed, whose [`Self::preset`] values equal the controls it writes
    /// exactly, so an option given by the defaults matches after a reset, and a value off
    /// by a rounding reads Custom rather than an option it is not; an option that writes
    /// nothing matches nothing. A tool may compare in a precision of its own.
    fn matching(&self, preset: &str, values: &Controls, image: &ImageContext) -> Option<String> {
        let row = self.definition().preset(preset)?;
        let own = row.options.iter().map(|option| (*option).to_owned());
        let listed = (row.listed.then(|| self.listed(preset, values, image)))
            .into_iter()
            .flatten()
            .map(|listed| listed.id);
        own.chain(listed).find(|option| {
            self.preset(preset, option, image).is_some_and(|set| {
                !set.is_empty()
                    && (set.iter()).all(|(control, value)| values.get(control) == Some(value))
            })
        })
    }

    /// The options the preset row `preset` lists on this photo after its own, where it
    /// declares [`PresetRow::listed`], in their order, while the tool's controls hold
    /// `values`, every control, the edit's over the defaults (decision 27): Denoise
    /// (profiled)'s automatic entry and the camera's noise profiles, as darktable's
    /// `reload_defaults` lists them. Pure, as [`Self::matching`] is. A label may follow a
    /// control, as darktable relabels the automatic entry when Compensate highlight
    /// preservation changes (`gui_changed`), but the ids never depend on `values`. None, as
    /// provided.
    fn listed(&self, _preset: &str, _values: &Controls, _image: &ImageContext) -> Vec<Listed> {
        Vec::new()
    }

    /// The words that head the options the preset row `preset` lists on this photo
    /// ([`Self::listed`]), over them in the row's list, as darktable's combobox section
    /// names the camera's presets `camera_maker camera_model`: shown as given, never
    /// translated, and only where the row lists some. Pure, as [`Self::listed`] is, and
    /// the same whatever the tool's values. `None`, as provided, for a list with no
    /// heading.
    fn listed_heading(&self, _preset: &str, _image: &ImageContext) -> Option<String> {
        None
    }

    /// The coordinates of the lossless view `view` while the tool's controls hold
    /// `values`, every control, the edit's over the defaults: one for each of the view's
    /// coordinates, in the definition's order, and `None` for a view the tool lacks
    /// (decision 2). Pure, as [`Self::bind`] is, and reading only the controls the view
    /// covers and the image context, never the tool's other controls: the session holds
    /// a view's coordinates through a gesture for as long as those controls are unchanged,
    /// so coordinates that moved with another control would be reported stale. A
    /// coordinate may lie outside its range, where the values put it. A tool that
    /// declares a view gives its coordinates here.
    fn view(&self, _view: &str, _values: &Controls, _image: &ImageContext) -> Option<Vec<f32>> {
        None
    }

    /// The values of the controls the lossless view `view` covers that give `coordinates`,
    /// one for each of them: [`Self::view`]'s exact inverse, so a value read back through
    /// both moves by a rounding at most; for a view with fewer coordinates than controls,
    /// its inverse up to the scale the model drops, the values as darktable's GUI writes
    /// them, as White Balance's coefficients normalised to green 1. A value may lie
    /// outside its control's range, which the session then refuses. `None` for a view the
    /// tool lacks.
    fn unview(&self, _view: &str, _coordinates: &[f32], _image: &ImageContext) -> Option<Controls> {
        None
    }

    /// What darktable's button `action`, an [`End::Action`] or a menu's item, writes when
    /// the tool's controls hold `values`, every control, the edit's over the defaults, and
    /// the facts it reads ([`ActionEnd::reads`]) are `read`: each control it sets with its
    /// new value, which a client sends as one `SetControls`, one change whose follow writes
    /// run once over them all, as orientation's rotate composes the orientation shown with
    /// a quarter turn. Pure, as [`Self::bind`] is, so
    /// the panel computes it from the values it shows and the facts the other tools publish
    /// for theirs. `None`, as provided, for an action the tool does not run.
    fn action(
        &self,
        _action: &str,
        _values: &Controls,
        _read: &PublishedValues,
        _image: &ImageContext,
    ) -> Option<Controls> {
        None
    }

    /// What its `Compute` end item `compute` writes (decision 107; [`End::Compute`]), or
    /// the compute its auto adjust names ([`AutoAdjust::Compute`]): each control it sets
    /// with its new value, worked out from `readings`, the current reading of each of
    /// [`ProcessingDefinition::readouts`] by id (decision 19), `computed`, what operations
    /// compute that the end item reads ([`ComputeEnd::computed`], decision 87) by id, each
    /// left out where the edit plans none of its operation or it computes nothing, `values`,
    /// every control, the edit's over the defaults, and `image`, the photo's context with
    /// the tool's stage, as [`Self::pick`] has it, White Balance's camera matrix among it
    /// (decision 156). The session runs it on `Command::Compute` and in
    /// `Command::AutoAdjust`, and applies what it gives as one `SetControls`. Pure, as
    /// [`Self::bind`] is, so the tool's tests drive it with readings and no GPU. `None`, as
    /// provided, for a compute the tool does not run, and where the readings give nothing
    /// to write.
    fn apply(
        &self,
        _compute: &str,
        _readings: &[(&str, &ReadoutValue)],
        _computed: &[(&str, f32)],
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        None
    }

    /// The fact `id` of [`ProcessingDefinition::publishes`] while the tool's controls hold
    /// `values`, every control, the edit's over the defaults, on the photo `image`, for
    /// another tool's action to read (decision 107): Exposure's `effective_exposure`.
    /// `computed` holds each of the tool's computed values the session reports with them
    /// and has a value for (`Row::Computed`, decision 87), as Exposure's automatic mode
    /// publishes the exposure it computed. Pure, as [`Self::bind`] is, so wherever the
    /// action runs the fact comes from the same edit through the same function. `None`, as
    /// provided, for a fact the tool does not publish.
    fn publish(
        &self,
        _id: &str,
        _computed: &[(&str, f32)],
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<f32> {
        None
    }

    /// The other controls darktable's GUI writes when `control` takes the value `values`
    /// now holds, `values` being every control, the edit's over the defaults (decision
    /// 27; `docs/tools/README.md`, rule 13): Colour Calibration's `x`, `y` and
    /// `temperature` when its `light` changes, so every control describing the light
    /// describes the same one; White Balance's `light` custom when a coefficient
    /// moves. Each within its range, and never `control` itself, but as the definition
    /// declares its rewrite ([`crate::Followed::rewrite`]; decision 126), nor another
    /// control the same command set. Pure, as [`Self::bind`] is: the session writes them in the same
    /// change, each kept, as the command's own, after a control or a coordinate is set or
    /// reset; after a preset row's option only where the row declares
    /// [`PresetRow::follows`], for each control the option changed, any other writing
    /// every control it keeps in step itself ([`Self::preset`]). None, as provided.
    fn follow(&self, _control: &str, _values: &Controls, _image: &ImageContext) -> Controls {
        Controls::new()
    }

    /// The writes to the tool's own controls that follow another tool's action `action` of
    /// `tool`, one of [`ProcessingDefinition::follows_actions`], while its controls hold
    /// `values`, every control, the edit's over the defaults, on the photo `image`, both as
    /// they are before the action (decision 27; `docs/tools/README.md`, rule 13): Crop's
    /// margins moved with Orientation's turn, as darktable's `_crop_handle_flip` moves
    /// them. Each within its range. Pure, as [`Self::bind`] is: a client sends them in the
    /// action's change, after the action's own writes, wherever the action runs. `None`,
    /// as provided, where nothing follows.
    fn after_action(
        &self,
        _tool: &str,
        _action: &str,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        None
    }

    /// The controls darktable's `gui_update` writes as it redraws the tool, while they hold
    /// `values`, every control, the edit's over the defaults: White Balance's `light` from
    /// image area turned into what its coefficients match, as `gui_update` writes
    /// `p->preset`. Each within its range. Pure, as [`Self::bind`] is: the session writes
    /// them into its edit wherever history's saved state is read again, as darktable
    /// redraws the tool: as the photo opens, after Undo, Redo or a move through history,
    /// and as a newer file is taken in. Never a history step of its own, it is saved with
    /// the tool's own next step; never after a change of the tool's own, as a pick, after
    /// which darktable shows the values as written. None, as provided.
    fn redrawn(&self, _values: &Controls, _image: &ImageContext) -> Controls {
        Controls::new()
    }

    /// What the tool remembers for the open photo after `moment`, darktable's memory of
    /// its panel that no edit stores and a preset row's option writes back ([`Self::recall`];
    /// decision 27): White Balance's user-modified coefficients, darktable's `mod_coeff`.
    /// `memory` is what it remembered before, empty as the photo opens; `values` every
    /// control after the moment, the edit's over the defaults. Pure, as [`Self::bind`] is:
    /// the session keeps what it gives, one memory per tool for the open photo, never in
    /// the edit or its history, and forgets it as the photo closes. The memory as it was,
    /// as provided.
    fn remember(
        &self,
        _moment: Moment<'_>,
        memory: &Controls,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Controls {
        memory.clone()
    }

    /// The values option `option` of the preset row `preset` writes from the tool's memory
    /// ([`Self::remember`]), for an option whose values darktable's panel remembers rather
    /// than [`Self::preset`] gives, as White Balance's user modified writes `mod_coeff`
    /// back: one for each control the row names, each within its range, the option
    /// applied and offered as [`Self::preset`]'s are. `None`, as provided, for an option
    /// that does not recall.
    fn recall(
        &self,
        _preset: &str,
        _option: &str,
        _memory: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        None
    }

    /// What the picker `picker` of [`ProcessingDefinition::pickers`] makes of `reading`,
    /// darktable's `color_picker_apply` (decision 79; `docs/pickers.md`, Declaring
    /// pickers): the controls it writes, each among the picker's `writes` and stored as
    /// darktable's rule gives it, with no other bound, and what the panel shows of the
    /// reading. `values` is every control, the edit's over the defaults; `settings` the
    /// settings its picker reads, as the client sent them; `channel` the channel tab the
    /// tool shows, as RGB levels' and RGB curve's; `last` the tool's last reading applied,
    /// one per tool and shared by its pickers, as darktable's `last_picked_color`, while the tab
    /// it was read on is shown; `keys` the keys held as the reading was asked for. Pure, as
    /// [`Self::bind`] is, so the tool's tests drive it with readings and no GPU: the session
    /// calls it as a reading arrives and applies what it gives as one change, with no
    /// follow writes ([`Self::follow`]).
    /// `None`, as provided, for a picker the tool does not run, and where a reading writes
    /// and shows nothing, as RGB levels' when it equals the last.
    #[allow(
        clippy::too_many_arguments,
        reason = "darktable's picker state, each part read by some tool's pick"
    )]
    fn pick(
        &self,
        _picker: &str,
        _reading: &Reading,
        _values: &Controls,
        _image: &ImageContext,
        _settings: &[(&str, ControlValue)],
        _channel: Option<&str>,
        _last: Option<&Reading>,
        _keys: PickKeys,
    ) -> Option<Picked> {
        None
    }

    /// What the gesture `gesture` on the photo writes while the tool's Adjust photo mode
    /// `mode` of [`ProcessingDefinition::adjust`] is on (decision 124): each control it sets
    /// with its new value, which the session applies as `SetControl`s of source You, a
    /// drag's steps one change its release completes, one history step, and the follow
    /// writes after them. `gesture`'s points are at the photo mode's operation, its input
    /// and output as the live frame plans them, whose sizes `stage` gives; `values` are every
    /// control, the edit's over the defaults, or [`Self::off_values`] while the tool is off,
    /// as the drag began, so each step of a drag is worked from the same start and the last
    /// one alone counts; `image` is the photo's context with the tool's stage, as its other
    /// code reads it. Pure, as [`Self::bind`] is, so the tool's tests drive it with points
    /// and no GPU. `None`, as provided, for a gesture that writes nothing, as a step that
    /// would leave a crop area too small, or a right-click on Crop's frame already reset.
    fn gesture(
        &self,
        _mode: &str,
        _gesture: &OperationGesture,
        _stage: Stage,
        _values: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        None
    }

    /// The controls a gesture of its Adjust photo mode starts from while the tool is off
    /// ([`Self::gesture`]), from `values`, every control it keeps, the edit's over the
    /// defaults: what its page shows then, its defaults (decision 32), as provided. Crop
    /// keeps its aspect's terms, which its Aspect row shows while it is off.
    fn off_values(&self, _values: &Controls, image: &ImageContext, base: &Base) -> Controls {
        self.defaults(image, base)
    }

    /// The tool's controls on the photo while its Adjust photo mode `mode` is on (decision
    /// 124), in its operation's output, 0 to 1 across it, which the session maps forward
    /// to the photo as the viewport shows it and sends with the photo mode: Rotate and
    /// perspective's crop area, the line Freehand rotation draws, Crop's frame with its words, and
    /// the Tone Equalizer's tones.
    /// `values` are every control, the edit's over the defaults, `None` while the tool is
    /// off, whose controls are then on the photo only as a gesture under way draws them, or
    /// as the tool's off state, Crop's the whole photo's frame with its words; `under_way`
    /// is the drag still held, its points as [`Self::gesture`] reads them; `read`, a
    /// reading mode's places with what was read at each (decision 139), the fixed one,
    /// then the pointer's while it is over the photo, none for any other mode; `image` as
    /// there. Pure, as [`Self::bind`] is. None, as provided.
    fn marks(
        &self,
        _mode: &str,
        _values: Option<&Controls>,
        _under_way: Option<&OperationGesture>,
        _read: &[PlaceRead],
        _image: &ImageContext,
    ) -> Vec<photo_modes::Mark> {
        Vec::new()
    }

    /// The instance of `picker`'s operation it reads at while the tool shows the channel
    /// tab `channel` (decision 140; `docs/pickers.md`, Where): the input of that instance,
    /// at its place whether or not it runs, as Curves' pickers read on each tab at that
    /// tab's own `rgbcurve` instance. Pure, from its arguments alone. 0, as provided, for
    /// a tool that drives one instance.
    fn picker_instance(&self, _picker: &str, _channel: Option<&str>) -> u32 {
        0
    }

    /// The tone a [`Space::Tone`] picker `picker` reads as its fourth channel while the tool
    /// shows the channel tab `channel`, as the weights of red, green and blue whose sum it
    /// is: Curves' luminance on Luma and RGB. Pure, from its
    /// arguments alone. `None`, as provided, where it reads none, its fourth channel then the
    /// stage's own.
    fn tone(&self, _picker: &str, _channel: Option<&str>) -> Option<[f32; 3]> {
        None
    }

    /// Whether `picker` can start with the tool's settings as the client keeps them
    /// (decision 88): true, as provided. Pure, from the settings alone. A client draws a
    /// picker that is not ready disabled, its tooltip
    /// `tool-<tool>-picker-<picker>-unavailable` ([`messages::picker_unavailable`]), and
    /// the session refuses its `On` and turns it off where `Settings` leaves it not ready,
    /// so a script cannot pick toward nothing. Exposure's picker is not ready while Picker
    /// target holds Reference and no reference is set.
    fn picker_ready(&self, _picker: &str, _settings: &[(&str, ControlValue)]) -> bool {
        true
    }

    /// Whether the tool can run its auto adjust now ([`ProcessingDefinition::auto_adjust`],
    /// decision 143), with its controls holding `values`, every control, the edit's over
    /// the defaults, on the photo `image`, its pickers' settings as the client keeps them,
    /// `settings`, and `readings`, the reading of each of its readouts it has, by id, none
    /// for one not yet read, and for one the session said cannot come why not
    /// ([`NoReading`], decision 156); where it cannot, why, as Exposure's in Automatic mode
    /// and White Balance's where its reading holds no grey. Pure, as
    /// [`Self::bind`] is: a client draws the wand disabled with the reason's words as its
    /// tooltip, and the session skips the tool in `Command::AutoAdjust`. An auto adjust
    /// that picks is also not ready where its picker is not ([`Self::picker_ready`]).
    /// Ready, as provided.
    fn auto_adjust_ready(
        &self,
        _values: &Controls,
        _image: &ImageContext,
        _settings: &[(&str, ControlValue)],
        _readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        Ok(())
    }

    /// Whether the warning `id` at a slider's end ([`End::Warning`]) or on a warning line
    /// ([`LineStart::Warning`]) shows while the tool's controls hold `values`, every
    /// control, the edit's over the defaults, on the photo `image` (decision 107), as AgX's
    /// toe and shoulder power warn that the curve has lost its S shape, and White Balance
    /// that it is applied twice (decision 27). Pure, as [`Self::bind`] is: the session asks after every change and
    /// reports it with the tool's state, and the app's pending display follows it. False, as
    /// provided.
    fn warning(&self, _id: &str, _values: &Controls, _image: &ImageContext) -> bool {
        false
    }

    /// What the readout `readout` of a line ([`ReadoutDef`]) shows while the tool's
    /// controls hold `values`, every control, the edit's over the defaults: one of its texts
    /// with its number, and its swatch's colour, as Colour Calibration's CCT and the
    /// illuminant's colour. For a readout of a photo mode's reading ([`ReadoutDef::mode`],
    /// decision 139), `reading` is what was read at the place shown, `None` while nothing
    /// is, its text then [`ReadoutDef::NONE`]; it is `None` for every other. Pure, as
    /// [`Self::view`] is: the session asks after every change and reports it with the
    /// tool's state, or a mode's with its reading. `None`, as provided, for a readout the
    /// tool lacks.
    fn readout(
        &self,
        _readout: &str,
        _values: &Controls,
        _image: &ImageContext,
        _reading: Option<&PlaceStats>,
    ) -> Option<Readout> {
        None
    }

    /// What the History tab says of a step of the tool's after its title, in place of the
    /// control it changed or how many (`docs/history.md`): a message id and its numbers by
    /// name, worked from `after`, every control after the step, on `image`, the photo's
    /// context with the tool's stage, as Crop's "4179 × 2786", `tool-crop-summary`. Pure,
    /// as [`Self::bind`] is. `None`, as provided, for the History tab's own words.
    fn summary(
        &self,
        _after: &Controls,
        _image: &ImageContext,
    ) -> Option<(&'static str, Vec<(&'static str, f32)>)> {
        None
    }

    /// Whether the collapsible group `group` shows a dot while closed, saying its rows act,
    /// as darktable's "area color mapping (active)", for the tool's settings as the client
    /// keeps them: false, as provided. Pure, from the settings alone, as
    /// [`Self::picker_ready`] is.
    fn group_active(&self, _group: &str, _settings: &[(&str, ControlValue)]) -> bool {
        false
    }

    /// Whether the tab `tab` shows a dot after its name, saying what it holds is set, as
    /// Curves' tab whose curve is off the straight line, while the tool's controls hold
    /// `values`: false, as provided.
    fn tab_set(&self, _tab: &str, _values: &Controls) -> bool {
        false
    }

    /// What its header's tooltip says it works on while its controls hold `values`
    /// (`docs/gui.md`, The header's tooltip): its facts' ([`about::Facts::works_on`]), as
    /// provided. A tool whose Works on chooses where it runs says what it chooses, as
    /// Curves' does (decision 151).
    fn works_on(&self, _values: &Controls) -> Option<about::WorksOn> {
        (self.definition().facts).and_then(|facts| facts.works_on())
    }

    /// The tabs its page shows while its controls hold `values`, of its definition's: a
    /// tool whose tabs each belong to one choice shows those of the option chosen, as Dynamic
    /// range shows its chosen method's (decision 142). Every tab, as provided.
    fn tabs(&self, _values: &Controls) -> &'static [Tab] {
        self.definition().tool.tabs
    }

    /// The operations of those it owns that run while the edit holds `values` for it,
    /// where it chooses among them, as Dynamic Range runs its chosen method's alone
    /// (decision 142): while the tool is on, each is planned, at its defaults where its
    /// binding sets nothing, and every other operation it owns is left out, as for a tool
    /// turned off. `None`, as provided: its operations run as the plan's rules say.
    fn runs(&self, _values: &ToolValues) -> Option<&'static [&'static str]> {
        None
    }

    /// The controls its reset keeps, each at the value the edit holds, unmarked, as Dynamic
    /// range keeps its method (decision 142); every other goes back to its default. None,
    /// as provided.
    fn reset_keeps(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether a switched tool's being on plans the first instance of each operation it
    /// owns, at the operation's defaults where its binding sets nothing (decision 32):
    /// true, as provided. False for a tool each of whose instances runs only while its
    /// binding sets it, as Levels', which runs none at its defaults (decision 150), and
    /// Lens correction's, whose binding sets its method at its defaults but sets nothing
    /// where the method cannot apply to the photo. Such a tool, bound only while on, may
    /// set parameters at its defaults ([`check::sweep`]).
    fn planned_while_on(&self) -> bool {
        true
    }

    /// Whether every instance of each operation it owns runs at the operation's second
    /// slot, after the tone mappers, while the edit holds `values` for it, as Curves' Works
    /// on Final tones (decision 151): all of its instances together, each where its
    /// manifest declares one. False, as provided: at their first.
    fn second_slot(&self, _values: &ToolValues) -> bool {
        false
    }

    /// Values saved by version `from`, brought up to this version. A tool raises its
    /// version, and migrates, whenever a control's meaning or its binding changes, so an
    /// old edit keeps its look.
    fn migrate(&self, _from: u32, values: ToolValues) -> ToolValues {
        values
    }
}

/// A tool's values saved before it became switched (decision 32), as its migration
/// gives them back: on with every value, where they rendered something then, else off,
/// their values dropped, since they rendered nothing, and their marks kept. A tool that
/// becomes switched raises its version, and its [`ProcessingTool::migrate`] says whether an
/// older edit rendered, writing first, where darktable's defaults differ from the older
/// version's, those older defaults, so each edit binds what it bound.
pub fn switched_from(mut values: ToolValues, rendered: bool) -> ToolValues {
    if !rendered {
        let set: Vec<String> = values.values().map(|(id, _)| id.to_owned()).collect();
        for id in set {
            values.remove(&id);
        }
    }
    values.set_enabled(rendered);
    values
}

/// Why a tool cannot run its auto adjust now ([`ProcessingTool::auto_adjust_ready`],
/// decision 143): the id of a message in the tool's words, which its wand's tooltip says,
/// as Exposure's in Automatic mode, "Automatic mode already sets the exposure".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reason(pub &'static str);

/// Why the session says a readout's reading cannot come, as a tool's auto adjust reads it
/// ([`ProcessingTool::auto_adjust_ready`], decision 156).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoReading {
    /// Its operation is not planned, as while its tool is off.
    NotPlanned,
    /// Its operation's input is larger than one storage binding of the graphics card,
    /// which the readout's pass binds whole (decision 14), as a 61 MP mosaic on lavapipe.
    TooLarge,
}

/// When darktable's panel updates its memory of a tool ([`ProcessingTool::remember`],
/// decision 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment<'a> {
    /// The photo opened, before it is first redrawn: darktable's `change_image`.
    Opened,
    /// The tool reset by its header's reset, before it is redrawn: darktable's
    /// `gui_reset`.
    Reset,
    /// The tool redrawn, darktable's `gui_update`: wherever [`ProcessingTool::redrawn`]
    /// runs, after a reset of the tool, [`Moment::Reset`] first, and after a preset or a
    /// reset of the edit that changed it, as darktable runs `gui_update` once their
    /// parameters are written.
    Redrawn,
    /// A control, or a lossless view's coordinate, moved by a command that set or reset
    /// it: darktable's `gui_changed` and its sliders' callbacks.
    Moved(&'a str),
}

/// A value of the photo's for a row's label ([`ProcessingTool::label_value`], decision 88):
/// plain data, which a client writes with its unit, `unit-<unit>-value`, in the language's
/// number format.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LabelValue {
    pub value: f32,
    pub unit: Unit,
    pub format: ValueFormat,
}

/// How a [`LabelValue`]'s number is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ValueFormat {
    /// As a camera writes its exposure bias, in thirds: "−⅔", "+1⅓", "+½", "0"; with
    /// one decimal, signed, where it is no third and no half: "+0.7", and whole where it
    /// rounds to a whole number at one decimal: "0", "+1".
    Thirds,
    /// With this many decimals, signed: "+1.0".
    Decimals(u8),
}

/// How close to a third or a half a value written in thirds must be to be written as
/// one: a camera's bias read from its metadata may be −0.67 as well as −⅔.
const THIRDS_TOLERANCE: f32 = 0.01;

impl LabelValue {
    /// The number as `format` writes it, its digits through `number`, the language's
    /// number format (`value`, decimals, signed), as `Translator::format_number` writes
    /// it; the unit is the client's to add.
    pub fn write(&self, number: impl Fn(f64, usize, bool) -> String) -> String {
        match self.format {
            ValueFormat::Decimals(decimals) => {
                number(f64::from(self.value), usize::from(decimals), true)
            }
            ValueFormat::Thirds => {
                let whole = self.value.abs().trunc();
                let part = self.value.abs() - whole;
                let near = |to: f32| (part - to).abs() <= THIRDS_TOLERANCE;
                // Rounded to the one decimal it would be written with, so a value that
                // rounds to a whole number is written as one, never "+1.0" or "+0.0".
                let tenths = (self.value.abs() * 10.0).round();
                let (whole, glyph) = if near(0.0) {
                    (whole, "")
                } else if near(1.0) {
                    (whole + 1.0, "")
                } else if near(1.0 / 3.0) {
                    (whole, "⅓")
                } else if near(0.5) {
                    (whole, "½")
                } else if near(2.0 / 3.0) {
                    (whole, "⅔")
                } else if tenths % 10.0 == 0.0 {
                    (tenths / 10.0, "")
                } else {
                    let rounded = (tenths / 10.0).copysign(self.value);
                    return number(f64::from(rounded), 1, true);
                };
                if whole == 0.0 && glyph.is_empty() {
                    return number(0.0, 0, false);
                }
                let sign = if self.value < 0.0 { "−" } else { "+" };
                let digits = if whole == 0.0 {
                    String::new()
                } else {
                    number(f64::from(whole), 0, false)
                };
                format!("{sign}{digits}{glyph}")
            }
        }
    }
}

/// One operation parameter's value: what a binding sets, and what the session reports
/// for the parameters no tool owns. `Clone`, not `Copy`, since a value may be a text
/// (decision 169).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub operation: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub param: Id,
    pub value: Value,
    /// The instance of the operation it sets (decision 140): 0 its first, the default,
    /// and the only one of a parameter no tool owns.
    #[serde(default)]
    pub instance: u32,
}

impl Setting {
    /// A parameter of the operation's first instance, 0.
    pub const fn new(operation: &'static str, param: &'static str, value: Value) -> Self {
        Self {
            operation,
            param,
            value,
            instance: 0,
        }
    }

    /// The same parameter of the operation's instance `instance` (decision 140).
    pub fn at_instance(self, instance: u32) -> Self {
        Self { instance, ..self }
    }
}

/// An operation parameter a tool owns, of one instance of the operation (decision 140).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    pub operation: &'static str,
    pub param: &'static str,
    /// 0 the operation's first, as every tool but one over several instances owns.
    pub instance: u32,
}

impl Owned {
    /// A parameter of the operation's first instance, 0.
    pub const fn new(operation: &'static str, param: &'static str) -> Self {
        Self {
            operation,
            param,
            instance: 0,
        }
    }

    /// The same parameter of the operation's instance `instance` (decision 140).
    pub const fn at_instance(self, instance: u32) -> Self {
        Self { instance, ..self }
    }
}

/// Each operation's parameters for an unedited photo: exactly its
/// `Operation::defaults(image)`, every parameter resolved over its schema. A binding
/// writes a relative control over it; a layer, in Phase 4, may bind over a base of its
/// own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Base(BTreeMap<&'static str, ParamValues>);

impl Base {
    pub fn new(operations: &[&dyn Operation], image: &ImageContext) -> Self {
        let resolved = operations.iter().map(|operation| {
            let defaults = operation.defaults(image);
            let params = operation
                .schema()
                .resolve_over(&defaults, &ParamValues::new())
                .unwrap_or(defaults);
            (operation.manifest().id, params)
        });
        Self(resolved.collect())
    }

    /// The operation's parameters, if it is one of those given.
    pub fn params(&self, operation: &str) -> Option<&ParamValues> {
        self.0.get(operation)
    }

    pub fn get(&self, operation: &str, param: &str) -> Option<Value> {
        self.params(operation)?.get(param)
    }

    /// A number parameter's value. A binding reads only parameters it owns, which
    /// [`check::accept`] holds to exist, so a missing one is a bug in the tool.
    pub fn float(&self, operation: &str, param: &str) -> f32 {
        match self.get(operation, param) {
            Some(Value::Float(value)) => value,
            other => panic!("{operation}.{param}: expected a number, got {other:?}"),
        }
    }

    /// A boolean parameter's value; see [`Self::float`].
    pub fn flag(&self, operation: &str, param: &str) -> bool {
        match self.get(operation, param) {
            Some(Value::Bool(value)) => value,
            other => panic!("{operation}.{param}: expected true or false, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `value` as `format` writes it, its digits as English writes them, `−` for minus.
    fn written(value: f32, format: ValueFormat) -> String {
        let number = |value: f64, decimals: usize, signed: bool| {
            let digits = format!("{:.decimals$}", value.abs());
            match (value < 0.0, signed) {
                (true, _) => format!("−{digits}"),
                (false, true) => format!("+{digits}"),
                (false, false) => digits,
            }
        };
        let unit = Unit::Ev;
        LabelValue {
            value,
            unit,
            format,
        }
        .write(number)
    }

    #[test]
    fn thirds_are_written_as_a_camera_writes_its_bias() {
        let thirds = |value| written(value, ValueFormat::Thirds);
        assert_eq!(thirds(-2.0 / 3.0), "−⅔");
        assert_eq!(thirds(-0.67), "−⅔");
        assert_eq!(thirds(4.0 / 3.0), "+1⅓");
        assert_eq!(thirds(1.33), "+1⅓");
        assert_eq!(thirds(0.0), "0");
        assert_eq!(thirds(-0.5), "−½");
        assert_eq!(thirds(2.0), "+2");
        assert_eq!(thirds(-0.995), "−1");
        // No third and no half: one decimal, signed.
        assert_eq!(thirds(0.7), "+0.7");
        assert_eq!(thirds(-1.2), "−1.2");
        // Off a whole number by more than the tolerance but rounding to it at one
        // decimal: written whole, never "+0.0" for a negative value nor "+1.0" for 1.
        assert_eq!(thirds(-0.02), "0");
        assert_eq!(thirds(0.04), "0");
        assert_eq!(thirds(0.98), "+1");
        assert_eq!(thirds(1.03), "+1");
        assert_eq!(thirds(-1.96), "−2");
        assert_eq!(thirds(0.06), "+0.1");
        assert_eq!(thirds(-0.06), "−0.1");
    }

    #[test]
    fn decimals_are_written_signed() {
        assert_eq!(written(1.0, ValueFormat::Decimals(1)), "+1.0");
        assert_eq!(written(0.5, ValueFormat::Decimals(1)), "+0.5");
        assert_eq!(written(-0.25, ValueFormat::Decimals(2)), "−0.25");
    }

    /// A retired id taken again belongs to the tool that took it, which reads its
    /// values, so it leaves the list.
    #[test]
    fn no_retired_id_is_a_built_in_tool_s() {
        for id in RETIRED {
            assert!(
                !TOOLS.iter().any(|tool| tool.definition().tool.id == *id),
                "{id} is retired and built in"
            );
        }
    }
}
