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

//! The one page drawer (decision 93; `docs/gui.md`, One tool model): every tool's page,
//! a processing tool's and a utility's alike, through what it asks of the tool's kind
//! ([`Rows`]); and the rows any tool may hold, which it draws itself: groups, rows
//! following a value or a setting, a tool's settings and fields, and the note under a row.

use apertrust_base::settings::Kind;
use apertrust_engine::session::ControlValue;
use apertrust_tools::{
    ControlKind, End, Fact, Field, FieldList, FieldOf, Fields, Group, GroupKind, LineStart,
    OpensIn, Row, SettingRow, ToolDefinition, Word, messages,
};
use apertrust_ui::Tip as _;
use apertrust_ui::components::{
    self as parts, Choice, ChoiceAction, CollapsibleGroup, EndAction, PlainGroup, SliderAction,
    SliderRow, ToggleRow, Wheel,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup};
use eframe::egui;

use crate::settings::ToolSettings;

use super::line_rows::{EndWords, end_items};
use super::{Change, shown_as, track, widen};

/// What the one page drawer ([`page`]) asks of a tool's page (decision 93; `docs/gui.md`,
/// One tool model): a processing tool's ([`section`](super::processing::section)) or a
/// utility's ([`crate::tool_panel::utility::section`]). The drawer draws the rows any tool
/// may hold itself, labels, collapsible groups, rows following a value, settings and
/// actions; its kind draws the rest ([`Rows::own`]): a processing tool's controls, pickers
/// and computed values, and every custom row, a utility's by its `UtilityTool::body`.
pub trait Rows {
    fn words(&self) -> &Translator;

    fn definition(&self) -> &ToolDefinition;

    /// Whether the page draws a tab strip: the tool has more than one tab to draw, which
    /// with main controls first (decision 152) are those that show.
    fn strip(&self) -> bool {
        self.definition().strip()
    }

    /// Whether its collapsible group `group` is open, as the app keeps it.
    fn group_open(&self, group: &str) -> bool;

    /// The tools' settings, as the app keeps them (decision 29).
    fn settings(&self) -> &ToolSettings;

    /// Whether a picker's words follow its setting `setting` (decision 88).
    fn words_by(&self, _setting: &str) -> bool {
        false
    }

    /// Whether the photo hides `row` (decision 88).
    fn hidden(&self, _row: &Row) -> bool {
        false
    }

    /// How many controls `rows` show now, those inside them included, are off their
    /// defaults for the photo: a collapsible group's "N set".
    fn set_in(&self, _rows: &[Row]) -> usize {
        0
    }

    /// Whether the tool says its settings make what its collapsible group `id` holds act
    /// (`ProcessingTool::group_active`): a dot after its title while it is closed, as when
    /// controls in it are set.
    fn group_active(&self, _id: &str) -> bool {
        false
    }

    /// What names why its group `id` is active, after "N set" in the tooltip of the dot:
    /// the target a picker makes, in the picker's words.
    fn group_active_note(&self, _id: &str) -> Option<String> {
        None
    }

    /// Whether rows following its control `control` show: whether its value is one of
    /// `is` (`Row::When`).
    fn follows(&self, _control: &str, _is: &[&str]) -> bool {
        false
    }

    /// Whether the tab `tab` is the chosen one (`Row::WhenTab`); a utility has none.
    fn on_tab(&self, _tab: &str) -> bool {
        false
    }

    /// Whether the tab shows its view `view` (`Row::WhenView`); a utility has none.
    fn in_view(&self, _view: OpensIn) -> bool {
        false
    }

    /// Keeps `rect`, where a row of controls on the edit was drawn, which a photo opening
    /// says over (decision 77).
    fn on_edit(&self, _rect: egui::Rect) {}

    /// Where its slider and choice rows take the scroll wheel: under the pointer, as a
    /// tool's, unless a utility says otherwise, as Export's only while focused (decision
    /// 90; `docs/gui.md`, The scroll wheel over a row).
    fn wheel(&self) -> Wheel {
        Wheel::Pointer
    }

    /// Draws `row`, one of the rows its kind draws.
    fn own(&self, ui: &mut egui::Ui, row: &Row, changes: &mut Vec<Change>);

    /// Draws `facts`, a run of a utility's facts the page shows together, as one list
    /// (decision 110); a processing tool has none.
    fn facts(&self, _ui: &mut egui::Ui, _facts: &[&Fact], _changes: &mut Vec<Change>) {}

