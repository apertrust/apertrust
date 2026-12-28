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

//! The tool panel renderer (`docs/gui.md`, Tool panels from definitions; decision 28):
//! any tool's section, drawn from its definition and the session mirror's values, with
//! no code of the tool's own.
//!
//! - The section is `Section::edits()`: its rocker at its header's start (decision 115),
//!   its title, its tabs when it has more than one, the auto-adjust wand where its
//!   definition has one (`ProcessingDefinition::auto_adjust`, decision 143), disabled with
//!   why while it cannot run, sending `Change::AutoAdjust`,
//!   presets opening the tool's presets' pull-down (`presets.rs`, decision 106), and
//!   options holding the app's items, the tool's and the layout's. Closed, it shows its
//!   header alone. A click on the rocker, or Space on it, turns the tool on or off
//!   ([`Change::Enable`]) and never opens or closes it.
//! - Each row is a design-system component: a slider is a `SliderRow`, its track over
//!   darktable's soft range where the definition gives one, a choice a `Choice` in its
//!   Blended style, darktable's combobox, with its kept marker (decision 42), or
//!   `Segmented`, every option drawn and those the photo does not list disabled with
//!   their reasons (decision 88), a toggle a `ToggleRow`, a plain group a `PlainGroup`, a
//!   collapsible group a `CollapsibleGroup` (decision 100), a group first in its container,
//!   a tool's body, a tab or a group, drawing no space above it, a curve of points a
//!   `Curve`, drawn through
//!   the curve the tool says it renders, and the tone equalizer's graph of its bands an
//!   `Equalizer`, drawn through the curve the tool says it renders through them. The
//!   closed registry's other painted widgets join with the tools that use them.
//! - A preset row (decision 2) is a Blended `Choice`, with no marker, showing the option
//!   the session reports the controls hold, or Custom, which is no option; the options this
//!   photo cannot have are listed disabled, and choosing one applies it as one change.
//! - A slider row naming a lossless view's coordinate (decision 2) shows it as the session
//!   reports it, and sets, resets and keeps it as a control. While a change is pending,
//!   [`Pending::show`](crate::mirror::pending::Pending::show) moves the view's controls and
//!   its coordinates as the session will, through the tool's own `view` and `unview`, so a
//!   drag follows at once.
//! - The page is darktable's (decision 29): the rows before every tab's, the
//!   open tab's, then those after; rows that follow another control's mode only while it
//!   holds one of their values; a choice's options its operation does not port listed
//!   disabled. A row the session reports hidden on the photo is not drawn, Exposure's
//!   two camera rows where the photo gives them nothing to do, and a toggle the photo
//!   gives a value shows it after its label, "Undo exposure compensation −⅔ EV"
//!   (decision 88). A collapsible group's open state is the app's, kept in settings,
//!   and its "N set" counts the controls it shows that are off their defaults.
//!   darktable's own settings for a tool, which no edit stores, are drawn disabled until
//!   what uses them is built.
//! - A tab with no rows is drawn disabled: nothing is behind it yet.
//! - A colour picker (decision 79; `docs/pickers.md`, The picker button) is the design
//!   system's `PickerButton`: on a slider's quad in its quad mode, and in a line of pickers
//!   as toggle buttons at the row's end, each on while its picker is the active one, and
//!   disabled with the reason on a photo not yet live or open for viewing only. A press
//!   comes back as [`Change::PhotoMode`]. A one-shot picker's (`Picker::once`) is a text
//!   or an icon button, never lit, whose press comes back as [`Change::Once`]. Only the
//!   tools whose pick is built draw theirs ([`PICKING`](picker_rows::PICKING)): a quad
//!   with nothing behind it is not drawn.
//! - Values, defaults and marks come from the mirror, a control that can change nothing on
//!   the photo, or that another control's value disables (decision 30), is drawn disabled
//!   as the mirror reports it, keeping its value, and everything the user does comes back
//!   as a [`Change`]: the session's commands, which the app sends through its pending
//!   values so a slider never jumps back, and the section's own state, which the app keeps.
//!   While a change is pending, [`Pending::show`](crate::mirror::pending::Pending::show)
//!   moves availability with the values, through the tool's own `available`.

