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

//! The colour pickers' rows (decision 79; `docs/pickers.md`, The picker button): which
//! tools' pickers the panel draws ([`PICKING`], [`Pickers`]), a picker's button, a line of
//! pickers with its readout, a reference row and the last pick's warnings, and a picker's input
//! and target patches.

use apertrust_engine::session::{ControlValue, PhotoModeRef};
use apertrust_tools::{PickerKind, ProcessingTool, ReadoutDef, Row, SettingRow, messages};
use apertrust_ui::Tip as _;
use apertrust_ui::components::{
    self as parts, ButtonState, PickerAction, PickerButton, Reference, ReferenceAction,
    ReferenceRow, WarningRow,
};
use apertrust_ui::i18n::Args;
use eframe::egui;

use super::processing::Page;
use super::{Change, colour};
use crate::pickers::Picked;
use crate::settings::ToolSettings;

/// The tools whose pickers the panel draws: those whose pick is built, each joining with
/// it (`docs/pickers.md`, The plan): Exposure's, White balance's, at the end of Light,
/// Colour calibration's, on its readout row, Colour balance RGB's six quads, and AgX's
/// four quads and Auto tune levels' row. Until then a tool's quad, its picker rows'
/// buttons and its patches' input are not drawn, as a quad with nothing behind it is not,
/// and a preset option that turns its picker on is drawn disabled.
pub const PICKING: &[&str] = &[
    "exposure",
    "white_balance",
    "colour_calibration",
    "colorbalancergb",
    "agx",
];

/// The colour pickers as a section draws them.
#[derive(Clone, Copy)]
pub struct Pickers<'a> {
    /// The tools whose pickers are drawn ([`PICKING`]).
    pub drawn: &'a [&'a str],
    /// The photo mode on, of any kind, as the app shows it: a picker's button, and an
    /// Adjust photo mode's (`End::Mode`), lit while theirs is.
    pub on: Option<PhotoModeRef>,
    /// Whether they can be pressed, an Adjust photo mode's button too: the photo live and
    /// not open for viewing only.
    pub enabled: bool,
    /// Why not, where there is a reason to tell: the photo opening, or open for viewing
    /// only.
    pub why: Option<&'a str>,
    /// The tools' settings as the app keeps them: a setting kept there is drawn live,
    /// any other disabled at its default until what uses it is built.
    pub settings: &'a ToolSettings,
    /// What the tools' picks showed on the photo, for their patches.
    pub picked: &'a Picked,
    /// The photo open or opening, which a reference measured on it names as this photo.
    pub photo: Option<&'a std::path::Path>,
    /// Whether the photo at a path a reference keeps was found gone (decision 88).
    pub gone: &'a dyn Fn(&str) -> bool,
}

/// No photo found gone, as before any is asked after.
#[cfg(test)]
pub fn none_gone(_: &str) -> bool {
    false
}

/// No tool setting kept and nothing picked.
#[cfg(test)]
static NO_SETTINGS: ToolSettings = ToolSettings::new();
#[cfg(test)]
static NOTHING_PICKED: Picked = Picked::new();

#[cfg(test)]
impl Pickers<'static> {
    /// No tool's pickers drawn.
    pub const NONE: Self = Pickers {
        drawn: &[],
        on: None,
        enabled: true,
        why: None,
        settings: &NO_SETTINGS,
        picked: &NOTHING_PICKED,
        photo: None,
        gone: &none_gone,
    };

    /// The pickers of [`PICKING`]'s tools drawn, none on.
    pub const DRAWN: Self = Pickers {
        drawn: PICKING,
        ..Self::NONE
    };
}

