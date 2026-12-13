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

//! Rows that store nothing: preset rows and a lossless view's coordinates.

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::ProcessingDefinition;
use super::{ControlError, Unit};
use crate::values::ControlValue;

/// Whether a picker takes a point, an area or either: darktable's
/// `DT_COLOR_PICKER_POINT`, `_AREA` and `_POINT_AREA`. One with both turns on as an area
/// with a right-click or Ctrl-click, else as a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PickerKind {
    Point,
    Area,
    PointArea,
}

/// The space a picker reads each pixel in, darktable's `picker_cst`
/// (`dt_color_picker_helper`). In a space with a hue the fourth channel is the third moved
/// half a turn, so a hue round 0 has a minimum and a maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    /// The stage's own values: the mosaic in the raw stage, per CFA colour, camera RGB,
    /// the working space.
    Operation,
    /// LCh, for a Lab stage (`dt_Lab_2_LCH`).
    Lch,
    /// HSL, for an RGB stage (`dt_RGB_2_HSL`).
    Hsl,
    /// JzCzhz, through the working profile's matrix.
    Jzczhz,
    /// The stage's three channels and, as the fourth, the tone the tool's channel tab reads
    /// ([`crate::ProcessingTool::tone`]), a weighted sum of the three, for an RGB stage: so
    /// its minimum and maximum over an area are the tone's own, which no channel's give, as
    /// Curves' Area shades them, luminance on Luma, the mean of the three on RGB.
    Tone,
}

/// Options that each write several of the tool's controls, as White balance's Mode
/// writes its light (decision 2). Nothing is stored under it: the tool gives each
/// option's values for a photo ([`crate::ProcessingTool::preset`]) and says which option
/// the values hold ([`crate::ProcessingTool::matching`]), and the session applies one as
/// one change. Its options are its own, the same on every photo, then, where it declares
/// [`Self::listed`], those the photo lists after them (decision 27).
#[derive(Debug)]
pub struct PresetRow {
    /// snake_case ASCII and permanent, as a control's, and unique among the tool's
    /// controls and preset rows.
    pub id: &'static str,
    /// Option ids, snake_case, in the row's order; none for a row whose options the photo
    /// lists alone.
    pub options: &'static [&'static str],
    /// The controls its options write, each option some or all of them.
    pub controls: &'static [&'static str],
    /// Whether the photo lists options after its own ([`crate::ProcessingTool::listed`]),
    /// as darktable's denoise (profiled) lists its automatic entry and the camera's noise
    /// profiles, and its white balance the camera's presets (decision 27).
    pub listed: bool,
    /// The options that turn a picker of [`ProcessingDefinition::pickers`] on instead of writing
    /// values, each an option of the row and a picker's id, as White balance's Light's
    /// Pick an area… turns its `spot` picker on, as darktable's `_preset_tune_callback`
    /// presses the picker's button. Such an option is its picker's one place where the
    /// row is drawn, or its second door where the row's end holds the picker, as Light's ◎ does; its pick writes the values; [`crate::ProcessingTool::preset`] gives `None`
    /// for it, so it is never applied.
    pub pickers: &'static [(&'static str, &'static str)],
    /// Whether an option takes the tool's follow writes for each control whose value it
    /// changed, after it, in the same change, as a control's change does, a write that
    /// leaves a value as it was taking none ([`crate::ProcessingTool::follow`], rule 13):
    /// Crop's Aspect's, whose darktable callback sets the frame at the aspect (`crop.c:1035`,
    /// `:1071`). False for a row whose options write every control themselves, as
    /// darktable's presets do, White balance's Light among them.
    pub follows: bool,
    /// The refusals of the text the row takes typed, as darktable's editable combobox
    /// (`dt_bauhaus_combobox_set_editable`), each the id of its words
    /// ([`crate::messages::preset_refusal`]); empty for a row that takes no typed text, as
    /// every built row but Crop's Aspect. Where it takes some, text that is no enabled
    /// option's words is the tool's to parse ([`crate::ProcessingTool::typed`]), refused
    /// with one of these.
    pub typed: &'static [&'static str],
    /// Whether the row's Custom, shown where no option matches, says the tool's words for
    /// the values ([`crate::ProcessingTool::custom`], `tool-<tool>-preset-<preset>-custom`)
    /// in place of the shared "Custom", as Crop's Aspect shows a typed ratio, "7:5  1.40".
    pub custom: bool,
    /// Where the photo's listed options and a separator go in the list, and whether the
    /// options have tooltips.
    pub layout: PresetLayout,
}