    /// The tooltip of its group `id`'s title, where it gives one, as the Metadata tool's
    /// name the standard each group follows (decision 110).
    fn group_tip(&self, _id: &str) -> Option<String> {
        None
    }

    /// The warning button at the end of its group `id`'s title row, where a problem covers
    /// the whole group, as the Metadata tool's view-only photos among those selected
    /// (decision 110): its name and its menu.
    fn group_warning(&self, _id: &str) -> Option<(String, Vec<popup::Entry>)> {
        None
    }

    /// The item `chosen` in the menu of its group `id`'s warning button.
    fn group_warned(&self, _id: &str, _chosen: &str) {}

    /// The buttons at the end of a group's header, `ends` (decision 107), as the words a
    /// line's end items have: drawn and enabled as a line's are. A utility's groups have
    /// none.
    fn group_end_words(&self, _ctx: &egui::Context, _ends: &[End]) -> Vec<EndWords> {
        Vec::new()
    }

    /// What the press `pressed` on the group's end item `words[index]` asks, as a line's end
    /// item's press does.
    fn group_end_change(
        &self,
        _ui: &egui::Ui,
        _words: &[EndWords],
        _pressed: (usize, EndAction),
    ) -> Option<Change> {
        None
    }

    /// Why its collapsible group `id`, rows and all, is drawn disabled and closed, where
    /// what it holds is not built yet, as Export's Metadata group.
    fn group_later(&self, _id: &str) -> Option<String> {
        None
    }

    /// What its collapsible group `id` says after its title while closed, where it says
    /// something, as the Import tool's Source says "Card: EOS_DIGITAL".
    fn group_summary(&self, _id: &str) -> Option<String> {
        None
    }

    /// The title of its group `id` of the kind `kind`: the one its id and kind imply,
    /// unless a utility declares its own (decision 93).
    fn title(&self, id: &str, kind: GroupKind) -> String {
        let tool = self.definition().id;
        self.words().text(&messages::group_title(tool, id, kind))
    }

    /// The value its setting row `row` shows, and whether it can be changed: the tools'
    /// settings as the app keeps them, one `--conf` gives keeping its value for the run,
    /// its row disabled as the Settings dialog draws an overridden row (decision 43); none
    /// for a setting not kept yet, drawn disabled at its default.
    fn setting(&self, row: &SettingRow) -> Option<(ControlValue, bool)> {
        tool_setting(self.settings(), self.definition().id, row)
    }

    /// The value its worked field `field` shows ([`FieldOf::Worked`]), as the session
    /// reports it, and whether it takes typing; none where the tool works none out, drawn
    /// disabled. A utility works out none.
    fn worked(&self, _field: &str) -> Option<(f32, bool)> {
        None
    }

    /// Why the tool refused the value last typed in its worked field `field`, in its
    /// words, while the app keeps the refusal.
    fn worked_refused(&self, _field: &str) -> Option<String> {
        None
    }

    /// The control `control` as its field shows it ([`FieldOf::Control`]), as the session
    /// reports it; none where the page has no such control to show, drawn disabled. A
    /// utility has none.
    fn control_field(&self, _control: &str) -> Option<ControlField> {
        None
    }

    /// The values the field of the control `control` offers from its chevron, cut to what
    /// the session reported for the photo ([`FieldList::reads`]), in the order they are
    /// listed; none where there is no lens to cut them to, or on a page that has no such
    /// control. A utility has none.
    fn field_list(&self, _control: &str, _list: &FieldList) -> Vec<f32> {
        Vec::new()
    }

    /// The options of its choice setting `row` that cannot be chosen now, by index, and
    /// why: a utility's, as Export's Overwrite where the platform cannot ask first
    /// (decision 93).
    fn disabled(&self, _row: &SettingRow) -> Option<(Vec<usize>, String)> {
        None
    }

    /// What `row`'s tooltip says now in place of its promise, and its description: a
    /// utility's, as Export's Set size from the session's preview (decision 93).
    fn tip(&self, _row: &Row) -> Option<String> {
        None
    }

    /// The note under `row`, as a utility gives the problem that stops its work under the
    /// row it is about (decision 93).
    fn note(&self, _row: &Row) -> Option<Note> {
        None
    }

    /// The fix of the note under `row` was pressed.
    fn fixed(&self, _row: &Row) {}
}