/// A reference row (`Row::Reference`, decision 88), the design system's `ReferenceRow`:
/// its label the picker's, the reference as the app keeps it, its patch the grey of its L,
/// or the colour of its L, h and c, its values, and the name of the photo it was measured
/// on, "this photo" where that is the photo open, dimmed once found gone; "measuring…"
/// while its picker is on, "none" with none set. Its picker's button as the tool's other
/// pickers' are, and ⋯ with Clear Reference, every setting gone, and Set Reference from an
/// Area, a press of its picker. Drawn only where its tool draws its pickers.
pub(super) fn reference_row(
    ui: &mut egui::Ui,
    page: &Page,
    picker: &'static str,
    values: &'static [&'static str],
    photo: &'static str,
    changes: &mut Vec<Change>,
) {
    let Some((_, button)) = page.button(ui.ctx(), picker) else {
        return;
    };
    let words = page.words;
    let tool = page.tool.definition().tool.id;
    let [label, _, promise, _, _] = messages::picker(tool, picker).map(|id| words.text(&id));
    let [
        value_id,
        value_lch_id,
        photo_id,
        this_id,
        none,
        measuring,
        gone,
        more,
        clear,
        set,
    ] = messages::REFERENCE;
    let (none, measuring, gone) = (words.text(none), words.text(measuring), words.text(gone));
    let settings = page.pickers.settings;
    let path = settings.text(tool, photo);
    // The reference as set, all its values, L first, then h and c where it keeps them.
    let numbers: Vec<f32> = (values.iter())
        .map_while(|id| match settings.get(tool, id) {
            Some(ControlValue::Number(n)) => Some(*n),
            _ => None,
        })
        .collect();
    let reference = (numbers.len() == values.len()).then_some(&numbers[..]);
    let value = reference.map(|numbers| {
        let one = |n: f32| (f64::from(n) * 10.0).round() / 10.0;
        let mut args = Args::new();
        args.set("lightness", one(numbers[0]));
        let id = match numbers {
            [_, hue, chroma] => {
                args.set("hue", one(*hue));
                args.set("chroma", one(*chroma));
                value_lch_id
            }
            _ => value_id,
        };
        words.text_with(id, Some(&args))
    });
    // The photo it was measured on, where one is known: none for one `--conf` gives.
    let named = path.map(|path| {
        let open = page.pickers.photo;
        if open.is_some_and(|open| open == std::path::Path::new(path)) {
            words.text(this_id)
        } else {
            let mut args = Args::new();
            args.set("photo", crate::pickers::photo_name(path));
            words.text_with(photo_id, Some(&args))
        }
    });
    let measuring_now = page.pickers.on == Some(PhotoModeRef::Tool { tool, mode: picker });
    let shown = match reference {
        _ if measuring_now => Reference::Measuring(&measuring),
        Some(numbers) => Reference::Set {
            patch: colour(apertrust_tools::pick::Patch::of_lch(colour_of(numbers)).srgb),
            value: value.as_deref().unwrap_or_default(),
            photo: named.as_deref(),
            gone: path
                .filter(|path| (page.pickers.gone)(path))
                .map(|_| gone.as_str()),
        },
        None => Reference::None(&none),
    };
    let (more, clear, set) = (words.text(more), words.text(clear), words.text(set));
    // A reference `--conf` gives, either half, keeps it for the run: the row disabled,
    // its picker and ⋯ with it, saying why, as the Settings dialog says of such a row
    // (decision 43).
    let given = values
        .iter()
        .chain([&photo])
        .any(|id| (page.pickers.settings).overridden(tool, id));
    let why = given.then(|| {
        let mut args = Args::new();
        args.set("flag", apertrust_base::settings::CONF_FLAG);
        words.text_with("settings-overridden", Some(&args))
    });
    let mut picker_button = button.button();
    if let Some(why) = &why {
        picker_button = picker_button.disabled(why);
    }
    let action = ReferenceRow::new(&label, shown, picker_button, (&more, &clear, &set))
        .promise(why.as_deref().unwrap_or(&promise))
        .enabled(page.pickers.enabled && !given)
        .show(ui);
    match action {
        Some(ReferenceAction::Picker(action)) => changes.push(page.pressed(ui, picker, action)),
        Some(ReferenceAction::Set) => {
            let on = PickerAction::On { area: true };
            changes.push(page.pressed(ui, picker, on));
        }
        Some(ReferenceAction::Clear) => changes.push(Change::ClearReference {
            tool,
            values,
            photo,
        }),
        None => {}
    }
}

