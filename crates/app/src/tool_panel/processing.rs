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

//! A processing tool's section (decision 28): its header with its rocker, its page drawn
//! from its definition and the mirror's values ([`Page`], the one page drawer's processing
//! kind), and its control rows: sliders, choices, toggles, preset rows, computed values and
//! darktable's guides.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_engine::session::{
    ControlValue, LabelValue, Listed, ListedLabel, Mark, PhotoModeRef, PresetState, ToolState,
};
use apertrust_plugin::ImageContext;
use apertrust_tools::{
    ActionEnd, AutoAdjust, ButtonIcon, ChoiceStyle, Computed, ControlKind, End, Face, FieldList,
    LineStart, OpensIn, PresetRow, ProcessingDefinition, ProcessingTool, Row, Slider,
    ToolDefinition, Unit, Widget, check, messages,
};
use apertrust_ui::Tip as _;
use apertrust_ui::components::{
    self as parts, Choice, ChoiceAction, EndAction, PickerAction, ReadoutRow, Scale, SectionAction,
    Segmented, ShownAs, SliderAction, SliderRow, Slot, ToggleRow, Wheel,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, translator};
use eframe::egui;

use crate::actions::Registry;
use crate::mirror::pending::{self, control};
use crate::more::{self, More};
use crate::readouts::Readouts;
use crate::settings::ToolSettings;

use super::colour_wheels;
use super::curves::{
    agx_curve_row, curve_row, equalizer_row, hue_curve_row, sigmoid_curve_row, tonal_ranges_row,
    zones_strip_row,
};
use super::header::{Applied, Head, Pressed, about, header, pressed, rocker};
use super::lens_list_row::lens_list_row;
use super::levels;
use super::line_rows::{
    EndWords, action_row, buttons_row, end_items, line_row, once_row, runs_with_icon,
};
use super::page::{ControlField, Rows, above_tabs, follows_setting, page};
use super::picker_rows::{Pickers, pick_warnings_row, pickers_row, reference_row};
use super::{Change, Panels, curve, mark, shown_as, track, widen};