/// A number control as its field in a line of fields shows it ([`Rows::control_field`]).
pub struct ControlField {
    pub value: f32,
    /// What the control may hold, as the session reports it.
    pub range: (f32, f32),
    /// Whether it takes typing: the control can change the photo, which takes edits.
    pub live: bool,
    /// Why it takes none, in the tool's words, where the tool says.
    pub why: Option<String>,
}

/// `tool`'s setting row `row` as `settings` keep it, and whether it can be changed: one
/// `--conf` gives keeps its value for the run, its row disabled ([`Rows::setting`]).
pub(crate) fn tool_setting(
    settings: &ToolSettings,
    tool: &str,
    row: &SettingRow,
) -> Option<(ControlValue, bool)> {
    let kept = settings.get(tool, row.id)?;
    Some((kept.clone(), !settings.overridden(tool, row.id)))
}

/// A note under a row, which a utility gives (decision 93): a problem that stops its
/// work, in `error`, the one line a row keeps, and the button of the fix it offers, by its
/// words, where it offers one, as Export's "Use $(FILE.NAME)" under its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub fix: Option<String>,
}

/// The one page drawer (decision 93): draws the page of `rows`' tool, the rows before its
/// tabs' where it has no tab strip, its tab `tab`'s, then those after, every tool's alike,
/// one container, the tool's body. Returns what the user did in `changes`.
pub fn page(ui: &mut egui::Ui, rows: &dyn Rows, tab: usize, changes: &mut Vec<Change>) {
    let definition = rows.definition();
    let tab = definition.tabs.get(tab).map_or(&[][..], |tab| tab.rows);
    let before = if rows.strip() {
        &[][..]
    } else {
        definition.before
    };
    let top = ui.cursor().top();
    for list in [before, tab, definition.after] {
        draw_list(ui, rows, list, top, changes);
    }
}

/// The rows before the tabs of `rows`' tool where it has a tab strip, drawn above it, as
/// Dynamic Range's Method row (decision 142); [`page`] draws the rest. Returns what the user
/// did in `changes`.
pub fn above_tabs(ui: &mut egui::Ui, rows: &dyn Rows, changes: &mut Vec<Change>) {
    if rows.strip() {
        draw_rows(ui, rows, rows.definition().before, changes);
    }
}

/// Draws `list`, the rows of one container, a group's, from where `ui` is now.
fn draw_rows(ui: &mut egui::Ui, rows: &dyn Rows, list: &[Row], changes: &mut Vec<Change>) {
    let top = ui.cursor().top();
    draw_list(ui, rows, list, top, changes);
}

/// Draws `list`'s rows in its container, whose first row starts at `top`: each run of
/// facts the page shows together as one list ([`Rows::facts`], decision 110), every other
/// row by itself.
fn draw_list(
    ui: &mut egui::Ui,
    rows: &dyn Rows,
    list: &[Row],
    top: f32,
    changes: &mut Vec<Change>,
) {
    let mut at = 0;
    while at < list.len() {
        let run: Vec<&Fact> = list[at..]
            .iter()
            .map_while(|row| match row {
                Row::Fact(fact) => Some(fact),
                _ => None,
            })
            .collect();
        if run.is_empty() {
            draw_row(ui, rows, &list[at], top, changes);
            at += 1;
            continue;
        }
        at += run.len();
        let shown: Vec<&Fact> = (run.into_iter())
            .filter(|fact| !rows.hidden(&Row::Fact(**fact)))
            .collect();
        if !shown.is_empty() {
            rows.facts(ui, &shown, changes);
        }
    }
}

/// Whether rows following the setting `setting` of `rows`' tool show: whether the option
/// it holds, as the page shows it ([`Rows::setting`]), else its default, is one of `is`
/// (`Row::WhenSetting`).
pub(crate) fn follows_setting(rows: &dyn Rows, setting: &str, is: &[&str]) -> bool {
    let definition = rows.definition();
    let Some(row) = definition.setting(setting) else {
        return false;
    };
    let ControlKind::Choice { options, .. } = row.kind else {
        return false;
    };
    let kept = rows.setting(row).map(|(value, _)| value);
    match kept.unwrap_or_else(|| row.default()) {
        ControlValue::Choice(at) => options
            .get(at as usize)
            .is_some_and(|option| is.contains(option)),
        _ => false,
    }
}