/// The L, C and h a reference's patch is painted from: its L alone grey, or its L, h and c.
fn colour_of(numbers: &[f32]) -> [f32; 3] {
    match *numbers {
        [l, h, c] => [l, c, h],
        [l, ..] => [l, 0.0, 0.0],
        [] => [0.0; 3],
    }
}

/// What went wrong with the last pick of `picker` (`Row::PickWarnings`, decision 88): a
/// line each in the warning colour, the clipped one first. Nothing before a pick or after
/// one that went well, nor where the tool's pickers are not drawn.
pub(super) fn pick_warnings_row(ui: &mut egui::Ui, page: &Page, picker: &str) {
    let definition = page.tool.definition();
    let tool = definition.tool.id;
    if !page.pickers.drawn.contains(&tool) {
        return;
    }
    let Some(declared) = definition.picker(picker) else {
        return;
    };
    let Some(warnings) = page.pickers.picked.warnings(tool) else {
        return;
    };
    let lines = crate::pickers::pick_warning_words(page.words, definition, declared, warnings);
    for (text, tip) in &lines {
        WarningRow::new(text).tip(tip).show(ui);
    }
}

/// The reference, its values' settings and its photo's, that has `tool`'s setting `setting`
/// among its values, if a reference row names it (decision 88): where the app keeps the open
/// photo's path as a pick hands the values back.
pub fn reference_of(
    tools: &[&dyn ProcessingTool],
    tool: &str,
    setting: &str,
) -> Option<(&'static [&'static str], &'static str)> {
    let found = tools.iter().find(|t| t.definition().tool.id == tool)?;
    found.definition().rows().find_map(|row| match row {
        Row::Reference { values, photo, .. } if values.contains(&setting) => {
            Some((*values, *photo))
        }
        _ => None,
    })
}

/// A picker's input and target patches (`Row::Patches`), darktable's: the input the area
/// its tool's last pick showed on the photo, with its L readout, or for a target of L, C
/// and h its L, h and c, "N/A" before one; the target the colour of its settings, L then
/// C and h, as the app keeps them or at their defaults. Drawn disabled while the tool's
/// pickers are not drawn.
pub(super) fn patches_row(ui: &mut egui::Ui, page: &Page, picker: &str, target: &[&'static str]) {
    let (words, definition) = (page.words, page.tool.definition());
    let tool = definition.tool.id;
    let enabled = page.pickers.drawn.contains(&tool) && definition.picker(picker).is_some();
    let lch: Vec<f32> = target
        .iter()
        .map(|id| {
            let row = definition.rows().find_map(|row| match row {
                Row::Setting(setting) if setting.id == *id => Some(setting),
                _ => None,
            });
            let value = page.pickers.settings.get(tool, id).cloned();
            match value.or_else(|| row.map(SettingRow::default)) {
                Some(ControlValue::Number(value)) => value,
                _ => 0.0,
            }
        })
        .collect();
    let target_colour = apertrust_tools::pick::Patch::of_lch([
        lch.first().copied().unwrap_or_default(),
        lch.get(1).copied().unwrap_or_default(),
        lch.get(2).copied().unwrap_or_default(),
    ]);
    let input = page.pickers.picked.patch(tool).filter(|_| enabled);
    // darktable's readout: L, then with a target of L, C and h, h and c, a line each
    // (`channelmixerrgb.c:4182-4191`), "N/A" for each before a pick.
    let lines: &[(usize, &str, &str)] = if target.len() == 3 {
        &[
            (0, "picker-patch-lightness", "picker-patch-none"),
            (2, "picker-patch-hue", "picker-patch-hue-none"),
            (1, "picker-patch-chroma", "picker-patch-chroma-none"),
        ]
    } else {
        &[(0, "picker-patch-lightness", "picker-patch-none")]
    };
    let readout: Vec<String> = lines
        .iter()
        .map(|&(at, value, none)| match input {
            Some(patch) => {
                let mut args = Args::new();
                args.set(
                    "value",
                    words.format_number(f64::from(patch.lch[at]), 1, false),
                );
                words.text_with(value, Some(&args))
            }
            None => words.text(none),
        })
        .collect();
    let readout = readout.join("\n");
    let [input_heading, input_tip, target_heading, lch_tip, ..] =
        messages::PATCHES.map(|id| words.text(id));
    let target_tip = target
        .first()
        .map(|id| words.text(&messages::setting(tool, id)[2]))
        .unwrap_or_default();
    parts::Patches::new(
        parts::Patch {
            heading: &input_heading,
            colour: input.map(|patch| colour(patch.srgb)),
            tip: &input_tip,
            readout: Some((&readout, &lch_tip)),
        },
        parts::Patch {
            heading: &target_heading,
            colour: Some(colour(target_colour.srgb)),
            tip: &target_tip,
            readout: None,
        },
    )
    .enabled(enabled)
    .show(ui);
}

/// A picker's button as the panel draws it: its words and its state.
pub(super) struct PickerWords<'a> {
    full: String,
    promise: String,
    on: bool,
    both: bool,
    focus: bool,
    enabled: bool,
    why: Option<&'a str>,
    /// Why it cannot start with the tool's settings (`ProcessingTool::picker_ready`,
    /// decision 88).
    unready: Option<String>,
}