/// Draws `tool`'s section from its definition, with the values `state` mirrors, its header
/// as `head` has it ([`header`]), each of its collapsible groups open as `groups` says by
/// the group's id, its rocker at its header's start ([`rocker`]), its tabs with two views
/// shown as `shown` says (`docs/gui.md`, Show as). Its rocker takes no click
/// and its reset is drawn disabled unless `editable`, as on a photo open for viewing only,
/// whose controls the session reports unavailable, and its reset unless the tool holds the
/// person's changes (`ToolState::edited`, decision 115). While
/// `opening` holds the tooltip of a photo opening, read-only until it is live (decision
/// 77), hovering its rows says why. Its colour pickers are drawn as `pickers` says, the
/// histograms behind a curve on `scale`, the Scopes' histogram's. Its
/// presets button opens the pull-down of `head.presets`, the folder read as it opens, while
/// `editable`, and is drawn disabled otherwise. Its ⋯'s items are `registry`'s actions.
/// Its code is handed the photo as `image`. Where its workspace shows main controls first,
/// `more` says what it shows (decision 152, [`More`]): the rows and tabs behind More are not
/// drawn while it is closed, and the More line ends the page. Returns what the user did.
#[expect(
    clippy::too_many_arguments,
    reason = "the app's own state for the section, each part apart"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one tool's section: its header's parts, each a few lines, then its page"
)]
pub fn section(
    ui: &mut egui::Ui,
    registry: &Registry,
    tool: &dyn ProcessingTool,
    state: &ToolState,
    head: Head,
    panels: &Panels,
    groups: &dyn Fn(&str) -> bool,
    shown: ShownAs,
    editable: bool,
    opening: Option<&str>,
    pickers: &Pickers,
    readouts: &Readouts,
    scale: Scale,
    image: &ImageContext,
    more: Option<&More>,
) -> Vec<Change> {
    let definition = tool.definition();
    let id = definition.tool.id;
    let words = translator(ui.ctx());
    let title = words.text(&messages::title(id));
    // The tabs the tool shows for the values shown, a change pending included, as Tone
    // mapping shows its chosen method's (decision 142).
    let values = pending::values(state);
    let (shown_tabs, chosen) = panels.shown_tabs(tool, &values);
    let drawn = ToolDefinition {
        tabs: shown_tabs,
        ..definition.tool
    };
    // The tabs drawn, by their place among those the tool shows: with main controls first,
    // those that hold a main control, or all once More is open; the first of them where the
    // tab chosen is hidden, the choice kept for when More opens (decision 152, rule 3).
    let visible: Vec<usize> = (0..drawn.tabs.len())
        .filter(|&tab| more.is_none_or(|more| more.shows_tab(tab)))
        .collect();
    let selected = crate::more::tab_drawn(more, drawn.tabs.len(), chosen);
    let strip = visible.len() > 1;
    let at = visible.iter().position(|&tab| tab == selected).unwrap_or(0);
    let tabs_drawn = || visible.iter().map(|&tab| &drawn.tabs[tab]);
    let tabs: Vec<String> = tabs_drawn()
        .filter_map(|tab| tab.id)
        .map(|tab| words.text(&messages::tab(id, tab)))
        .collect();
    let tabs: Vec<&str> = tabs.iter().map(String::as_str).collect();
    // Each tab's tooltip where the tool gives one, as Dynamic Range's say what each holds.
    let tab_tips: Vec<String> = tabs_drawn()
        .filter_map(|tab| tab.id)
        .map(|tab| messages::tab_promise(id, tab))
        .map(|promise| {
            if words.has(&promise) {
                words.text(&promise)
            } else {
                String::new()
            }
        })
        .collect();
    let tab_tips: Vec<&str> = tab_tips.iter().map(String::as_str).collect();
    let later: Vec<usize> = (0..visible.len())
        .filter(|&i| drawn.tabs[visible[i]].rows.is_empty())
        .collect();
    let later_tip = words.text("section-tab-later");
    // A dot on each tab the tool says holds something set, for the values shown, a change
    // pending included (`ProcessingTool::tab_set`); the tool's code runs on the UI thread,
    // so one that panics draws none.
    let set: Vec<usize> = (tabs_drawn().filter_map(|tab| tab.id))
        .enumerate()
        .filter(|&(_, tab)| {
            catch_unwind(AssertUnwindSafe(|| tool.tab_set(tab, &values))).unwrap_or(false)
        })
        .map(|(i, _)| i)
        .collect();

    // ↺ only while the tool holds the person's changes, on or off (decision 115): never on
    // one at its defaults, which its rocker turns off, on one on by default turned off at
    // its defaults, which its rocker turns on, nor on an untouched always-on tool.
    let resettable = state.edited;
    // What it works on, which its Works on may choose (decision 151); the tool's code runs
    // on the UI thread, so one that panics says its facts'.
    let facts = definition.facts.as_ref();
    let works_on = catch_unwind(AssertUnwindSafe(|| tool.works_on(&values)))
        .unwrap_or_else(|_| facts.and_then(|facts| facts.works_on()));
    let about = about(&words, id, facts, works_on);
    let (photo, layout, unready) = (head.photo, head.layout, head.unready);
    let reset = editable && resettable;
    let presets = head.presets.clone().filter(|_| editable);
    let applied = Applied::of(state);
    let mut args = Args::new();
    args.set("section", title.as_str());
    let rocker_name = words.text_with("section-rocker", Some(&args));
    let rocker = rocker(applied, &rocker_name, head.accent_rocker).enabled(editable);
    // The selected tab's two views, where it has them: the switch is lit for the view shown,
    // and drawn disabled on a tab with one.
    let rows = (drawn.tabs.get(selected)).map_or(&[][..], |tab| tab.rows);
    let two = (drawn.tabs.get(selected)).is_some_and(|tab| definition.shows_as(tab.show_as_name()));
    colour_wheels::settle_resets(ui, definition);
    let graph = rows.iter().find_map(|row| match row {
        Row::Custom {
            widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
            controls,
        } if two => Some(*controls),
        _ => None,
    });
    // Beside the colour wheels, the selected wheel's rows (decision 138).
    let wheels = rows.iter().any(|row| {
        matches!(
            row,
            Row::Custom {
                widget: Widget::ColourWheels,
                ..
            }
        )
    });
    let beside = match graph {
        Some(controls) if wheels => colour_wheels::selected(controls, panels.wheel(id)),
        _ => &[],
    };
    let (mut changes, mut above) = (Vec::new(), Vec::new());
    let page = Page {
        words: &words,
        tool,
        state,
        editable,
        groups,
        pickers,
        panels,
        readouts,
        scale,
        view: two.then_some(shown),
        tab: drawn.tabs.get(selected).and_then(|tab| tab.id),
        more,
        temperature_scale: head.temperature_scale,
        drawn,
        graph: graph.unwrap_or(&[]),
        beside,
        controls: Default::default(),
        curve_at: Default::default(),
        image,
        zone_at: Default::default(),
    };
    // The rocker says whether the tool is applied; the header says it only where the
    // rocker is no button, an always-on tool the photo does not run.
    let mut section = header(&definition.tool, &title, "", "", reset, Some(about), head)
        .slot(Slot::Rocker(rocker))
        .not_applied(applied == Applied::Unapplied);
    if let Some(menu) = presets {
        let words = std::sync::Arc::clone(&words);
        section = section.presets(true).presets_menu(move || {
            let builtins = crate::presets::tool_builtins(tool);
            let listed = crate::presets::read(&menu.folder, tool);
            crate::presets::entries(tool, state, (&builtins, &listed), &menu, &words)
        });
    }
    if strip {
        section = section
            .tabs(&tabs, at)
            .disabled_tabs(&later, &later_tip)
            .marked_tabs(&set)
            .tab_tips(&tab_tips);
    }
    // The switch has the strip's row to itself on a tool with one untitled tab.
    if !definition.show_as.is_empty() {
        section = section
            .show_as(shown, two)
            .second_view(colour_wheels::second_view(definition));
    }
    // The rows before its tabs, above them (decision 142).
    if strip && !drawn.before.is_empty() {
        section = section.above_tabs(|ui| above_tabs(ui, &page, &mut above));
    }
    if let Some(auto_adjust) = definition.auto_adjust {
        let (tip, enabled) = wand(&page, auto_adjust, unready);
        section = section.auto_adjust(tip, enabled);
    }
    let out = section.show(ui, |ui| {
        // While the photo opens, the tip over each row of controls on the edit, where they
        // were drawn last frame, asked before theirs: egui shows one tooltip a layer, the
        // first asked, so hovering a disabled control says why rather than what it does,
        // and the rows that stay usable keep their own. Screen readers hear it as each
        // row's description.
        let rows_id = ui.scope_id().with("opening rows");
        let drawn = ui
            .ctx()
            .data(|data| data.get_temp::<Vec<egui::Rect>>(rows_id));
        if let (Some(tip), Some(drawn)) = (opening, drawn) {
            for (i, rect) in drawn.into_iter().enumerate() {
                let id = rows_id.with(i);
                let row = ui.interact(rect, id, egui::Sense::hover());
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_role(egui::accesskit::Role::Group);
                    node.set_description(tip.to_owned());
                });
                row.tip_at_pointer(tip);
            }
        }
        self::page(ui, &page, selected, &mut changes);
        let rows = page.controls.take();
        ui.ctx().data_mut(|data| data.insert_temp(rows_id, rows));
        // The More line ends the page, after its last row, the options groups too.
        if let Some(more) = more {
            changes.extend(more_line(ui, &words, id, more));
        }
    });
    changes.splice(0..0, above);
    applied.say(ui.ctx(), &out, &words);
    if let Some(shown) = out.show_as {
        changes.push(Change::ShowAs { tool: id, shown });
    }
    if out.actions.contains(&SectionAction::Rocker) {
        changes.push(Change::Enable {
            tool: id,
            on: !state.enabled,
        });
    }
    for pressed in pressed(ui, Some(registry), &definition.tool, &out, photo, layout) {
        changes.push(match pressed {
            Pressed::Toggle => Change::Toggle {
                tool: id,
                shift: crate::history::shift_clicked(ui),
            },
            Pressed::Tab(tab) => match visible.get(tab) {
                Some(&tab) => Change::Tab { tool: id, tab },
                None => continue,
            },
            Pressed::Reset => Change::ResetTool { tool: id },
            Pressed::AutoAdjust => Change::AutoAdjust { tool: id },
            Pressed::Run(action) => Change::Run(action),
            Pressed::Preset(chosen) => match crate::presets::Item::of(&chosen) {
                Some(item) => Change::Preset { tool: id, item },
                None => continue,
            },
            // Show All Controls, the one item of a processing tool's ⋯ that is no action: the
            // same state as the More line (decision 152).
            Pressed::Own(item) if item == more::MENU_ID => match more {
                Some(more) => Change::More {
                    tool: id,
                    open: !more.open(),
                },
                None => continue,
            },
            // A processing tool's ⋯ holds its declared items and Show All Controls alone.
            Pressed::Own(_) => continue,
        });
    }
    changes
}

/// The More line at the foot of tool `tool`'s page, in `words`' language: More (n) with
/// "· N changed" while closed, Less once open (decision 152). A press comes back as
/// [`Change::More`].
fn more_line(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &'static str,
    more: &More,
) -> Option<Change> {
    let said = more.words(words);
    let line = parts::MoreLine::new(&said.line, more.open())
        .changed(said.changed.as_deref())
        .name(&said.name);
    line.show(ui).then_some(Change::More {
        tool,
        open: !more.open(),
    })
}

/// The tool's wand, for its auto adjust `auto_adjust` (decision 143): its tooltip, and
/// whether it can run. What stops it is what [`Page::picker_blocked`] says of a picker:
/// the pickers off, with why; else the tool's own reason, `unready`
/// ([`crate::auto_adjust::unready`]), in its words; else, for one that picks, what stops
/// its picker, but for the reason it hands back ([`crate::auto_adjust::hands_back`]), as
/// White Balance's in the handed-over state. Where nothing stops it, or nothing words why, its tooltip says what it
/// sets (`tool-<tool>-auto_adjust`).
fn wand(
    page: &Page,
    auto_adjust: AutoAdjust,
    unready: Option<Option<&'static str>>,
) -> (String, bool) {
    let blocked = if !page.editable || !page.pickers.enabled {
        Some(page.pickers.why.map(str::to_owned))
    } else if let Some(why) = unready {
        Some(why.map(|id| page.words.text(id)))
    } else {
        match auto_adjust {
            AutoAdjust::Pick(picker) => {
                let handing_back = crate::auto_adjust::hands_back(page.tool, page.state, picker.id);
                page.picker_stopped(picker.id, handing_back)
            }
            // Nothing of a picker to wait for: it reads the tool's readouts.
            AutoAdjust::Compute(_) => None,
        }
    };
    let enabled = blocked.is_none();
    let id = page.tool.definition().tool.id;
    let tip = blocked.flatten();
    (
        tip.unwrap_or_else(|| page.words.text(&messages::auto_adjust(id))),
        enabled,
    )
}