use std::collections::BTreeMap;

use apertrust_color::colour_balance::{self, TRACK_STOPS};
use apertrust_engine::session::{ControlValue, Mark, PickKeys};
use apertrust_tools::{
    Controls, Curve, ProcessingTool, Tab, TemperatureScale, Track, Typed, messages,
};
use apertrust_ui::Translator;
use apertrust_ui::components::{self as parts, PickerAction};
use eframe::egui;

use crate::actions::ActionId;

mod colour_wheels;
mod curves;
pub mod header;
mod lens_list_row;
mod levels;
pub mod line_rows;
pub mod page;
pub mod picker_rows;
pub mod processing;
pub mod utility;

/// The message of the tool or utility `id`'s title: a utility's `section-<id>`, a
/// processing tool's `tool-<id>-title`.
pub fn title_message(id: &str) -> String {
    match apertrust_tools::utility::utility(id) {
        Some(_) => messages::utility_title(id),
        None => messages::title(id),
    }
}

/// The title of the tool or utility `id`, in `words`.
pub fn tool_title(words: &Translator, id: &str) -> String {
    words.text(&title_message(id))
}

/// What the user did to a tool's section this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A control's new value, `done` on the last change of a gesture: `SetControl`. A
    /// lossless view's coordinate is set, reset and kept as a control (decision 2).
    Set {
        tool: &'static str,
        control: &'static str,
        value: ControlValue,
        done: bool,
    },
    /// A slider popup closed putting back what it opened with, after its value had moved
    /// (decision 42): `CancelGesture`, the tool as it was before the gesture's first change.
    Cancel { tool: &'static str },
    /// A control back to its default, by a double-click or Delete: `ResetControl`.
    Reset {
        tool: &'static str,
        control: &'static str,
    },
    /// The marker, keeping or releasing a control, or a coordinate's view's controls: `Keep`.
    Keep {
        tool: &'static str,
        control: &'static str,
        kept: bool,
    },
    /// A lens list row's list opened ([`apertrust_tools::Row::LensList`]): the app asks the
    /// session for the control's names, `Command::TextChoices`, and keeps the answer for the
    /// row ([`lens_list_row::Names`]). It changes nothing.
    AskNames {
        tool: &'static str,
        control: &'static str,
    },
    /// The header's reset: `ResetTool`.
    ResetTool { tool: &'static str },
    /// The header's rocker (decision 115): a tool that is not always on turned on with the
    /// values it kept, or off keeping them, `Enable`.
    Enable { tool: &'static str, on: bool },
    /// Several of these changes as one history step, `Step { source: You }` (decision 78):
    /// the tone equalizer's release of the bands a drag moved, and its reset of the bands.
    Step(Vec<Change>),
    /// One of darktable's buttons at a row's end, run on the values shown: the app sends
    /// the controls the tool's `action` writes as one `SetControls`, one change.
    Action {
        tool: &'static str,
        action: &'static str,
        values: Controls,
    },
    /// A `Compute` end item, worked out by the session from the tool's readouts:
    /// `Compute` (decision 107).
    Compute {
        tool: &'static str,
        compute: &'static str,
    },
    /// An option of a preset row, its own or one the photo lists, setting the controls it
    /// writes: `ApplyPreset`.
    ApplyPreset {
        tool: &'static str,
        preset: &'static str,
        option: String,
    },
    /// Text typed in a preset row that takes it ([`apertrust_tools::PresetRow::typed`]),
    /// that is no enabled option's words: the app sends what the tool parses it into as one
    /// `SetControls`, or keeps the tool's refusal for the row.
    Typed {
        tool: &'static str,
        preset: &'static str,
        text: String,
    },
    /// A value typed in a worked field of a line of fields
    /// ([`apertrust_tools::FieldOf::Worked`]): the app sends what the tool's `field` writes
    /// for it on the values shown as one `SetControls`, or keeps the tool's refusal for the
    /// field.
    Field {
        tool: &'static str,
        field: &'static str,
        value: f32,
    },
    /// The section opened or closed: the app's own state; `shift`, Shift held on the
    /// header, does the opposite of Open one processing tool at a time.
    Toggle { tool: &'static str, shift: bool },
    /// Another of the section's tabs: the app's own state.
    Tab { tool: &'static str, tab: usize },
    /// Another of its colour wheels selected, counted from 0 (decision 138): the app's own
    /// state for the run, never a history step.
    Wheel { tool: &'static str, wheel: usize },
    /// The tool's tabs shown as sliders or as their second view (`docs/gui.md`, Show as):
    /// the app's own state, kept in settings by tool, never in the edit.
    ShowAs {
        tool: &'static str,
        shown: apertrust_ui::components::ShownAs,
    },
    /// One of its collapsible groups opened or closed: the app's own state, kept in
    /// settings by tool and group, never in the edit.
    Group {
        tool: &'static str,
        group: &'static str,
    },
    /// The More line or ⋯'s Show All Controls pressed (decision 152): the tool's rows behind
    /// More shown (`open`) or hidden again, the app's own state, kept in settings by tool,
    /// never in the edit.
    More { tool: &'static str, open: bool },
    /// A colour picker's button pressed, with the keys held: `PhotoModeCommand::On`, or
    /// `Off` for the picker on, since `On` for it would start it again (`docs/pickers.md`,
    /// Against darktable).
    PhotoMode {
        tool: &'static str,
        picker: &'static str,
        action: PickerAction,
        keys: PickKeys,
    },
    /// A one-shot picker's button pressed (`Picker::once`), with the keys held:
    /// `PhotoModeCommand::Once` over the whole photo, the picker never left on
    /// (`docs/pickers.md`, A one-shot pick).
    Once {
        tool: &'static str,
        picker: &'static str,
        keys: PickKeys,
    },
    /// The tool's wand: its auto adjust, sent as `Command::AutoAdjust` with its pickers'
    /// settings as the app keeps them (decision 143).
    AutoAdjust { tool: &'static str },
    /// One of the tool's settings, kept by the app in its settings, never in the edit
    /// (decision 29): `done` on the last change of a gesture, when the app sends those of
    /// the tool's settings its pickers read as `PhotoModeCommand::Settings`, where they
    /// read this one.
    Setting {
        tool: &'static str,
        setting: &'static str,
        value: ControlValue,
        done: bool,
    },
    /// A reference cleared, ⋯ › Clear Reference (decision 88): all its settings gone from
    /// the app's, which sends those of the tool's settings its pickers read as
    /// `PhotoModeCommand::Settings`.
    ClearReference {
        tool: &'static str,
        values: &'static [&'static str],
        photo: &'static str,
    },
    /// An item of the tool's ⋯ chosen (decision 93): its registry action, which the app
    /// runs as its keys run it.
    Run(ActionId),
    /// Show Tool at a row's end ([`apertrust_tools::End::Show`], decision 27): the tool
    /// `tool` shown, its section opened and scrolled to, the app's own state.
    Show { tool: &'static str },
    /// A `View` end item pressed ([`apertrust_tools::End::View`], decision 107): the tool's
    /// view `view` shown on the photo in place of the render, or none, view state the
    /// session holds: `ShowView`.
    View {
        tool: &'static str,
        view: Option<&'static str>,
    },
    /// An item of the tool's presets chosen (decision 106): a preset applied, or
    /// one of the items that save them.
    Preset {
        tool: &'static str,
        item: crate::presets::Item,
    },
}

/// Whether a collapsible group is open when settings have not kept it otherwise: closed,
/// as darktable's start (decision 29).
pub const GROUP_OPEN: bool = false;

/// The tab each tool's section shows, the first by default (`docs/gui.md`, A frame).
/// Whether a section is open is the shell's, which settings keep (`Shell::section_open`,
/// by the tool's id), else as the tool declares it at first
/// ([`apertrust_tools::ToolDefinition::open_at_first`]); the tab lasts for the run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panels {
    tabs: BTreeMap<&'static str, usize>,
    /// The colour wheel selected in each tool that has them, the board's first until one
    /// is chosen ([`colour_wheels::FIRST`]).
    wheels: BTreeMap<&'static str, usize>,
    /// The tool's refusal of the text last typed in a preset row, or of the value last
    /// typed in a worked field, by tool and where it was typed, with the widget that had
    /// the focus as it came, the row: shown as the row's or the field's error state until
    /// another change or the focus leaves that widget.
    refused: Option<(&'static str, Typing, Typed, Option<egui::Id>)>,
    /// The open whose photo's warning lines were said as its values arrived (decision 27),
    /// so each photo's are said once.
    warned: Option<u64>,
    /// The names the lens list row opened last asked for, and its answer.
    pub names: lens_list_row::Names,
}

/// Where a tool refused what was typed ([`Panels`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Typing {
    /// A preset row, by its id.
    Preset(&'static str),
    /// A worked field of a line of fields, by its id ([`apertrust_tools::FieldOf::Worked`]).
    Worked(&'static str),
}

impl Panels {
    pub fn tab(&self, tool: &str) -> usize {
        self.tabs.get(tool).copied().unwrap_or_default()
    }

    /// The tabs `tool` shows while its controls hold `values` (`ProcessingTool::tabs`),
    /// and the one selected of them, the selection kept within them: Dynamic Range's
    /// chosen method's (decision 142), Colours selected under AgX showing Sigmoid's
    /// Colours on a switch, and AgX's again on a switch back. The tool's code runs on the UI thread, so
    /// one that panics shows every tab.
    pub fn shown_tabs(
        &self,
        tool: &dyn ProcessingTool,
        values: &Controls,
    ) -> (&'static [Tab], usize) {
        let tabs = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tool.tabs(values)))
            .unwrap_or(tool.definition().tool.tabs);
        let id = tool.definition().tool.id;
        (tabs, self.tab(id).min(tabs.len().saturating_sub(1)))
    }

    /// The colour wheel selected in `tool`, counted from 0.
    pub fn wheel(&self, tool: &str) -> usize {
        self.wheels
            .get(tool)
            .copied()
            .unwrap_or(colour_wheels::FIRST)
    }

    /// Applies a change of tab or of the colour wheel selected; the others are the app's.
    pub fn apply(&mut self, change: &Change) {
        match *change {
            Change::Tab { tool, tab } => {
                self.tabs.insert(tool, tab);
            }
            Change::Wheel { tool, wheel } => {
                self.wheels.insert(tool, wheel);
            }
            _ => {}
        }
    }

    /// Why `tool` refused the text last typed in its preset row `preset`, if it did.
    pub fn refused(&self, tool: &str, preset: &str) -> Option<Typed> {
        self.refused
            .filter(|&(at, typing, ..)| {
                at == tool && matches!(typing, Typing::Preset(row) if row == preset)
            })
            .map(|(_, _, why, _)| why)
    }

    /// Why `tool` refused the value last typed in its worked field `field`, if it did.
    pub fn refused_worked(&self, tool: &str, field: &str) -> Option<Typed> {
        self.refused
            .filter(|&(at, typing, ..)| {
                at == tool && matches!(typing, Typing::Worked(id) if id == field)
            })
            .map(|(_, _, why, _)| why)
    }

    /// Keeps `why`, the tool's refusal of the text typed in its preset row `preset`, while
    /// `focused`, the widget with the focus as it came, the row, keeps it.
    pub fn refuse(
        &mut self,
        tool: &'static str,
        preset: &'static str,
        why: Typed,
        focused: Option<egui::Id>,
    ) {
        self.refused = Some((tool, Typing::Preset(preset), why, focused));
    }

    /// Keeps `why`, the tool's refusal of the value typed in its worked field `field`,
    /// while `focused`, the widget with the focus as it came, keeps it: none where the
    /// field let it go with Enter, so until another widget takes it.
    pub fn refuse_worked(
        &mut self,
        tool: &'static str,
        field: &'static str,
        why: Typed,
        focused: Option<egui::Id>,
    ) {
        self.refused = Some((tool, Typing::Worked(field), why, focused));
    }

    /// Ends the refusal shown once the focus has left the row it came to: `focused`, the
    /// widget with the focus now.
    pub fn forget_unfocused_refusal(&mut self, focused: Option<egui::Id>) {
        if self.refused.is_some_and(|(.., kept)| kept != focused) {
            self.refused = None;
        }
    }

    /// Ends the refusal shown, as any change but typed text or a typed value does, and a
    /// photo opening.
    pub fn forget_refusal(&mut self) {
        self.refused = None;
    }

    /// Whether the warning lines of the photo the open numbered `open` are still to be said,
    /// noting them said: true once a photo.
    pub fn warn_once(&mut self, open: u64) -> bool {
        self.warned.replace(open) != Some(open)
    }
}

/// darktable's lightness track: the grey of each lightness from `min` to `max`, the
/// slider's range, at its 20 stops (`DT_BAUHAUS_SLIDER_MAX_STOPS`), as `_paint_hue` sets
/// them.
fn lightness_ramp(min: f32, max: f32) -> parts::Track {
    const STOPS: usize = 20;
    let greys: Vec<[f32; 3]> = (0..STOPS)
        .map(|i| {
            let lightness = min + i as f32 / (STOPS - 1) as f32 * (max - min);
            apertrust_tools::pick::Patch::of_lch([lightness, 0.0, 0.0]).srgb
        })
        .collect();
    over_range(&greys, (min, max))
}

/// A patch's sRGB, 0 to 1, as the screen shows it.
fn colour(srgb: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = srgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// An f32 as the decimal it was written as: a definition's 0.01 is f32's 0.0099999998,
/// and a slider snapping to that step in f64 would land beside the values it shows.
fn widen(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// A value a slider reports, rounded to the decimals its row shows and kept in the
/// control's range: a key step with Ctrl moves a tenth of a step, and a control set to
/// 0.1 while its row shows "0" would change the image while it reads as untouched.
fn shown_as(value: f64, decimals: u8, min: f32, max: f32) -> f32 {
    let scale = 10f64.powi(i32::from(decimals));
    let rounded = ((value * scale).round() / scale) as f32;
    rounded.clamp(min, max)
}

fn mark(mark: Option<Mark>) -> parts::Mark {
    match mark {
        Some(Mark::Kept) => parts::Mark::Kept,
        Some(Mark::Auto) => parts::Mark::Auto,
        None => parts::Mark::None,
    }
}

/// A colour track over the values `(min, max)`: its colour stops `stops`, encoded sRGB,
/// evenly spaced from `min` to `max`. The track shows the part of it over the span its row
/// shows, which widens the track past what it was set over, each place then showing the
/// colour of its value (`_draw_baseline`).
fn over_range(stops: &[[f32; 3]], (min, max): (f32, f32)) -> parts::Track {
    if max <= min || stops.len() < 2 {
        return parts::Track::Plain;
    }
    let last = (stops.len() - 1) as f32;
    parts::Track::Ramp {
        domain: (f64::from(min), f64::from(max)),
        stops: (stops.iter().enumerate())
            .map(|(i, &srgb)| (i as f32 / last, colour(srgb)))
            .collect(),
    }
}

/// AgX's `stops`, each at its place in the hard range `range`, painted as a ramp over it.
fn agx_track(stops: &[(f32, [f32; 3])], range: (f32, f32)) -> parts::Track {
    parts::Track::Ramp {
        domain: (f64::from(range.0), f64::from(range.1)),
        stops: (stops.iter())
            .map(|&(place, srgb)| (place, colour(srgb)))
            .collect(),
    }
}

/// The design system's track for a definition's, of a control whose range is `range` and
/// whose track spans `span` at rest, in the row's units. The lightness ramp's greys,
/// darktable's luminance ramp and Primaries' lie over the range, and darktable's chroma
/// ramp over the span, so a chroma's track runs from white to its full hue however narrow
/// its soft range, Colour Balance's Global's 0 to 1 % among them (decision 138). The row
/// places the stops over the span it shows: a ramp over the range shows the colour of each
/// value past the soft range once the track widens, a chroma's holds its full hue there. A
/// chroma or purity track's hue is `value_of` its hue control, the value shown, plain while
/// it has none.
/// Saturation bands are not drawn yet, so those tracks are plain (`docs/gui.md`, the
/// renderer's gaps).
fn track(
    track: Track,
    range: (f32, f32),
    (min, max): (f32, f32),
    value_of: impl Fn(&str) -> Option<f32>,
) -> parts::Track {
    match track {
        // darktable's stops across the range, a purity's from white to its primary at the
        // hue it follows, a Colour Equalizer node's in its hue turned by Range shift, plain
        // while that has none, Colour Calibration's custom light at each hue.
        Track::PrimaryHue(_)
        | Track::PrimaryPurity { .. }
        | Track::TintPurity { .. }
        | Track::Node { .. }
        | Track::IlluminantHue => {
            let hue = track.follows().map_or(Some(0.0), value_of);
            hue.and_then(|hue| apertrust_tools::painted::stops(track, range, hue))
                .map_or(parts::Track::Plain, |stops| over_range(&stops, range))
        }
        // darktable's AgX ramps, fixed: each stop at its place in the hard range, the soft
        // range in view, so the soft span shows the whole ramp (`_paint_slider_gradient`).
        Track::AgxPurity { .. } | Track::AgxHue { .. } => {
            let places = apertrust_tools::painted::agx_stops(track, range, (min, max));
            places.map_or(parts::Track::Plain, |stops| agx_track(&stops, range))
        }
        Track::Temperature => parts::Track::temperature(),
        // Neutral where 0 sits, its green below and its magenta above.
        Track::Tint => parts::Track::tint(-min / (max - min)),
        // darktable's hues across the range, as the wheels' ring places them.
        Track::YrgHue => over_range(&colour_balance::hue_track(), range),
        Track::Lightness => lightness_ramp(range.0, range.1),
        // darktable's greys, each its stop's fraction (`colorbalancergb.c:2070-2079`).
        Track::Luminance => {
            let greys: [[f32; 3]; TRACK_STOPS] =
                std::array::from_fn(|i| [i as f32 / (TRACK_STOPS - 1) as f32; 3]);
            over_range(&greys, range)
        }
        Track::Chroma { hue } => value_of(hue).map_or(parts::Track::Plain, |hue| {
            over_range(&colour_balance::chroma_track(hue), (min, max))
        }),
        Track::Plain | Track::Saturation => parts::Track::Plain,
    }
}

/// The design system's curve along the track for a definition's, darktable's; a
/// temperature's, the Temperature Scale `scale` over the span the track shows.
fn curve(curve: Curve, scale: TemperatureScale) -> parts::SliderCurve {
    match curve {
        Curve::Linear => parts::SliderCurve::Linear,
        Curve::Log10 => parts::SliderCurve::Log10,
        Curve::Custom { set, get } => parts::SliderCurve::Custom { set, get },
        Curve::Temperature => {
            let (set, get) = scale.curve();
            parts::SliderCurve::Spanned { set, get }
        }
    }
}

#[cfg(test)]
mod tests;