impl PickerWords<'_> {
    pub(super) fn button(&self) -> PickerButton<'_> {
        let mut button = PickerButton::new(&self.full, self.on)
            .tip(&self.promise)
            .point_or_area(self.both)
            .focus(self.focus);
        if !self.enabled {
            button = match self.why {
                Some(why) => button.disabled(why),
                None => button.state(ButtonState::Disabled),
            };
        } else if let Some(why) = &self.unready {
            button = button.disabled(why);
        }
        button
    }
}

impl<'a> Page<'a> {
    /// The button of the tool's picker `id`, if its tool draws its pickers: its
    /// words and whether it is on, enabled, and taking the focus back from the photo.
    pub(super) fn button(
        &self,
        ctx: &egui::Context,
        id: &'static str,
    ) -> Option<(&'static str, PickerWords<'a>)> {
        let definition = self.tool.definition();
        let tool = definition.tool.id;
        if !self.pickers.drawn.contains(&tool) {
            return None;
        }
        let picker = definition.picker(id)?;
        let [_, full, promise, _, _] = messages::picker(tool, id);
        // What a pick will do, where the picker's words follow a setting (decision 88).
        let settings = self.pickers.settings;
        let action = crate::pickers::by_setting(
            self.words,
            definition,
            picker,
            settings,
            self.pickers.photo,
            "promise",
        );
        let this = PhotoModeRef::Tool { tool, mode: id };
        let ready = self.tool.picker_ready(id, &settings.of(tool));
        let unready = (!ready).then(|| self.words.text(&messages::picker_unavailable(tool, id)));
        // The button is named by its action: where its words follow a setting, what a pick
        // will do; one that cannot start, why not.
        let full = match (&unready, &action) {
            (Some(why), _) => why.clone(),
            (None, Some(action)) => action.clone(),
            (None, None) => self.words.text(&full),
        };
        let promise = action.unwrap_or_else(|| self.words.text(&promise));
        Some((
            id,
            PickerWords {
                full,
                promise,
                on: self.pickers.on == Some(this),
                both: picker.kind == PickerKind::PointArea,
                focus: crate::pickers::takes_back(ctx, this),
                enabled: self.pickers.enabled,
                why: self.pickers.why,
                unready,
            },
        ))
    }

    /// What a press on `picker`'s button asks, with the keys held.
    pub(super) fn pressed(
        &self,
        ui: &egui::Ui,
        picker: &'static str,
        action: PickerAction,
    ) -> Change {
        let keys = crate::pickers::pick_keys(ui.input(|i| i.modifiers));
        Change::PhotoMode {
            tool: self.tool.definition().tool.id,
            picker,
            action,
            keys,
        }
    }
}