/// What a processing tool's rows are drawn from: the words, the tool, the values the
/// mirror shows, and whether each collapsible group is open, by its id.
pub(super) struct Page<'a> {
    pub(super) words: &'a Translator,
    pub(super) tool: &'a dyn ProcessingTool,
    pub(super) state: &'a ToolState,
    /// Whether the photo takes edits, which its actions need.
    pub(super) editable: bool,
    pub(super) groups: &'a dyn Fn(&str) -> bool,
    pub(super) pickers: &'a Pickers<'a>,
    /// The app's state of the sections, which holds a typed row's refusal.
    pub(super) panels: &'a Panels,
    /// What the engine measured of the photo for the tools' pages (decision 19).
    pub(super) readouts: &'a Readouts,
    /// The Scopes' histogram's scale, linear or logarithmic, which the histograms behind a
    /// curve follow, as darktable's module graphs follow its histogram's.
    pub(super) scale: Scale,
    /// How the selected tab shows, where it has two views (`ProcessingDefinition::show_as`):
    /// its sliders or its second view, the rows of the other left out ([`Rows::hidden`]).
    pub(super) view: Option<ShownAs>,
    /// The id of the selected tab, `None` for an untitled one (`Row::WhenTab`).
    pub(super) tab: Option<&'static str>,
    /// What the tool shows with main controls first (decision 152), none where it shows
    /// whole: the rows and tabs behind More are not drawn while it is closed.
    pub(super) more: Option<&'a More>,
    /// Where a temperature sits along its slider's track (`edit.temperature_scale`): the
    /// place of a value only, never the edit.
    pub(super) temperature_scale: apertrust_tools::TemperatureScale,
    /// The tool's declaration as its page draws it: its tabs those it shows for the values
    /// shown (`ProcessingTool::tabs`).
    pub(super) drawn: ToolDefinition,
    /// The controls the selected tab's band graph or colour wheels name, which its sliders
    /// show too.
    pub(super) graph: &'a [&'static str],
    /// Those of them whose rows the second view shows beside it: the selected colour
    /// wheel's, none beside a band graph.
    pub(super) beside: &'a [&'static str],
    /// Where each row of controls on the edit was drawn, which a photo opening says over
    /// (decision 77): not a group's header, a tool's setting nor the guides, which stay
    /// usable and keep their own tips.
    pub(super) controls: std::cell::RefCell<Vec<egui::Rect>>,
    /// The point at hand on the curve drawn last on the page, its input and output, which a
    /// curve readout under it shows (`LineStart::CurveReadout`): none with no point at hand.
    pub(super) curve_at: std::cell::Cell<Option<(f32, f32)>>,
    /// The photo as the tool's code is handed it ([`crate::mirror::Mirror::tool_image`]).
    pub(super) image: &'a ImageContext,
    /// The exposure under the pointer on the band graph drawn last on the page, EV, which
    /// the line's readouts of a photo mode's reading under it read in place of the photo
    /// (decision 139): none with the pointer off the graph.
    pub(super) zone_at: std::cell::Cell<Option<f32>>,
}

impl Page<'_> {
    /// The face of the tool's picker `id` where it is declared one-shot (`Picker::once`).
    pub(super) fn once(&self, id: &str) -> Option<Face> {
        self.tool
            .definition()
            .picker(id)
            .and_then(|picker| picker.once)
    }

    /// Why the control, coordinate or picker `id` can change nothing, in the tool's words,
    /// where it is not `available` on a photo that takes edits and the session reports the
    /// tool's reason (`ToolState::unavailable`): White Balance's Temperature while Colour
    /// calibration sets the light (decision 27). A photo open for viewing only refuses
    /// every control for its own reason.
    pub(super) fn why_unavailable(&self, id: &str, available: bool) -> Option<String> {
        if !self.editable || available {
            return None;
        }
        let tool = self.tool.definition().tool.id;
        let reported = (self.state.unavailable.iter()).find(|reported| reported.id == id)?;
        Some(self.words.text(&messages::unavailable(tool, reported.why)))
    }

    /// Why a preset row writing `controls` can change nothing, where it is not `enabled`:
    /// the tool's reason for the first of them it gives one for, as White Balance's Light
    /// says on a monochrome raw.
    fn why_row_unavailable(&self, controls: &[&str], enabled: bool) -> Option<String> {
        (controls.iter()).find_map(|control| self.why_unavailable(control, enabled))
    }

    /// The controls `rows` show now, each once, into `into`.
    fn shown(&self, rows: &[Row], into: &mut Vec<&'static str>) {
        for row in rows {
            if let Row::When { control, is, .. } = row
                && !self.follows(control, is)
            {
                continue;
            }
            if let Row::WhenSetting { setting, is, .. } = row
                && !follows_setting(self, setting, is)
            {
                continue;
            }
            if let Row::WhenTab { tab, .. } = row
                && !self.on_tab(tab)
            {
                continue;
            }
            if let Row::WhenView { view, .. } = row
                && !self.in_view(*view)
            {
                continue;
            }
            if self.hidden(row) {
                continue;
            }
            for &id in row.controls() {
                if !into.contains(&id) {
                    into.push(id);
                }
            }
            self.shown(row.rows(), into);
        }
    }
}