/// Draws `row` of the container whose rows start at `top`: a group with nothing drawn
/// above it there is its first row (decision 100), whatever rows before it the photo hides
/// or a mode leaves out.
pub(super) fn draw_row(
    ui: &mut egui::Ui,
    rows: &dyn Rows,
    row: &Row,
    top: f32,
    changes: &mut Vec<Change>,
) {
    // A row the photo gives nothing to do is not drawn, and screen readers find no node
    // for it (decision 88).
    if rows.hidden(row) {
        return;
    }
    // Where a row of controls on the edit is drawn, for a photo opening's tip: a line only
    // with a control at its start.
    let on_edit = !matches!(
        row,
        Row::Group(_)
            | Row::When { .. }
            | Row::WhenTab { .. }
            | Row::WhenView { .. }
            | Row::WhenSetting { .. }
            | Row::Setting(_)
            | Row::Fields(_)
            | Row::Line {
                start: LineStart::None | LineStart::Label(_) | LineStart::CurveReadout,
                ..
            }
            | Row::Computed(_)
            | Row::Reference { .. }
            | Row::PickWarnings { .. }
            | Row::Field(_)
    );
    let start = ui.cursor().top();
    draw_kind(ui, rows, row, top, changes);
    if on_edit {
        let bottom = ui.min_rect().bottom().max(start);
        rows.on_edit(egui::Rect::from_x_y_ranges(
            ui.max_rect().x_range(),
            start..=bottom,
        ));
    }
    if let Some(note) = rows.note(row) {
        note_row(ui, rows, row, &note);
    }
}

/// The note under `row` (decision 93): its text in `error`, in the small text, wrapped,
/// and the button of its fix, which tells the page when it is pressed.
fn note_row(ui: &mut egui::Ui, rows: &dyn Rows, row: &Row, note: &Note) {
    let t = apertrust_ui::theme(ui.ctx());
    let text = egui::RichText::new(&note.text)
        .size(t.text.small)
        .color(t.colors.error);
    ui.add(egui::Label::new(text).wrap());
    if let Some(fix) = &note.fix
        && parts::Button::new(fix).show(ui).clicked()
    {
        rows.fixed(row);
    }
}