/// A line of pickers, darktable's toggle buttons packed in a box: its label at the start,
/// where it has one, or its readout's swatch, a square, then its text with its tooltip,
/// filling the row up to the buttons, as the session reports them (`ToolState::readouts`),
/// and the buttons at the row's end, in order, where its tool draws its pickers.
pub(super) fn pickers_row(
    ui: &mut egui::Ui,
    page: &Page,
    label: Option<&str>,
    readout: Option<&ReadoutDef>,
    ids: &[&'static str],
    changes: &mut Vec<Change>,
) {
    let buttons: Vec<(&'static str, PickerWords)> = ids
        .iter()
        .filter_map(|&id| page.button(ui.ctx(), id))
        .collect();
    let tool = page.tool.definition().tool.id;
    let shown = readout.and_then(|def| readout_words(page, tool, def));
    if buttons.is_empty() && shown.is_none() {
        return;
    }
    let label = label.map(|id| page.words.text(&messages::group(tool, id)));
    let t = apertrust_ui::theme(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(t.sizes.panel_line);
        if let Some(label) = &label {
            ui.add(egui::Label::new(label.as_str()).selectable(false));
        }
        // At the row's end, left to right, so readers and Tab meet them in order, each as
        // wide as `PickerButton` draws it, at least a target.
        let count = buttons.len() as f32;
        let gap = ui.spacing().item_spacing.x;
        let side = t.sizes.target_of(t.sizes.field);
        let width = (count * side + (count - 1.0) * gap).max(0.0);
        let after = if count > 0.0 { gap } else { 0.0 };
        if let Some(shown) = &shown {
            // The light's colour a square before the text, as the wireframe draws it.
            if let Some((colour, tip)) = &shown.swatch {
                parts::ColourSwatch::new(*colour, tip).square().show(ui);
            }
            // The text truncates in what the swatch has left of the buttons' room, so a
            // long language's text never pushes the pickers off the panel.
            let room = (ui.available_width() - width - after).max(0.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(
                    egui::Label::new(shown.text.as_str())
                        .selectable(false)
                        .truncate(),
                )
            })
            .inner
            .tip(&shown.promise);
        }
        ui.add_space((ui.available_width() - width).max(0.0));
        for (picker, words) in &buttons {
            let (_, pressed) = words.button().show(ui);
            if let Some(action) = pressed {
                let picker: &'static str = picker;
                changes.push(page.pressed(ui, picker, action));
            }
        }
    });
}

/// What a readout at a line of pickers' start shows, in words.
pub(super) struct ReadoutWords {
    pub(super) text: String,
    pub(super) promise: String,
    /// The swatch's colour, as the screen shows it, and its tooltip.
    pub(super) swatch: Option<(egui::Color32, String)>,
}

/// The readout `def` of `tool` as the session reports it (`ToolState::readouts`): its text,
/// its number in the language's numbers to its decimals, its tooltip, and its swatch,
/// whose colour is handed to the screen as it is, as cairo paints darktable's. None before
/// the session reports one.
pub(super) fn readout_words(page: &Page, tool: &str, def: &ReadoutDef) -> Option<ReadoutWords> {
    let state = page
        .state
        .readouts
        .iter()
        .find(|state| state.id == def.id)?;
    let readout = state.readout?;
    let [text, promise] = messages::readout(tool, def.id, readout.text);
    let mut args = Args::new();
    if let Some(value) = readout.value {
        let decimals = usize::from(def.decimals);
        args.set(
            "value",
            page.words.format_number(f64::from(value), decimals, false),
        );
    }
    let tip = page.words.text(&messages::readout_swatch(tool, def.id));
    Some(ReadoutWords {
        text: page.words.text_with(&text, Some(&args)),
        promise: page.words.text(&promise),
        swatch: readout.swatch.map(|rgb| (colour(rgb), tip)),
    })
}

#[cfg(test)]
mod tests;