impl Rows for Page<'_> {
    fn words(&self) -> &Translator {
        self.words
    }

    fn definition(&self) -> &ToolDefinition {
        &self.drawn
    }

    /// More than one tab to draw: with main controls first, those that show.
    fn strip(&self) -> bool {
        let shown = |&tab: &usize| self.more.is_none_or(|more| more.shows_tab(tab));
        (0..self.drawn.tabs.len()).filter(shown).count() > 1
    }

    fn group_open(&self, group: &str) -> bool {
        (self.groups)(group)
    }

    fn settings(&self) -> &ToolSettings {
        self.pickers.settings
    }

    /// Whether the tool says its settings, as the app keeps them, make what the group holds
    /// act (`ProcessingTool::group_active`), as darktable's "area colour mapping (active)".
    fn group_active(&self, id: &str) -> bool {
        let settings = self.pickers.settings.of(self.tool.definition().tool.id);
        catch_unwind(AssertUnwindSafe(|| self.tool.group_active(id, &settings))).unwrap_or(false)
    }

    /// What the group's settings make a pick do, in the words of the picker that follows
    /// the group's choice setting (`Picker::words_by`), as "Make an area neutral".
    fn group_active_note(&self, id: &str) -> Option<String> {
        let definition = self.tool.definition();
        let group = definition.rows().find_map(|row| match row {
            Row::Group(group) if group.id == id => Some(group),
            _ => None,
        })?;
        let holds = |setting: &str| {
            let mut rows = vec![group.rows];
            while let Some(here) = rows.pop() {
                for row in here {
                    if matches!(row, Row::Setting(found) if found.id == setting) {
                        return true;
                    }
                    rows.push(row.rows());
                }
            }
            false
        };
        let picker =
            (definition.pickers.iter()).find(|picker| picker.words_by.is_some_and(holds))?;
        let (settings, open) = (self.pickers.settings, self.pickers.photo);
        crate::pickers::by_setting(self.words, definition, picker, settings, open, "promise")
    }

    fn words_by(&self, setting: &str) -> bool {
        (self.tool.definition().pickers.iter()).any(|picker| picker.words_by == Some(setting))
    }

    /// A group header's end items are drawn and enabled as a line's are, a wand while the
    /// tool can read the photo ([`Page::computes`]).
    fn group_end_words(&self, ctx: &egui::Context, ends: &[End]) -> Vec<EndWords> {
        self.end_words(ctx, ends)
    }

    fn group_end_change(
        &self,
        ui: &egui::Ui,
        words: &[EndWords],
        pressed: (usize, EndAction),
    ) -> Option<Change> {
        self.end_change(ui, words, pressed)
    }

    /// Whether the photo hides `row` (decision 88): it names controls, and the mirror
    /// reports every one of them hidden on this photo (`ControlState::visible`); or it is a
    /// warning line none of whose warnings is on (decision 27); or it is of the view its tab
    /// does not show (Show as).
    fn hidden(&self, row: &Row) -> bool {
        // A row behind More while it is closed, or one More never shows (decision 152).
        if self.more.is_some_and(|more| !more.shows(row)) {
            return true;
        }
        if let Row::Line {
            start: LineStart::Warning(ids),
            ..
        } = row
        {
            return super::line_rows::shown_warning(self.state, ids).is_none();
        }
        // A tab with two views draws one: the band graph or the colour wheels, or the
        // sliders they name; beside the wheels, the selected wheel's plain group alone.
        let viewed = |rows: &[Row], controls: &[&str]| {
            (rows.iter()).any(|row| matches!(row, Row::Slider(s) if controls.contains(&s.control)))
        };
        let other = match (self.view, row) {
            (
                Some(ShownAs::Sliders),
                Row::Custom {
                    widget: Widget::Equalizer | Widget::HueCurve | Widget::ColourWheels,
                    ..
                },
            ) => true,
            (Some(ShownAs::Graph), Row::Slider(slider)) => {
                self.graph.contains(&slider.control) && !self.beside.contains(&slider.control)
            }
            (Some(ShownAs::Graph), Row::Group(group)) => {
                viewed(group.rows, self.graph) && !viewed(group.rows, self.beside)
            }
            _ => false,
        };
        let controls = row.controls();
        other
            || !controls.is_empty()
                && controls
                    .iter()
                    .all(|id| control(self.state, id).is_some_and(|shown| !shown.visible))
    }

    fn set_in(&self, rows: &[Row]) -> usize {
        let mut shown = Vec::new();
        self.shown(rows, &mut shown);
        shown
            .into_iter()
            .filter(|id| control(self.state, id).is_some_and(|c| c.value != c.default))
            .count()
    }

    /// Whether its value in the mirror is one of `is`.
    fn follows(&self, control: &str, is: &[&str]) -> bool {
        let found = self.tool.definition().control(control);
        match (found, self::control(self.state, control)) {
            (Some(found), Some(shown)) => found.is_one_of(&shown.value, is),
            _ => false,
        }
    }

    fn on_tab(&self, tab: &str) -> bool {
        self.tab == Some(tab)
    }

    fn in_view(&self, view: OpensIn) -> bool {
        let shown = match view {
            OpensIn::Sliders => ShownAs::Sliders,
            OpensIn::Second => ShownAs::Graph,
        };
        self.view == Some(shown)
    }

    fn on_edit(&self, rect: egui::Rect) {
        self.controls.borrow_mut().push(rect);
    }

    /// The value the mirror reports for its worked field `field` (`ToolState::worked`),
    /// which takes typing while the photo takes edits.
    fn worked(&self, field: &str) -> Option<(f32, bool)> {
        let found = self.state.worked.iter().find(|worked| worked.id == field);
        found
            .and_then(|worked| worked.value)
            .map(|value| (value, self.editable))
    }

    /// The words of the tool's refusal the app keeps for its worked field `field`; none
    /// for a refusal with no words.
    fn worked_refused(&self, field: &str) -> Option<String> {
        let tool = self.tool.definition().tool.id;
        (self.panels.refused_worked(tool, field))
            .filter(|why| !why.0.is_empty())
            .map(|why| (self.words).text(&messages::worked_refusal(tool, field, why.0)))
    }

    /// The number control `control` as the mirror reports it, which takes typing while it
    /// can change the photo, and why the tool says it cannot where it does.
    fn control_field(&self, control: &str) -> Option<ControlField> {
        let shown = Shown::of(self.tool.definition(), self.state, control)?;
        Some(ControlField {
            value: shown.value,
            range: (shown.min, shown.max),
            live: shown.available && self.editable,
            why: self.why_unavailable(control, shown.available),
        })
    }

    /// What the tool lists for the control `control` from the values the mirror reports for
    /// the photo: those its list is cut to, `None` while the session has not computed one.
    fn field_list(&self, control: &str, list: &FieldList) -> Vec<f32> {
        let read = list.reads.iter().map(|read| {
            let value = (self.state.computed.iter())
                .find(|computed| computed.id == read.id)
                .and_then(|computed| computed.value);
            (read.id, value)
        });
        let read: Vec<_> = read.collect();
        self.tool.field_list(control, &read)
    }

    fn own(&self, ui: &mut egui::Ui, row: &Row, changes: &mut Vec<Change>) {
        let (words, tool, state) = (self.words, self.tool, self.state);
        let definition = tool.definition();
        match row {
            Row::Slider(slider) => slider_row(ui, self, slider, changes),
            Row::Choice { control, style, .. } => {
                choice_row(ui, words, definition, control, *style, state, changes);
            }
            Row::LensList {
                control,
                not_found,
                not_detected,
            } => lens_list_row(
                ui,
                words,
                definition,
                control,
                [not_found, not_detected],
                state,
                self.panels,
                changes,
            ),
            Row::Toggle { control, end } => toggle_row(ui, self, control, end, false, changes),
            Row::InvertedToggle { control, end } => {
                toggle_row(ui, self, control, end, true, changes)
            }
            Row::Custom {
                widget: Widget::Curve,
                controls: [points, ..],
            } => curve_row(ui, self, points, changes),
            Row::Custom {
                widget: Widget::Equalizer,
                controls,
            } => equalizer_row(ui, self, controls, changes),
            Row::Custom {
                widget: Widget::ZonesHistogram,
                ..
            } => zones_strip_row(ui, words, tool, self.readouts),
            Row::Custom {
                widget: Widget::TonalRanges,
                controls,
            } => tonal_ranges_row(ui, words, tool, controls, state),
            Row::Custom {
                widget: Widget::AgxCurve,
                ..
            } => agx_curve_row(ui, words, tool, state, self.readouts),
            Row::Custom {
                widget: Widget::SigmoidCurve,
                ..
            } => sigmoid_curve_row(ui, words, tool, state, self.readouts),
            Row::Custom {
                widget: Widget::HueCurve,
                controls,
            } => hue_curve_row(ui, self, controls, changes),
            Row::Custom {
                widget: Widget::ColourWheels,
                controls,
            } => colour_wheels::row(ui, self, controls, changes),
            Row::Custom {
                widget: Widget::Levels,
                controls,
            } => levels::row(ui, self, controls, changes),
            // The closed registry's other painted widgets (the swatches) join the renderer
            // with the first tool that uses each.
            Row::Custom { .. } => {}
            // A list whatever its style: `ProcessingDefinition::check` refuses segments,
            // which cannot draw Custom or an option disabled yet.
            Row::Preset { preset, end, .. } => preset_row(ui, self, preset, end, changes),
            Row::Computed(computed) => {
                computed_row(ui, words, definition.tool.id, computed, state);
            }
            Row::Reference {
                picker,
                values,
                photo,
            } => reference_row(ui, self, picker, values, photo, changes),
            Row::PickWarnings { picker } => pick_warnings_row(ui, self, picker),
            // The three shapes the rows before decision 107 drew keep their own drawing,
            // and so their pixels: icon actions that run after a control, each allowed by
            // the tool's rule, as the button row draws them with the control's
            // availability; one text action alone, drawn at the line's start, and so a
            // one-shot picker's text button alone; or pickers turned on and off after no
            // start, a label or a readout. Every other line is a line row.
            Row::Line {
                start: LineStart::Control(control),
                readouts: [],
                end,
            } if end.iter().all(runs_with_icon)
                && end
                    .iter()
                    .filter_map(End::action)
                    .all(|a| self.allowed(a.id)) =>
            {
                let buttons: Vec<(&'static str, ButtonIcon)> = (end.iter())
                    .filter_map(|item| match item {
                        End::Action(ActionEnd {
                            id,
                            face: Face::Icon(icon),
                            ..
                        }) => Some((*id, *icon)),
                        _ => None,
                    })
                    .collect();
                buttons_row(ui, words, definition, control, &buttons, state, changes);
            }
            Row::Line {
                start: LineStart::None,
                readouts: [],
                end:
                    [
                        End::Action(
                            action @ ActionEnd {
                                face: Face::Text, ..
                            },
                        ),
                    ],
            } => action_row(ui, self, action, changes),
            // A one-shot picker's text button alone, drawn as a text action alone is.
            Row::Line {
                start: LineStart::None,
                readouts: [],
                end: [End::Picker(picker)],
            } if self.once(picker) == Some(Face::Text) => once_row(ui, self, picker, changes),
            Row::Line {
                start: start @ (LineStart::None | LineStart::Label(_)),
                readouts,
                end,
            } if end
                .iter()
                .all(|item| item.picker().is_some_and(|id| self.once(id).is_none())) =>
            {
                let label = match start {
                    LineStart::Label(id) => Some(*id),
                    _ => None,
                };
                let pickers: Vec<&'static str> = end.iter().filter_map(End::picker).collect();
                pickers_row(ui, self, label, readouts, &pickers, changes);
            }
            Row::Line {
                start,
                readouts,
                end,
            } => line_row(ui, self, start, readouts, end, changes),
            // The page drawer's own.
            Row::Group(_)
            | Row::When { .. }
            | Row::WhenTab { .. }
            | Row::WhenView { .. }
            | Row::WhenSetting { .. }
            | Row::Setting(_)
            | Row::Fields(_)
            | Row::Fact(_)
            | Row::Field(_) => {}
        }
    }
}