/// How a preset row's list is laid out ([`PresetRow::layout`]): the plain list is the
/// row's own options in order, then the photo's listed ones, no separator, no tooltips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetLayout {
    /// The row's own option the photo's listed options and their heading come before,
    /// where they are not after all of its own: White balance's Light lists the camera's
    /// presets before Custom. One of the row's options.
    pub listed_before: Option<&'static str>,
    /// The row's own option a separator is drawn before, setting it and the ones after it
    /// apart. One of the row's options.
    pub separator_before: Option<&'static str>,
    /// The row's own option listed only while the controls match it
    /// ([`crate::ProcessingTool::matching`]), chosen, and never applied: a state the list
    /// names, as White balance's From Colour calibration while Colour calibration sets the
    /// light (decision 27). One of the row's options, which
    /// [`crate::ProcessingTool::preset`] gives no values for.
    pub only_matching: Option<&'static str>,
    /// Whether each option has a tooltip of its own, `tool-<tool>-preset-<preset>-option-<option>-promise`
    /// ([`crate::messages::preset_option_promise`]), and each listed option the row's one
    /// sentence, `-listed-promise`, its `$name` the option's label.
    pub tips: bool,
}

impl PresetLayout {
    /// The plain list.
    pub const PLAIN: PresetLayout = PresetLayout {
        listed_before: None,
        separator_before: None,
        only_matching: None,
        tips: false,
    };
}

/// An option a photo lists in a preset row after the row's own
/// ([`crate::ProcessingTool::listed`], decision 27): Denoise (profiled)'s automatic
/// entry, "found ISO 1600", or one of the camera's noise profiles by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    /// The option on this photo alone, which [`crate::ProcessingTool::preset`] takes and
    /// [`crate::ProcessingTool::matching`] may give: never stored in an edit, where the
    /// controls it writes are, so it may be the entry's position or its name. The same
    /// whatever the tool's values, which only its label may follow.
    pub id: String,
    pub label: ListedLabel,
}

/// What a listed option shows ([`Listed::label`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListedLabel {
    /// Shown as given and never translated, as darktable shows a noise profile's name
    /// from its data.
    Text(String),
    /// One of the tool's messages, `tool-<tool>-preset-<preset>-listed-<id>`
    /// ([`crate::messages::preset_listed`]), translated, its arguments whole numbers each
    /// named in it and written in the language's numbers, as "found ISO { $iso }".
    Message {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        id: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id::pairs")]
        args: Vec<(Id, i64)>,
    },
}

/// Why a tool refused the text typed in a preset row ([`crate::ProcessingTool::typed`]):
/// one of the row's refusals ([`PresetRow::typed`]), which names the words the field's
/// tooltip shows, as darktable's message for a ratio it cannot read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typed(pub &'static str);

/// A lossless view of some of the tool's controls, every one a number (decision 2):
/// coordinates that are an exact, invertible change of coordinates of them, or fewer
/// coordinates than controls where the tool's model drops a scale of them, as White
/// balance's temperature and tint drop its three coefficients' (decision 27), `unview`
/// then the inverse up to that scale. Nothing is stored under it: the tool gives the
/// coordinates for the controls' values ([`crate::ProcessingTool::view`]) and the values
/// for coordinates ([`crate::ProcessingTool::unview`]), and the session writes the controls
/// when a coordinate is set, holding the view's other coordinates through the gesture.
#[derive(Debug)]
pub struct View {
    /// snake_case ASCII and permanent, unique among the tool's views.
    pub id: &'static str,
    /// The stored controls it covers, each a number of the tool, each once.
    pub controls: &'static [&'static str],
    /// As many as the controls it covers, or fewer for a model of them, at least one, in
    /// the order [`crate::ProcessingTool::view`] gives them.
    pub coordinates: &'static [Coordinate],
}

/// One coordinate of a [`View`], addressed like a control: its id names it in a tool
/// command, and its words are a control's ([`crate::messages`]).
#[derive(Debug)]
pub struct Coordinate {
    /// snake_case ASCII and permanent, unique among the tool's controls, preset rows
    /// and coordinates.
    pub id: &'static str,
    /// What a command may set it to, `min..=max`. The controls' values may give it one
    /// outside, which a slider shows at its end.
    pub min: f32,
    pub max: f32,
    /// What a key or a scroll step moves it by.
    pub step: f32,
    pub unit: Option<Unit>,
}

impl Coordinate {
    /// `value` as this coordinate's number, if it is a number in its range.
    pub fn check(&self, value: &ControlValue) -> Result<f32, ControlError> {
        let control = self.id;
        match *value {
            // Also refuses NaN, which no range contains.
            ControlValue::Number(number) if (self.min..=self.max).contains(&number) => Ok(number),
            ControlValue::Number(number) => Err(ControlError::OutOfRange {
                control,
                value: f64::from(number),
                min: f64::from(self.min),
                max: f64::from(self.max),
            }),
            _ => Err(ControlError::WrongKind {
                control,
                expected: "a number",
            }),
        }
    }
}

#[cfg(test)]
mod tests;