/// Draws `row` of the container whose rows start at `top`: the rows any tool may hold
/// here, the others by `rows`' kind. A mode's rows are its container's.
fn draw_kind(ui: &mut egui::Ui, rows: &dyn Rows, row: &Row, top: f32, changes: &mut Vec<Change>) {
    match row {
        Row::Group(group) => {
            // Nothing drawn in its container yet: its first row.
            let first = ui.cursor().top() <= top;
            group_row(ui, rows, group, first, changes);
        }
        Row::When {
            control,
            is,
            rows: inside,
        } => {
            if rows.follows(control, is) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::WhenTab { tab, rows: inside } => {
            if rows.on_tab(tab) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::WhenView { view, rows: inside } => {
            if rows.in_view(*view) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::WhenSetting {
            setting,
            is,
            rows: inside,
        } => {
            if follows_setting(rows, setting, is) {
                for row in *inside {
                    draw_row(ui, rows, row, top, changes);
                }
            }
        }
        Row::Setting(setting) => setting_row(ui, rows, setting, changes),
        Row::Fields(fields) => fields_row(ui, rows, fields, changes),
        _ => rows.own(ui, row, changes),
    }
}

/// The most a worked field takes typed ([`FieldOf::Worked`]), from 0: every whole number
/// an f32 holds exactly, so a value the tool cannot take reaches the tool, which refuses
/// it, rather than being clamped; no lower, so the line's least width is measured from 0.
const WORKED: f32 = 16_777_216.0;

/// The value a worked field is sized for, five digits, wider than any photo's side, rather
/// than [`WORKED`]'s eight.
const WORKED_FITS: f64 = 99_999.0;

/// What a field shows, owned for the row to borrow.
struct Shown {
    name: String,
    unit: Option<String>,
    tip: Option<String>,
    refused: Option<String>,
    /// What a control's field says of a value of 0 or below typed, and of 0 held.
    refusal: Option<String>,
    warning: Option<String>,
    live: bool,
    value: f64,
    range: (f32, f32),
    decimals: u8,
    /// The values it offers from its chevron with the words that list each, none where the
    /// field offers no list; empty where it has no values to offer for now.
    list: Option<Vec<(f64, String)>>,
}

/// What `field` shows, from the page's words and values.
fn shown_field(page: &dyn Rows, field: &Field) -> Shown {
    let (words, tool) = (page.words(), page.definition().id);
    let unit = field.unit.map(|unit| words.text(&messages::unit(unit)));
    match &field.of {
        FieldOf::Setting(setting) => {
            let [_, full, _] = messages::setting_row(tool, setting);
            let (value, live) = page
                .setting(setting)
                .unwrap_or_else(|| (setting.default(), false));
            Shown {
                name: full.map(|id| words.text(&id)).unwrap_or_default(),
                unit,
                tip: setting_tips(page, setting).0,
                refused: None,
                refusal: None,
                warning: None,
                live,
                value: match value {
                    ControlValue::Number(value) => widen(value),
                    _ => 0.0,
                },
                range: match setting.kind {
                    ControlKind::Number { min, max, .. } => (min, max),
                    _ => (0.0, 0.0),
                },
                decimals: setting.decimals,
                list: None,
            }
        }
        &FieldOf::Worked { id, .. } => {
            let [name, promise] = messages::worked(tool, id).map(|id| words.text(&id));
            let (value, live) = page.worked(id).unwrap_or((0.0, false));
            Shown {
                name,
                unit,
                tip: Some(promise),
                refused: page.worked_refused(id),
                refusal: None,
                warning: None,
                live,
                value: widen(value),
                range: (0.0, WORKED),
                decimals: 0,
                list: None,
            }
        }
        &FieldOf::Control {
            control,
            decimals,
            unknown,
            list,
        } => {
            let name = words.text(&messages::full(tool, control));
            let promise = words.text(&messages::promise(tool, control));
            let shown = page.control_field(control);
            let value = shown.as_ref().map_or(0.0, |shown| shown.value);
            let live = shown.as_ref().is_some_and(|shown| shown.live);
            // Why it takes no typing, else its full name, then its promise.
            let why = shown.as_ref().and_then(|shown| shown.why.clone());
            Shown {
                tip: Some(why.unwrap_or_else(|| format!("{name}\n{promise}"))),
                name,
                unit,
                refused: None,
                refusal: Some(words.text(&messages::field_refusal(tool, control))),
                warning: (unknown && value == 0.0)
                    .then(|| words.text(&messages::field_unknown(tool, control))),
                live,
                value: widen(value),
                range: shown.map_or((0.0, 0.0), |shown| shown.range),
                decimals,
                list: list.map(|list| {
                    (page.field_list(control, &list).into_iter())
                        .map(|value| (widen(value), entry_words(words, field, value, decimals)))
                        .collect()
                }),
            }
        }
    }
}

/// The words that list `value` in the list of `field`: the number at the decimals the field
/// shows, without the zeros after its last digit, after the separator and with the unit the
/// field writes, "f/5.6", "50 mm", as the language writes the unit.
fn entry_words(words: &Translator, field: &Field, value: f32, decimals: u8) -> String {
    let number = words.format_number(f64::from(value), usize::from(decimals), false);
    let separator = words.decimal_separator();
    let number = if number.contains(separator) {
        (number.trim_end_matches('0'))
            .trim_end_matches(separator)
            .to_owned()
    } else {
        number
    };
    let number = field.before.map_or(number.clone(), |before| {
        format!("{}{number}", before.text())
    });
    match field.unit {
        Some(unit) => {
            let mut args = Args::new();
            args.set("value", number);
            words.text_with(&messages::unit_value(unit), Some(&args))
        }
        None => number,
    }
}

/// A line of fields (decision 107): a utility's settings, Export's `[w] × [h] px`, or a
/// processing tool's number controls ([`FieldOf::Control`]) or values it works out
/// ([`FieldOf::Worked`]). A control's field shows the value the page reports for it
/// ([`Rows::control_field`]) with the decimals it needs, named and tipped by the control's
/// words, its full name first; a value typed is reported as [`Change::Set`], one change and
/// one history step, but for one of 0 or below, which is refused with the control's reason
/// while it is typed, and a value of 0 where it stands for none the photo records, which is
/// drawn in the warning state. A setting's field shows its value as
/// the page shows it, named by its words with its unit, its tooltip a setting row's
/// ([`setting_tips`]), and is drawn disabled, that tooltip its reason, where the page says
/// it is not live, as where `--conf` gives it; a value typed is reported as
/// [`Change::Setting`] by its key, rounded to the decimals the field shows. A worked field
/// shows the whole number the page reports for it ([`Rows::worked`]), named by its words
/// ([`messages::worked`]), drawn disabled where the page reports none or the photo takes no
/// edit, and in its error state where the tool refused the value last typed
/// ([`Rows::worked_refused`]); a value typed is reported as [`Change::Field`] as typed.
fn fields_row(ui: &mut egui::Ui, page: &dyn Rows, fields: &Fields, changes: &mut Vec<Change>) {
    let (words, tool) = (page.words(), page.definition().id);
    let shown: Vec<Shown> = (fields.fields.iter())
        .map(|field| shown_field(page, field))
        .collect();
    let row: Vec<parts::RowField<'_>> = (fields.fields.iter().zip(&shown))
        .map(|(field, shown)| {
            let (min, max) = shown.range;
            let mut row = parts::RowField::new(&shown.name, shown.value, widen(min)..=widen(max))
                .decimals(usize::from(shown.decimals));
            if let Some(before) = field.before {
                row = row.before(before.text());
            }
            if let Some(unit) = &shown.unit {
                row = row.unit(unit);
            }
            if let Some(why) = &shown.refused {
                row = row.refused(why);
            }
            if field.of.worked().is_some() {
                row = row.fits(WORKED_FITS);
            }
            // A control's field refuses a value of 0 or below, which it may hold as unknown,
            // and shows the zeros after its last digit only where they are needed.
            if field.of.control().is_some() {
                row = row.trimmed();
                if let Some(list) = &shown.list {
                    row = row.list(list);
                }
                if let Some(why) = &shown.refusal {
                    row = row.above(0.0, why);
                }
                if let Some(why) = &shown.warning {
                    row = row.warning(why);
                }
            }
            match (&shown.tip, shown.live) {
                (tip, false) => row = row.disabled(tip.as_deref().unwrap_or_default()),
                (Some(tip), true) => row = row.tip(tip),
                (None, true) => {}
            }
            row
        })
        .collect();
    let name = words.text(fields.words);
    let id = egui::Id::unique(("fields row", tool, fields.id));
    let mut line = parts::FieldsRow::new(id, &name, &row);
    if fields.labelled {
        line = line.labelled();
    }
    let Some((at, typed)) = line.show(ui) else {
        return;
    };
    let (min, max) = shown[at].range;
    let change = match fields.fields[at].of {
        FieldOf::Setting(setting) => Change::Setting {
            tool,
            setting: setting.key.unwrap_or(setting.id),
            value: ControlValue::Number(shown_as(typed, setting.decimals, min, max)),
            done: true,
        },
        FieldOf::Worked { id, .. } => Change::Field {
            tool,
            field: id,
            value: typed as f32,
        },
        FieldOf::Control {
            control, decimals, ..
        } => {
            // What rounds to 0 at the decimals it shows is none either.
            let value = shown_as(typed, decimals, min, max);
            if value <= 0.0 {
                return;
            }
            Change::Set {
                tool,
                control,
                value: ControlValue::Number(value),
                done: true,
            }
        }
    };
    changes.push(change);
}

/// What a setting's row says over it, in the page's words: its tooltip, the page's for it
/// where the page gives one, else the setting's promise; and the page's alone, which is its
/// description too where the row shows one.
fn setting_tips(page: &dyn Rows, setting: &SettingRow) -> (Option<String>, Option<String>) {
    let (words, tool) = (page.words(), page.definition().id);
    let [_, _, promise] = messages::setting_row(tool, setting);
    let tip = page.tip(&Row::Setting(*setting));
    (tip.clone().or(promise.map(|id| words.text(&id))), tip)
}

/// One of darktable's own settings for a tool, or a utility's: no control, so nothing an
/// edit stores. One the app keeps in settings is drawn live with its value there, a change
/// reported as [`Change::Setting`] by its key in full where it names one, else by its id;
/// any other, the colour checker's chart, is drawn disabled at darktable's default until
/// what uses it is built. Its words are its own where it declares them (decision 93); a
/// tooltip the page supplies, as a utility's from the session, replaces its promise and
/// is its description too; options the page says cannot be chosen now are drawn disabled
/// with the page's reason; and a boolean whose words name No and Yes is darktable's choice
/// of the two (decision 90).
fn setting_row(
    ui: &mut egui::Ui,
    page: &dyn Rows,
    setting: &SettingRow,
    changes: &mut Vec<Change>,
) {
    let (words, tool) = (page.words(), page.definition().id);
    let [label, full, _] =
        messages::setting_row(tool, setting).map(|id| id.map(|id| words.text(&id)));
    let (label, full) = (label.unwrap_or_default(), full.unwrap_or_default());
    // The page's tooltip for it, its description too, else its promise.
    let (promise, tip) = setting_tips(page, setting);
    let (value, live) = page
        .setting(setting)
        .unwrap_or_else(|| (setting.default(), false));
    let id = setting.key.unwrap_or(setting.id);
    let mut set = |value: ControlValue, done: bool| {
        changes.push(Change::Setting {
            tool,
            setting: id,
            value,
            done,
        });
    };
    let options: Vec<String> = messages::setting_row_options(tool, setting)
        .into_iter()
        .map(|word| match word {
            Word::Message(id) => words.text(&id),
            Word::Name(name) => name,
        })
        .collect();
    let options: Vec<&str> = options.iter().map(String::as_str).collect();
    // A boolean drawn as darktable's choice of No and Yes, false the first.
    if let (true, ControlValue::Bool(on)) = (setting.no_or_yes(), &value) {
        let mut row = Choice::new(&label, &options, usize::from(*on))
            .name(&full)
            .style(parts::ChoiceStyle::Blended)
            .wheel(page.wheel())
            .enabled(live);
        if let Some(promise) = &promise {
            row = row.promise(promise);
        }
        if let Some(tip) = &tip {
            row = row.description(tip);
        }
        if let Some(ChoiceAction::Set(chosen)) = row.show(ui) {
            set(ControlValue::Bool(chosen == 1), true);
        }
        return;
    }
    match (setting.kind, value) {
        (
            ControlKind::Number {
                min,
                max,
                step,
                default,
            },
            ControlValue::Number(value),
        ) => {
            let mut row = SliderRow::new(&label, widen(value), widen(min)..=widen(max))
                .name(&full)
                .step(widen(step))
                .decimals(usize::from(setting.decimals))
                .wheel(page.wheel())
                .enabled(live);
            if let Some(promise) = &promise {
                row = row.promise(promise);
            }
            // The unit the settings schema declares for it, as a control's.
            let declared = apertrust_tools::settings::setting(tool, setting.id);
            let unit = declared.and_then(|declared| match declared.kind() {
                Kind::Number(number) => number.unit.map(|unit| format!("unit-{unit}-value")),
                _ => None,
            });
            if let Some(unit) = &unit {
                row = row.unit(unit);
            }
            // A setting's track follows no control.
            row = row.track(track(setting.track, (min, max), (min, max), |_| None));
            match row.show(ui) {
                Some(SliderAction::Set { value, done }) => {
                    let value = shown_as(value, setting.decimals, min, max);
                    set(ControlValue::Number(value), done);
                }
                // A setting keeps no gesture to cancel: the popup's cancel writes back the
                // value it opened with.
                Some(SliderAction::Cancel { value }) => {
                    let value = shown_as(value, setting.decimals, min, max);
                    set(ControlValue::Number(value), true);
                }
                Some(SliderAction::Reset) => set(ControlValue::Number(default), true),
                _ => {}
            }
        }
        (
            ControlKind::Choice {
                options: ids,
                unported,
                ..
            },
            ControlValue::Choice(chosen),
        ) => {
            // What each option makes a picker do, where a picker's words follow the setting
            // (decision 88).
            let tips: Vec<String> = if page.words_by(setting.id) {
                ids.iter()
                    .map(|o| words.text(&messages::setting_option_promise(tool, setting.id, o)))
                    .collect()
            } else {
                Vec::new()
            };
            let tips: Vec<&str> = tips.iter().map(String::as_str).collect();
            // The closed row's tooltip is the chosen option's own where the options have
            // tips, else the setting's.
            let closed = tips.get(chosen as usize).copied().or(promise.as_deref());
            // An option still to come is listed, as one darktable lists that is not ported,
            // and so is one the page says cannot be chosen now, each with its own reason.
            let later_tip = words.text("choice-option-later");
            let later: Vec<usize> = (ids.iter().enumerate())
                .filter(|(_, option)| unported.contains(option))
                .map(|(at, _)| at)
                .collect();
            let now = page.disabled(setting);
            let reasons: Vec<(usize, &str)> = now
                .iter()
                .flat_map(|(now, why)| now.iter().map(move |at| (*at, why.as_str())))
                .collect();
            let mut row = Choice::new(&label, &options, chosen as usize)
                .name(&full)
                .option_tips(&tips)
                .disabled_options(&later, &later_tip)
                .disabled_reasons(&reasons)
                .style(parts::ChoiceStyle::Blended)
                .wheel(page.wheel())
                .enabled(live);
            if let Some(closed) = closed {
                row = row.promise(closed);
            }
            if let Some(tip) = &tip {
                row = row.description(tip);
            }
            if let Some(ChoiceAction::Set(chosen)) = row.show(ui) {
                set(ControlValue::Choice(chosen as u32), true);
            }
        }
        (ControlKind::Bool { .. }, ControlValue::Bool(on)) => {
            let promise = promise.unwrap_or_default();
            let toggled = ToggleRow::new(&label, on)
                .name(&full)
                .promise(&promise)
                .enabled(live)
                .show(ui);
            if let Some(on) = toggled.filter(|_| live) {
                set(ControlValue::Bool(on), true);
            }
        }
        // No setting is curve points (`ProcessingDefinition::check`), and a kept value is
        // its kind's.
        _ => {}
    }
}

/// A collapsible group, or an options group, with its mark (decision 100): its title,
/// closed or open as the app keeps it, its end items at the header's end (decision 107), and
/// its rows while open. While closed with controls
/// or settings set, a dot says so, and its tooltip how many, as the wireframe's "Margins:
/// 1 set", and where the tool says its settings make the group act, what they make it do.
fn group_row(
    ui: &mut egui::Ui,
    page: &dyn Rows,
    group: &Group,
    first: bool,
    changes: &mut Vec<Change>,
) {
    let tool = page.definition().id;
    let Group {
        id,
        kind,
        rows,
        ends,
        ..
    } = *group;
    let title = page.title(id, kind);
    let options = kind == GroupKind::Options;
    if kind == GroupKind::Plain {
        PlainGroup::new(&title)
            .first(first)
            .show(ui, |ui| draw_rows(ui, page, rows, changes));
        return;
    }
    // A group with no rows has nothing behind it yet: drawn disabled, as a tab with none;
    // so is one whose rows the page says are not built yet.
    let tip = page.group_tip(id);
    let later = page.group_later(id);
    let summary = page.group_summary(id);
    if rows.is_empty() || later.is_some() {
        let later = later.unwrap_or_else(|| page.words().text("section-tab-later"));
        let mut group = CollapsibleGroup::new(&title, false)
            .options(options)
            .first(first)
            .summary(summary.as_deref())
            .disabled(&later);
        if let Some(tip) = &tip {
            group = group.tip(tip);
        }
        group.show(ui, |_| {});
        return;
    }
    let open = page.group_open(id);
    // A group the tool says acts shows its dot as one set control does.
    let active = page.group_active(id);
    let set = page.set_in(rows).max(usize::from(active));
    // A scope, whose response is the group's row while it is closed, carries the tooltip.
    let warning = page.group_warning(id);
    let end_words = page.group_end_words(ui.ctx(), ends);
    let group = ui.scope(|ui| {
        let mut group = CollapsibleGroup::new(&title, open)
            .options(options)
            .first(first)
            .set(set)
            .summary(summary.as_deref())
            .ends(end_items(&end_words));
        if let Some(tip) = &tip {
            group = group.tip(tip);
        }
        if let Some((name, menu)) = &warning {
            group = group.end_warning(name, menu.clone());
        }
        group.show_with(ui, |ui| draw_rows(ui, page, rows, changes))
    });
    if !open && set > 0 {
        let mut args = Args::new();
        args.set("group", title.as_str());
        args.set("count", set);
        let mut tip = page.words().text_with("collapsible-group-tip", Some(&args));
        if let Some(note) = page.group_active_note(id).filter(|_| active) {
            tip.push_str(" · ");
            tip.push_str(&note);
        }
        group.response.tip(tip);
    }
    if let Some(chosen) = &group.inner.chosen {
        page.group_warned(id, chosen);
    }
    if let Some(pressed) = group.inner.end.clone() {
        changes.extend(page.group_end_change(ui, &end_words, pressed));
    }
    if group.inner.toggled {
        changes.push(Change::Group { tool, group: id });
    }
}

#[cfg(test)]
mod tests;