/// A computed value's row (`Row::Computed`, decision 87), the design system's readout
/// row: its label, and the value the session reports with the tool's state, signed as a
/// slider's over zero, with its unit; nothing at the end while its operation computes
/// none.
fn computed_row(
    ui: &mut egui::Ui,
    words: &Translator,
    tool: &str,
    computed: &Computed,
    state: &ToolState,
) {
    let [label, promise] = messages::computed(tool, computed.id).map(|id| words.text(&id));
    let value = state
        .computed
        .iter()
        .find(|shown| shown.id == computed.id)
        .and_then(|shown| shown.value);
    let unit = computed.unit.map(messages::unit_value);
    let mut row = ReadoutRow::new(&label, value.map(f64::from))
        .promise(&promise)
        .decimals(usize::from(computed.decimals))
        .signed(true);
    if let Some(unit) = &unit {
        row = row.unit(unit);
    }
    row.show(ui);
}

/// The picker an option of `row` turns on (`PresetRow::pickers`), if it is one that does.
fn picker_of(row: &PresetRow, option: &str) -> Option<&'static str> {
    (row.pickers.iter())
        .find(|(turning, _)| *turning == option)
        .map(|&(_, picker)| picker)
}

/// The list positions of a preset row that cannot be chosen now, and the reason of each
/// that gives one of its own. `order[i]` is what the list's option `i` is among `options`, the
/// row's own, and the photo's listed ones after them. An option that turns a picker on is
/// disabled as its button is, with the reason the button gives ([`Page::picker_blocked`]):
/// the pickers off, or the tool refusing the picker, as White Balance's while Colour
/// calibration sets the light. The positions are the first list, the reasons the second;
/// the others disabled say "Not available for this photo".
fn disabled_options(
    page: &Page,
    row: &PresetRow,
    shown: &PresetState,
    options: &[&'static str],
    order: &[usize],
) -> (Vec<usize>, Vec<(usize, String)>) {
    let own = options.len();
    let tool = page.tool.definition().tool.id;
    // `Some(None)`: the picker is disabled with no reason of its own.
    let picker_stopped = |option: &str| {
        let picker = picker_of(row, option)?;
        match page.pickers.drawn.contains(&tool) {
            true => page.picker_blocked(picker),
            false => Some(None),
        }
    };
    let mut unavailable = Vec::new();
    let mut reasons = Vec::new();
    for (i, &at) in order.iter().enumerate() {
        match options.get(at) {
            Some(option) => match picker_stopped(option) {
                Some(Some(why)) => reasons.push((i, why)),
                Some(None) => unavailable.push(i),
                None if !shown.available.contains(option) => unavailable.push(i),
                None => {}
            },
            // A listed one the photo cannot have now, as White Balance's camera presets
            // while Colour Calibration sets the light.
            None => {
                let listed = &shown.listed[at - own];
                if !page.editable || shown.listed_unavailable.contains(&listed.id) {
                    unavailable.push(i);
                }
            }
        }
    }
    (unavailable, reasons)
}

/// A preset row (decision 2), Blended as a tool's choice: it shows the option the
/// session reports the controls hold, or Custom, which the list never offers; the options
/// this photo cannot have are listed disabled. After its own options, or before the one
/// `PresetLayout::listed_before` names, come those the session reports the photo lists
/// (decision 27), each by its label ([`listed_words`]),
/// drawn disabled while the photo takes no edits, under the heading the session reports
/// for them. Choosing one applies it. It stores nothing, so it has no marker and no reset
/// of its own.
///
/// An option that turns a picker on (`PresetRow::pickers`), White Balance's From image
/// area, asks for its picker as an area, as a press on its button would, and nothing while
/// that picker is on, as darktable presses the button only when it is not active
/// (`temperature.c:1921-1924` at the commit decision 27 names); it is disabled where its
/// picker cannot be pressed, saying why as its button does.
fn preset_row(
    ui: &mut egui::Ui,
    page: &Page,
    id: &'static str,
    end: &[End],
    changes: &mut Vec<Change>,
) {
    let (words, definition, state) = (page.words, page.tool.definition(), page.state);
    let tool = definition.tool.id;
    let shown = state.presets.iter().find(|shown| shown.preset == id);
    let (Some(row), Some(shown)) = (definition.preset(id), shown) else {
        return;
    };
    let [label, full, promise] = messages::preset(tool, id).map(|message| words.text(&message));
    // The row's own options, one listed only while the values match it among them only
    // then: White Balance's From Colour Calibration (decision 27).
    let layout = row.layout;
    let options: Vec<&'static str> = (row.options.iter().copied())
        .filter(|&option| {
            layout.only_matching != Some(option) || shown.matching.as_deref() == Some(option)
        })
        .collect();
    let own = options.len();
    let names: Vec<String> = (options.iter())
        .map(|option| words.text(&messages::preset_option(tool, id, option)))
        .chain((shown.listed.iter()).map(|listed| listed_words(words, tool, id, listed)))
        .collect();
    // The list's order: the row's own options and the photo's listed ones, which come after
    // them unless the row's layout puts them before one of its own. `order[i]` is what the
    // list's option `i` is among them, an own option by its place, a listed one after
    // those.
    let position =
        |option: Option<&str>| option.and_then(|option| options.iter().position(|o| *o == option));
    let first_listed = position(layout.listed_before).unwrap_or(own);
    let order: Vec<usize> = (0..first_listed)
        .chain(own..names.len())
        .chain(first_listed..own)
        .collect();
    let listed_at = |chosen: usize| order.get(chosen).copied();
    let shown_at = |at: usize| order.iter().position(|&listed| listed == at);
    // Each option's tooltip, for a row whose options have them.
    let tips: Vec<String> = match layout.tips {
        true => order
            .iter()
            .map(|&at| match options.get(at) {
                Some(option) => words.text(&messages::preset_option_promise(tool, id, option)),
                None => {
                    let mut args = Args::new();
                    args.set("name", names[at].as_str());
                    let promise = messages::preset_listed_promise(tool, id);
                    words.text_with(&promise, Some(&args))
                }
            })
            .collect(),
        false => Vec::new(),
    };
    let tips: Vec<&str> = tips.iter().map(String::as_str).collect();
    let names: Vec<&str> = order.iter().map(|&at| names[at].as_str()).collect();
    // Custom, in the tool's words for the values where the row says its own, each number
    // the decimal the tool gave, Crop's 17.3, not the f32's 17.299999 its bits make.
    let custom = match shown.custom.as_ref().filter(|_| row.custom) {
        Some(said) => {
            let mut args = Args::new();
            for (name, value) in said {
                args.set(name.as_str(), apertrust_base::settings::written(*value));
            }
            words.text_with(&messages::preset_custom(tool, id), Some(&args))
        }
        None => words.text(messages::PRESET_CUSTOM),
    };
    let (unavailable, picker_reasons) = disabled_options(page, row, shown, &options, &order);
    let picker_reasons: Vec<(usize, &str)> = (picker_reasons.iter())
        .map(|(i, why)| (*i, why.as_str()))
        .collect();
    let unavailable_tip = words.text("preset-option-unavailable");
    let matching = shown.matching.as_deref().and_then(|matching| {
        let listed = || (shown.listed.iter()).position(|listed| listed.id == matching);
        (options.iter().position(|&option| option == matching))
            .or_else(|| listed().map(|at| own + at))
            .and_then(shown_at)
    });
    // Why the tool refused the text last typed, for a row that takes typed text.
    let refused = (page.panels.refused(tool, id))
        .filter(|why| !why.0.is_empty())
        .map(|why| words.text(&messages::preset_refusal(tool, id, why.0)));
    // A row with no option the photo can have can't run, so it is drawn disabled, saying
    // why where the tool gives a reason.
    let enabled = !shown.available.is_empty() || (page.editable && !shown.listed.is_empty());
    let promise = page
        .why_row_unavailable(row.controls, enabled)
        .unwrap_or(promise);
    let mut chosen = Choice::new(&label, &names, matching)
        .name(&full)
        .promise(&promise)
        .style(parts::ChoiceStyle::Blended)
        .wheel(page.wheel())
        .none_chosen(&custom)
        .option_tips(&tips)
        .disabled_options(&unavailable, &unavailable_tip)
        .disabled_reasons(&picker_reasons)
        .enabled(enabled);
    if !row.typed.is_empty() {
        chosen = chosen.typed(refused.as_deref());
    }
    // The words over the photo's listed options, as darktable's combobox section: the
    // camera's maker and model over its presets; with none listed, nothing follows it, so
    // it is left out.
    if let Some(heading) = shown.heading.as_deref() {
        chosen = chosen.heading_before(first_listed, heading);
    }
    if let Some(at) = position(layout.separator_before).and_then(shown_at) {
        chosen = chosen.separator_before(at);
    }
    // Its end items, as a toggle row's (decision 107): Crop's frame's way up.
    let ends = page.end_words(ui.ctx(), end);
    let chosen = chosen.end(end_items(&ends)).show(ui);
    if let Some(ChoiceAction::End(index, pressed)) = &chosen {
        changes.extend(page.end_change(ui, &ends, (*index, pressed.clone())));
    }
    if let Some(ChoiceAction::Typed(text)) = &chosen {
        changes.push(Change::Typed {
            tool,
            preset: id,
            text: text.clone(),
        });
    }
    if let Some(ChoiceAction::Set(chosen)) = chosen {
        let Some(chosen) = listed_at(chosen) else {
            return;
        };
        let Some(&option) = options.get(chosen) else {
            if let Some(listed) = shown.listed.get(chosen - own) {
                changes.push(Change::ApplyPreset {
                    tool,
                    preset: id,
                    option: listed.id.clone(),
                });
            }
            return;
        };
        match picker_of(row, option) {
            Some(picker) => {
                let this = PhotoModeRef::Tool { tool, mode: picker };
                if page.pickers.on != Some(this) {
                    let on = PickerAction::On { area: true };
                    changes.push(page.pressed(ui, picker, on));
                }
            }
            // The box shows it once the session reports it: its values are the photo's,
            // which only the session knows.
            None => changes.push(Change::ApplyPreset {
                tool,
                preset: id,
                option: option.to_owned(),
            }),
        }
    }
}

/// The words of an option the photo lists in the preset row `preset` of `tool` (decision
/// 27): a text as the tool gives it, never translated, or the tool's message with its
/// whole numbers in the language's.
fn listed_words(words: &Translator, tool: &str, preset: &str, listed: &Listed) -> String {
    match &listed.label {
        ListedLabel::Text(text) => text.clone(),
        ListedLabel::Message { id, args } => {
            let mut numbers = Args::new();
            for &(name, value) in args {
                numbers.set(name, value);
            }
            words.text_with(&messages::preset_listed(tool, preset, id), Some(&numbers))
        }
    }
}

/// A control's words: its short label, its full name and its promise, or the row's own
/// where darktable labels the control otherwise in the row's mode ([`Slider::label`]).
pub(super) fn words_of(
    words: &Translator,
    tool: &str,
    control: &str,
    own: Option<&str>,
) -> [String; 3] {
    match own {
        Some(own) => messages::row_words(tool, control, own),
        None => [
            messages::label(tool, control),
            messages::full(tool, control),
            messages::promise(tool, control),
        ],
    }
    .map(|id| words.text(&id))
}

/// What a tooltip ends with of the photo's value (`Slider::default_noted`):
/// `tool-<tool>-control-<control>-default-note`, its `$value` the row's default as the row
/// writes its value, in the language's numbers, with its unit.
fn default_note(
    words: &Translator,
    tool: &str,
    control: &str,
    shown: &Shown,
    decimals: u8,
) -> String {
    let signed = shown.min < 0.0 && shown.max > 0.0;
    let number = words.format_number(f64::from(shown.default), usize::from(decimals), signed);
    let value = match shown.unit {
        Some(unit) => {
            let mut args = Args::new();
            args.set("value", number);
            words.text_with(&messages::unit_value(unit), Some(&args))
        }
        None => number,
    };
    let mut args = Args::new();
    args.set("value", value);
    words.text_with(&messages::default_note(tool, control), Some(&args))
}

/// What a slider row shows: a number control as the mirror shows it, or a lossless view's
/// coordinate as the session reports it (decision 2), with its range, step and unit.
struct Shown {
    min: f32,
    max: f32,
    step: f32,
    /// The soft range the session reports, where the tool's range has moved off the
    /// definition's (decision 30); `None` for the row's own.
    soft: Option<(f32, f32)>,
    unit: Option<Unit>,
    value: f32,
    mark: Option<Mark>,
    /// The value at the tool's defaults for the photo, which a reset goes back to.
    default: f32,
    available: bool,
}

impl Shown {
    /// The number `id` names: one of the tool's controls, or else a coordinate of one of
    /// its views. A coordinate's mark is the one its view's controls share, and it can
    /// change the photo while one of them can.
    fn of(definition: &ProcessingDefinition, state: &ToolState, id: &str) -> Option<Self> {
        if let Some(found) = definition.control(id) {
            let shown = control(state, id)?;
            let (ControlKind::Number { min, max, step, .. }, ControlValue::Number(value)) =
                (found.kind, &shown.value)
            else {
                return None;
            };
            // The range the session reports for the tool's values (decision 30); while
            // it is the definition's, the row's own soft range stands.
            let (min, max, step, soft) = match shown.range {
                Some(range) if Some(range) != definition.range(id) => {
                    (range.min, range.max, range.step, Some(range.soft))
                }
                _ => (min, max, step, None),
            };
            return Some(Self {
                min,
                max,
                step,
                soft,
                unit: found.unit,
                value: *value,
                mark: shown.mark,
                default: match shown.default {
                    ControlValue::Number(default) => default,
                    _ => *value,
                },
                available: shown.available,
            });
        }
        let (view, at) = definition.coordinate(id)?;
        let found = &view.coordinates[at];
        let shown = state.views.iter().find(|shown| shown.coordinate == id)?;
        Some(Self {
            min: found.min,
            max: found.max,
            step: found.step,
            soft: None,
            unit: found.unit,
            value: shown.value,
            mark: shown.mark,
            default: shown.default,
            // The session's answer for the coordinate itself, while a control it moves is
            // shown available, as a pending change may make one.
            available: shown.available
                && view
                    .controls
                    .iter()
                    .any(|id| control(state, id).is_some_and(|c| c.available)),
        })
    }
}

pub(super) fn slider_row(
    ui: &mut egui::Ui,
    page: &Page,
    slider: &Slider,
    changes: &mut Vec<Change>,
) {
    let (words, state) = (page.words, page.state);
    let definition = page.tool.definition();
    let (tool, id) = (definition.tool.id, slider.control);
    let Some(shown) = Shown::of(definition, state, id) else {
        return;
    };
    // darktable's hard range, where its parameters hold more than its slider takes: a
    // drag, a key and a typed value stay inside it, and a value past it shows as itself.
    let (min, max) = slider.hard.map_or((shown.min, shown.max), |(low, high)| {
        (low.max(shown.min), high.min(shown.max))
    });
    // A coordinate's words are a control's.
    let [mut label, mut full, promise] = words_of(words, tool, id, slider.label);
    // The words it reads while the photo is turned a quarter after the tool, as the
    // session reports it, as darktable swaps its lens shifts' labels.
    if slider.turned && state.turned {
        [label, full] = messages::turned(tool, id).map(|id| words.text(&id));
    }
    let unit = shown.unit.map(messages::unit_value);
    // Why the tool refuses it, where it says, in place of its promise.
    let promise = page.why_unavailable(id, shown.available).unwrap_or(promise);
    // The photo's value, as White Balance's "As shot: 5139 K", ends the tooltip.
    let promise = if slider.default_noted {
        let note = default_note(words, tool, id, &shown, slider.decimals);
        format!("{promise}\n{note}")
    } else {
        promise
    };
    // A value outside the range, where a view's controls put it, shows as the value, the
    // track at its end.
    let mut row = SliderRow::new(&label, widen(shown.value), widen(min)..=widen(max))
        .name(&full)
        .span_of(tool, id)
        .promise(&promise)
        .step(widen(shown.step))
        .step_reciprocal(slider.step_reciprocal.map_or(0.0, widen))
        .decimals(usize::from(slider.decimals))
        .mark(mark(shown.mark))
        .track(track(
            slider.track,
            (min, max),
            shown.soft.or(slider.soft).unwrap_or((min, max)),
            // The value shown, a change pending included, so a hue's drag recolours its
            // chroma track at once.
            |id| match control(state, id)?.value {
                ControlValue::Number(value) => Some(value),
                _ => None,
            },
        ))
        .curve(curve(slider.curve, page.temperature_scale))
        .wheel(page.wheel())
        .enabled(shown.available);
    if !slider.fill {
        row = row.no_fill();
    }
    // darktable's soft range: the track spans it, and the control's range stays what a
    // typed value, a script or a preset may reach. A range that follows other controls
    // spans the one the session reports (decision 30).
    if let Some((low, high)) = shown.soft.or(slider.soft) {
        row = row.soft_range(widen(low)..=widen(high));
    }
    if let Some(unit) = &unit {
        row = row.unit(unit);
    }
    // A picker at the row's end, where its tool's pick is built; an action or a shown tool
    // comes with decision 107's next steps, `ProcessingDefinition::check` refusing them
    // until then, rather than one with nothing behind it.
    let picker = match slider.end {
        Some(End::Picker(picker)) => page.button(ui.ctx(), picker),
        _ => None,
    };
    if let Some((_, button)) = &picker {
        row = row.picker(button.button());
    }
    // A mode at the row's end, its Adjust photo mode's button (decision 124): lit while that
    // photo mode is on, whichever door turned it on, and enabled while the photo takes picks
    // and gestures, as a picker's button is; drawn disabled until its photo mode is built
    // (decision 107).
    let mode = match slider.end {
        Some(End::Mode(mode)) => Some(page.mode_words(ui.ctx(), mode)),
        _ => None,
    };
    if let Some(mode) = &mode {
        row = row.quad(apertrust_ui::components::Quad {
            icon: super::line_rows::icon(mode.mode.icon),
            name: &mode.name,
            active: mode.on,
            enabled: mode.enabled,
            tip: Some(&mode.tip),
            shows: false,
        });
    }
    // A view or a compute at the row's end, a quad: a view's eye, darktable's show-mask quad
    // (decision 138), lit while its view is on and enabled while its tool renders, or a
    // compute's wand, its face's icon, enabled as at a line's end (decision 107).
    let ended = match slider.end {
        Some(end @ (End::View(_) | End::Compute(_))) => page.end_words(ui.ctx(), &[end]),
        _ => Vec::new(),
    };
    if let Some(quad) = ended.first().and_then(super::line_rows::slider_quad) {
        row = row.quad(quad);
    }
    // A warning at the row's end, its place kept while it is off (decision 107).
    let warning = match slider.end {
        Some(End::Warning(id)) => {
            let on = (page.state.warnings.iter()).any(|state| state.id == id && state.on);
            Some(on.then(|| page.words.text(&messages::warning(tool, id))))
        }
        _ => None,
    };
    if let Some(message) = &warning {
        row = row.warning(message.as_deref());
    }
    let control = id;
    match row.show(ui) {
        Some(SliderAction::Set { value, done }) => changes.push(Change::Set {
            tool,
            control,
            value: ControlValue::Number(shown_as(value, slider.decimals, min, max)),
            done,
        }),
        Some(SliderAction::Cancel { .. }) => changes.push(Change::Cancel { tool }),
        Some(SliderAction::Reset) => changes.push(Change::Reset { tool, control }),
        Some(SliderAction::ToggleKeep) => changes.push(Change::Keep {
            tool,
            control,
            kept: shown.mark != Some(Mark::Kept),
        }),
        Some(SliderAction::Picker(action)) => {
            if let Some((picker, _)) = picker {
                changes.push(page.pressed(ui, picker, action));
            }
        }
        // Its photo mode or its view on, or off pressed again, or its compute run.
        Some(SliderAction::Quad) => {
            if let Some(mode) = &mode {
                changes.push(page.mode_pressed(ui, mode));
            }
            changes.extend(page.end_change(ui, &ended, (0, EndAction::Pressed)));
        }
        None => {}
    }
}

fn choice_row(
    ui: &mut egui::Ui,
    words: &Translator,
    definition: &ProcessingDefinition,
    id: &'static str,
    style: ChoiceStyle,
    state: &ToolState,
    changes: &mut Vec<Change>,
) {
    let tool = definition.tool.id;
    let (Some(control), Some(shown)) = (definition.control(id), control(state, id)) else {
        return;
    };
    let (
        ControlKind::Choice {
            options, unported, ..
        },
        ControlValue::Choice(index),
    ) = (control.kind, &shown.value)
    else {
        return;
    };
    let [label, full, promise] = words_of(words, tool, id, None);
    let index = *index as usize;
    // Whether the photo lists the option `i`: a report that lists none lists them all.
    let lists = |i: usize| shown.options.is_empty() || shown.options.contains(&options[i]);
    let chosen = match style {
        // darktable's combobox, its kept marker the mirror's, as a slider row's. What a
        // quad runs comes with the first tool whose quad runs, as on a slider row.
        ChoiceStyle::List => {
            // The options the session reports the photo lists, in the definition's order,
            // then, while the edit holds one the photo does not list, from another photo's
            // edit, that one, chosen and disabled (decision 30).
            let mut listed: Vec<usize> = (0..options.len()).filter(|&i| lists(i)).collect();
            let stored = (!listed.contains(&index)).then(|| {
                listed.push(index);
                listed.len() - 1
            });
            let names: Vec<String> = listed
                .iter()
                .map(|&i| words.text(&messages::option(tool, id, options[i])))
                .collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            // darktable's options its operation does not port: listed, never chosen.
            let later: Vec<usize> = (0..listed.len())
                .filter(|&at| Some(at) != stored && unported.contains(&options[listed[at]]))
                .collect();
            let later_tip = words.text("choice-option-later");
            let unlisted_tip = words.text("choice-option-unavailable");
            let at = listed.iter().position(|&i| i == index).unwrap_or_default();
            // Each option's own tooltip in the list, where the words give every one, as
            // Curves' Works on's (decision 151).
            let own: Vec<String> = (listed.iter())
                .map(|&i| messages::option_promise(tool, id, options[i]))
                .collect();
            let tips: Vec<String> = if own.iter().all(|own| words.has(own)) {
                own.iter().map(|own| words.text(own)).collect()
            } else {
                Vec::new()
            };
            let tips: Vec<&str> = tips.iter().map(String::as_str).collect();
            let mut row = Choice::new(&label, &names, at)
                .name(&full)
                .promise(&promise)
                .style(parts::ChoiceStyle::Blended)
                .mark(mark(shown.mark))
                .wheel(Wheel::Pointer)
                .enabled(shown.available)
                .disabled_options(&later, &later_tip)
                .option_tips(&tips);
            if let Some(stored) = stored {
                row = row.unlisted(stored, &unlisted_tip);
            }
            match row.show(ui) {
                Some(ChoiceAction::Set(chosen)) => listed.get(chosen).copied(),
                Some(ChoiceAction::ToggleKeep) => {
                    changes.push(Change::Keep {
                        tool,
                        control: id,
                        kept: shown.mark != Some(Mark::Kept),
                    });
                    None
                }
                // A control's list takes no typed text, and draws no end items yet.
                Some(
                    ChoiceAction::Quad
                    | ChoiceAction::Typed(_)
                    | ChoiceAction::End(..)
                    | ChoiceAction::Picked(_),
                )
                | None => None,
            }
        }
        // Every option, in the definition's order: those the photo does not list drawn
        // disabled with their reasons, so the one an edit from another photo holds is
        // shown chosen and disabled, and with nothing else to choose the chosen one is drawn
        // as anywhere, the others disabled (decision 88). A segmented row has no unported
        // option.
        ChoiceStyle::Segmented => {
            let all: Vec<String> = options
                .iter()
                .map(|option| words.text(&messages::option(tool, id, option)))
                .collect();
            let all: Vec<&str> = all.iter().map(String::as_str).collect();
            let reasons: Vec<(usize, String)> = (0..options.len())
                .filter(|&i| !lists(i))
                .map(|i| {
                    let why = messages::option_unavailable(tool, id, options[i]);
                    (i, words.text(&why))
                })
                .collect();
            let reasons: Vec<(usize, &str)> =
                reasons.iter().map(|(i, why)| (*i, why.as_str())).collect();
            // Unavailable only because the photo lists just the option it holds (decision
            // 30's rule for a list), the switch says so option by option instead: the held
            // one drawn as anywhere, the others disabled with their reasons (decision 88).
            let only = check::lists_only(control, &shown.options, &shown.value);
            // An option's own tooltip where its words give one (decision 142).
            let promises: Vec<String> = (options.iter())
                .map(|option| {
                    let own = messages::option_promise(tool, id, option);
                    if words.has(&own) {
                        words.text(&own)
                    } else {
                        promise.clone()
                    }
                })
                .collect();
            let promises: Vec<&str> = promises.iter().map(String::as_str).collect();
            Segmented::new(&full, &all, index)
                .full_width()
                .promise(&promise)
                .option_promises(&promises)
                .enabled(shown.available || only)
                .disabled_options(&reasons)
                .show(ui)
        }
    };
    if let Some(chosen) = chosen {
        changes.push(Change::Set {
            tool,
            control: id,
            value: ControlValue::Choice(chosen as u32),
            done: true,
        });
    }
}

/// A boolean's row, with its end items after its switch (decision 107).
fn toggle_row(
    ui: &mut egui::Ui,
    page: &Page,
    id: &'static str,
    end: &[End],
    inverted: bool,
    changes: &mut Vec<Change>,
) {
    let (words, state) = (page.words, page.state);
    let tool = page.tool.definition().tool.id;
    let Some(shown) = control(state, id) else {
        return;
    };
    let ControlValue::Bool(stored) = shown.value else {
        return;
    };
    // An inverted row shows the opposite of the stored value and writes the opposite of
    // what it was set to ([`Row::InvertedToggle`]).
    let value = stored != inverted;
    let [label, full, promise] = words_of(words, tool, id, None);
    // Why the tool refuses it, where it says, in place of its promise.
    let promise = page.why_unavailable(id, shown.available).unwrap_or(promise);
    let after = shown
        .label_value
        .map(|value| label_value(words, tool, id, &value));
    let mut row = ToggleRow::new(&label, value)
        .name(&full)
        .promise(&promise)
        .enabled(shown.available);
    if let Some(after) = &after {
        row = row.value(after);
    }
    let ends = page.end_words(ui.ctx(), end);
    let (changed, pressed) = row.end(end_items(&ends)).show_with_end(ui);
    if let Some(pressed) = pressed {
        changes.extend(page.end_change(ui, &ends, pressed));
    }
    if let Some(on) = changed {
        changes.push(Change::Set {
            tool,
            control: id,
            value: ControlValue::Bool(on != inverted),
            done: true,
        });
    }
}

/// What a row shows after its label of the photo's value (decision 88):
/// `tool-<tool>-control-<control>-label-value`, its `$value` the number in the
/// language's format, as its `ValueFormat` writes it, with its unit, "−⅔ EV".
pub(super) fn label_value(
    words: &Translator,
    tool: &str,
    control: &str,
    value: &LabelValue,
) -> String {
    let number =
        value.write(|number, decimals, signed| words.format_number(number, decimals, signed));
    let mut args = Args::new();
    args.set("value", number);
    let with_unit = words.text_with(&messages::unit_value(value.unit), Some(&args));
    let mut args = Args::new();
    args.set("value", with_unit);
    words.text_with(&messages::label_value(tool, control), Some(&args))
}

#[cfg(test)]
mod tests;
