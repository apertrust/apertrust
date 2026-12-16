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

//! The utility tools' behaviour (decision 93; `docs/gui.md`, One tool model): darktable's
//! `lib_api.h` to [`apertrust_tools::utility`]'s declarations, as the trait
//! `ProcessingTool` is `iop_api.h`'s non-GUI half to a processing tool's.
//!
//! - **[`UtilityTool`]** is what a utility does: its page's custom rows, each drawn by its
//!   [`UtilityTool::body`] with the row's widget, its own ↺, where its declaration says
//!   so, and its presets' pull-down, where it has presets ([`UtilityTool::presets`]). Its egui code stays in its module (`history`, `scopes`, `collections` for
//!   Collections).
//! - **One [`Context`] for every utility:** the mirror, the settings, the words and the
//!   frame's commands for the session.
//! - **The shell's part,** its section open or closed and the peek keys, is the header's
//!   ([`crate::tool_panel::header::Head`]), drawn from the declaration by
//!   [`crate::tool_panel::header::header`] as every tool's is, so neither `body` nor the
//!   context holds it.
//! - **One page drawer** ([`crate::tool_panel::page::page`]) draws a utility's page as it
//!   draws a processing tool's ([`rows`]): labels, groups, settings and actions itself, and each
//!   custom row by the utility's `body`. `UtilityDefinition::check` refuses every row that
//!   edits, so the drawer leaves a utility nothing else. History's tab draws its page with
//!   [`rows`] under a header of its own ([`header`]), which stays at the tab's top.
//! - **The Tools panel** draws each utility of a tab but Scopes and History through its
//!   `UtilityTool`, whatever its actions ([`PanelTool`], [`panel()`]): its ⋯'s items ([`UtilityTool::options`]), its reveal ([`UtilityTool::reveal`]), its
//!   section ([`UtilityTool::panel`]) and what it asked for, into one [`Asked`].

mod panel;

pub use panel::{Asked, PanelTool, Request, own_first, panel, pressed, route_settings};

use std::cell::RefCell;
use std::path::Path;

use apertrust_engine::session::{Command, ControlValue};
use apertrust_tools::utility::UtilityDefinition;
use apertrust_tools::{
    Fact, FieldRow, GroupKind, Reset, Row, SettingRow, ToolDefinition, Widget, messages,
};
use apertrust_ui::components as parts;
use apertrust_ui::popup::Entry as MenuEntry;
use apertrust_ui::{Translator, translator};
use eframe::egui;

use crate::actions::{self, State};
use crate::mirror::Mirror;
use crate::presets::{self, Menu};
use crate::settings::{Settings, ToolSettings};
use crate::tool_panel::header::{Head, Pressed};
use crate::tool_panel::page::{Note, Rows};
use crate::tool_panel::{self, Change};

/// What every utility is given each frame (decision 93): what the session reported, the
/// registry's actions, the settings, the words, and the commands the frame sends the
/// session once the Tools panel is drawn. A task window's tool is drawn with no mirror
/// (decision 113), as it reads nothing of the open photo, and no registry, as its ⋯ holds
/// none of its actions.
pub struct Context<'a> {
    pub mirror: Option<&'a Mirror>,
    pub registry: Option<&'a actions::Registry>,
    pub settings: &'a Settings,
    pub words: &'a Translator,
    pub commands: &'a mut Vec<Command>,
}

impl<'a> Context<'a> {
    /// What the session reported, for a utility of the Tools panel, which is always drawn
    /// with it; never asked by a task window's tool, drawn with none.
    pub fn mirror(&self) -> &'a Mirror {
        self.mirror
            .expect("a utility of the Tools panel is drawn with the mirror")
    }
}

/// A utility tool's behaviour (decision 93), darktable's `lib_api.h`: its declaration, its
/// page's custom rows, its own ↺, and what it asks of the app as the Tools panel draws it
/// ([`panel()`]), so a utility needs only this and its place in the frame's list.
pub trait UtilityTool {
    /// What its page's widgets ask the app for, beyond the session's commands.
    type Action;

    fn definition(&self) -> &'static UtilityDefinition;

    /// Draws the custom row of its page showing `widget`, one of its own, called once per
    /// custom row each frame, and returns what it asked for.
    fn body(
        &mut self,
        widget: Widget,
        ui: &mut egui::Ui,
        cx: &mut Context<'_>,
    ) -> Vec<Self::Action>;

    /// Its header's ↺, where its declaration's `reset` is its own (`Reset::Own`).
    fn reset(&mut self, _cx: &mut Context<'_>) {}

    /// Whether its own ↺ can change anything now, which [`panel()`] draws it disabled
    /// without: a utility that draws its own section, as Export does, decides it itself.
    fn resettable(&self) -> bool {
        false
    }

    /// Its presets' pull-down, where its declaration has presets and the app a folder for
    /// them, `menu`'s (decision 106): what builds its entries, in the words given, as it
    /// opens, so its folder is read then and not every frame. None leaves the button drawn
    /// disabled.
    fn presets(&self, _menu: &Menu) -> Option<Presets> {
        None
    }

    /// The settings a preset of it saved now holds, where its presets are of its settings
    /// (decision 106), as Export's and the Metadata tool's are, but those `--conf` gives;
    /// none for a utility with no such presets.
    fn preset_settings(&self) -> Option<presets::Settings> {
        None
    }

    /// Default settings, a built-in preset or the person's in `folder`, `item`, applied to
    /// its settings with no history step: a utility edits no photo (decision 106). Returns
    /// the name of the person's preset applied, which Update, Rename… and Delete… then act
    /// on; one that cannot be applied changes nothing.
    fn apply_preset(&mut self, _folder: &Path, _item: &presets::Item) -> Option<String> {
        None
    }

    /// Its presets in `folder` written, renamed or deleted: read again where it shows them,
    /// as Export's Summary names the one in use.
    fn presets_written(&mut self, _folder: &Path) {}

    /// The value its setting row `row` shows, one naming its key in full, where it keeps
    /// it: its settings are the settings store's, never the tools' (decision 93). None
    /// for one not kept yet, drawn disabled at its default.
    fn setting(&self, _row: &SettingRow) -> Option<ControlValue> {
        None
    }

    /// Its setting `key`, named in full, set to `value`, as a change of its setting row is
    /// routed to it as it is drawn ([`route_settings`]), unless [`Self::given`] (decision 93).
    fn set(&mut self, _key: &str, _value: &ControlValue) {}

    /// Whether `--conf` gives its setting `key` for this run (decision 43): its row is
    /// then drawn disabled at the value given, saying so, and a change of it is refused.
    fn given(&self, _key: &str) -> bool {
        false
    }

    /// The options of its choice setting `row` that cannot be chosen now, by index, and
    /// why, in `words`.
    fn disabled(&self, _row: &SettingRow, _words: &Translator) -> Option<(Vec<usize>, String)> {
        None
    }

    /// What `row`'s tooltip says now, in `words`, in place of its promise, and its
    /// description.
    fn tip(&self, _row: &Row, _words: &Translator) -> Option<String> {
        None
    }

    /// The note under `row`, in `words`.
    fn note(&self, _row: &Row, _words: &Translator) -> Option<Note> {
        None
    }

    /// The fix of the note under `row` was pressed, the note in `words`.
    fn fix(&mut self, _row: &Row, _words: &Translator) {}

    /// How many settings its custom row `widget` shows off their defaults, which a
    /// collapsible group holding it counts in its "N set".
    fn set_in(&self, _widget: Widget) -> usize {
        0
    }

    /// The spacing between its page's rows and their parts, where it is not the style's:
    /// Export's rows stack with no gap between them, as its custom rows have them.
    fn spacing(&self, _ui: &egui::Ui) -> Option<egui::Vec2> {
        None
    }

    /// Where its page's slider and choice rows take the scroll wheel: under the pointer, as
    /// a tool's, unless it says otherwise, as Export's only while focused (decision 90).
    fn wheel(&self) -> parts::Wheel {
        parts::Wheel::Pointer
    }

    /// Whether its collapsible group `group` is open, where it keeps its groups' open state
    /// itself, as the Metadata tool does in its settings so that its presets hold it
    /// (decision 110); none leaves it to the shell's `edit.groups`.
    fn open(&self, _group: &str) -> Option<bool> {
        None
    }

    /// Its collapsible group `group` opened or closed, where it keeps their state
    /// ([`Self::open`]).
    fn set_open(&mut self, _group: &str, _open: bool) {}

    /// Whether its page hides `row` now, as the Metadata tool's ＋ hides a row, and a group
    /// whose every row it hides.
    fn hidden(&self, _row: &Row) -> bool {
        false
    }

    /// Draws `facts`, a run of its facts its page shows together (decision 110), and
    /// returns what they asked for.
    fn facts(
        &mut self,
        _ui: &mut egui::Ui,
        _facts: &[&Fact],
        _cx: &mut Context<'_>,
    ) -> Vec<Self::Action> {
        Vec::new()
    }

    /// Draws its field `field` (decision 110), and returns what it asked for.
    fn field(
        &mut self,
        _ui: &mut egui::Ui,
        _field: &FieldRow,
        _cx: &mut Context<'_>,
    ) -> Vec<Self::Action> {
        Vec::new()
    }

    /// Whether its field `field` holds a value, which a closed collapsible group holding it
    /// counts in its "N set".
    fn holds(&self, _field: &FieldRow, _mirror: &Mirror) -> bool {
        false
    }

    /// The warning button at the end of its group `group`'s title row, its name and menu,
    /// where a problem covers the whole group ([`tool_panel::page::Rows::group_warning`]).
    fn group_warning(&self, _group: &str, _cx: &Context<'_>) -> Option<(String, Vec<MenuEntry>)> {
        None
    }

    /// The item `chosen` in the menu of its group `group`'s warning button.
    fn group_warned(&mut self, _group: &str, _chosen: &str, _cx: &mut Context<'_>) {}

    /// Why its collapsible group `group`, rows and all, is drawn disabled and closed, in
    /// `words`, where what it holds is not built yet ([`tool_panel::page::Rows::group_later`]).
    fn group_later(&self, _group: &str, _words: &Translator) -> Option<String> {
        None
    }

    /// What its collapsible group `group` says after its title while closed, in `words`
    /// ([`tool_panel::page::Rows::group_summary`]).
    fn group_summary(&self, _group: &str, _words: &Translator) -> Option<String> {
        None
    }

    /// Why its presets button is drawn disabled, in `words`, where its declaration has
    /// presets that are not built yet, as the Import tool's.
    fn presets_later(&self, _words: &Translator) -> Option<String> {
        None
    }

    /// What its header's ＋ opens, where its declaration has one (`rows_shown`), in
    /// `words`: its groups, each a submenu of its rows, checked where shown.
    fn rows_menu(&self, _words: &Translator) -> Vec<MenuEntry> {
        Vec::new()
    }

    /// The row `id` was chosen in ＋: show it, or hide it.
    fn row_chosen(&mut self, _id: &str) {}

    /// Its ⋯'s items in the Tools panel, `declared` those its declaration gives, before
    /// the layout's: those alone, unless it has items of its own, put first
    /// ([`own_first`]) or after them.
    fn options(&self, declared: Vec<MenuEntry>, _cx: &Context<'_>) -> Vec<MenuEntry> {
        declared
    }

    /// A menu, a key or a History line asked for its section, which the Tools panel
    /// scrolls to: called before it is drawn in that frame, as Export… gives Export's
    /// button the focus.
    fn reveal(&mut self, _ctx: &egui::Context) {}

    /// Draws its section in the Tools panel with `head`, what it asked for going into
    /// `out`: as [`panel()`] draws a utility's, unless it draws its own.
    fn panel(&mut self, ui: &mut egui::Ui, cx: &mut Context<'_>, head: Head, out: &mut Asked)
    where
        Self: Sized,
    {
        panel(ui, self, cx, head, out);
    }

    /// A press of its header, `pressed`, as the app takes it into `out`: as [`pressed()`]
    /// takes every utility's, unless it has items of its own in ⋯ or takes a press its
    /// own way.
    fn pressed(&mut self, pressed: Pressed, _cx: &Context<'_>, out: &mut Asked) {
        self::pressed(&self.definition().tool, pressed, out);
    }

    /// What its custom rows asked for, `actions`, as the app takes it into `out`; every
    /// utility says, so none loses its rows' actions unseen, one drawn apart from the
    /// Tools panel's list taking nothing here.
    fn rows_asked(&mut self, actions: Vec<Self::Action>, out: &mut Asked);
}

/// What builds a utility's presets' pull-down as it opens, in the words given
/// ([`UtilityTool::presets`]).
pub type Presets = Box<dyn FnOnce(&Translator) -> Vec<MenuEntry>>;

/// What a utility's section did this frame: what its header asked the app for, its own
/// ↺ carried out; what the page drawer's rows asked for, a collapsible group opened or
/// closed; and what its custom rows asked for.
#[derive(Debug)]
pub struct Drawn<A> {
    pub pressed: Vec<Pressed>,
    pub changes: Vec<Change>,
    pub actions: Vec<A>,
}

/// Draws `tool`'s section, its header from its declaration ([`tool_panel::header::header`])
/// as `head` has it, ↺ drawn disabled unless `resettable`, its presets opening the
/// pull-down the tool builds for `head.presets` ([`UtilityTool::presets`]), and, while
/// open, its page ([`rows`]). Its own ↺ is carried out here ([`UtilityTool::reset`]).
pub fn section<T: UtilityTool>(
    ui: &mut egui::Ui,
    tool: &mut T,
    cx: &mut Context<'_>,
    head: Head,
    resettable: bool,
) -> Drawn<T::Action> {
    let definition = &tool.definition().tool;
    let [title, reset, name] = titles(cx.words, definition);
    let about = about(cx.words, definition);
    let shown_name = cx.words.text(&messages::rows_shown(definition.id));
    let (photo, layout) = (head.photo, head.layout);
    let (mut changes, mut actions) = (Vec::new(), Vec::new());
    let presets = (head.presets.as_ref()).and_then(|menu| tool.presets(menu));
    let later = tool.presets_later(cx.words);
    let mut section =
        tool_panel::header::header(definition, &title, &reset, &name, resettable, about, head);
    if let Some(slot) = slot(tool.definition()) {
        section = section.slot(slot);
    }
    if let Some(later) = &later {
        section = section.presets_later(later);
    }
    if let Some(build) = presets {
        let words = translator(ui.ctx());
        section = section.presets(true).presets_menu(move || build(&words));
    }
    if tool.definition().rows_shown {
        section = section
            .rows_shown(&shown_name)
            .rows_menu(tool.rows_menu(cx.words));
    }
    let out = section.show(ui, |ui| (changes, actions) = rows(ui, tool, cx));
    if let Some(id) = &out.rows {
        tool.row_chosen(id);
    }
    let mut pressed = tool_panel::header::pressed(ui, cx.registry, definition, &out, photo, layout);
    if pressed.contains(&Pressed::Reset) {
        tool.reset(cx);
    }
    pressed.retain(|pressed| *pressed != Pressed::Reset);
    Drawn {
        pressed,
        changes,
        actions,
    }
}

/// Draws `tool`'s page with the one page drawer every tool's is drawn with
/// ([`tool_panel::page::page`]): its rows as its declaration lists them, each custom row by its
/// [`UtilityTool::body`]. Returns what the drawer's rows and the custom rows asked for.
pub fn rows<T: UtilityTool>(
    ui: &mut egui::Ui,
    tool: &mut T,
    cx: &mut Context<'_>,
) -> (Vec<Change>, Vec<T::Action>) {
    let (words, settings) = (cx.words, cx.settings);
    let utility = tool.definition();
    if let Some(spacing) = tool.spacing(ui) {
        ui.spacing_mut().item_spacing = spacing;
    }
    let page = Page {
        words,
        settings,
        utility,
        drawn: RefCell::new((tool, cx, Vec::new())),
    };
    let mut changes = Vec::new();
    tool_panel::page::page(ui, &page, 0, &mut changes);
    let (tool, _, actions) = page.drawn.into_inner();
    // A group the utility keeps the state of is opened or closed by it, never the shell.
    changes.retain(|change| match change {
        Change::Group { group, .. } => match tool.open(group) {
            Some(open) => {
                tool.set_open(group, !open);
                false
            }
            None => true,
        },
        _ => true,
    });
    (changes, actions)
}

/// Why a utility's row is disabled where `--conf` gives its setting for the run, in
/// `words`, as the Settings dialog says it of such a row (decision 43).
pub fn overridden(words: &Translator) -> String {
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("flag", apertrust_base::settings::CONF_FLAG);
    words.text_with("settings-overridden", Some(&args))
}

/// A utility's page as the one page drawer draws it (decision 93): its words, its
/// declaration, its collapsible groups open as the settings keep them, its settings as it
/// keeps them, and the utility, whose body draws its custom rows, with what they asked
/// for.
struct Page<'t, 'c, T: UtilityTool> {
    words: &'c Translator,
    settings: &'c Settings,
    utility: &'static UtilityDefinition,
    drawn: RefCell<(&'t mut T, &'t mut Context<'c>, Vec<T::Action>)>,
}

impl<T: UtilityTool> Page<'_, '_, T> {
    /// How many settings `rows` show now off their defaults, those inside them included:
    /// its setting rows' and its lines of fields', and its custom rows' as the utility counts
    /// them.
    fn count(&self, rows: &[Row]) -> usize {
        let mut set = 0;
        for row in rows {
            match row {
                Row::WhenSetting { setting, is, rows } => {
                    if tool_panel::page::follows_setting(self, setting, is) {
                        set += self.count(rows);
                    }
                }
                // A setting row's, or each field's of a line of fields.
                Row::Setting(_) | Row::Fields(_) => {
                    // A setting with no key yet is the utility's to give, never the
                    // person's to set.
                    for setting in row.setting_rows().filter(|setting| setting.key.is_some()) {
                        let shown = self.setting(setting).map(|(value, _)| value);
                        set += usize::from(shown.is_some_and(|value| value != setting.default()));
                    }
                }
                Row::Custom { widget, .. } => set += self.drawn.borrow().0.set_in(*widget),
                Row::Field(field) => {
                    let (tool, cx, _) = &*self.drawn.borrow();
                    set += usize::from(cx.mirror.is_some_and(|mirror| tool.holds(field, mirror)));
                }
                row => set += self.count(row.rows()),
            }
        }
        set
    }
}

impl<T: UtilityTool> Rows for Page<'_, '_, T> {
    fn words(&self) -> &Translator {
        self.words
    }

    fn definition(&self) -> &ToolDefinition {
        &self.utility.tool
    }

    /// As the utility keeps it where it does, else as the settings keep it, else open where
    /// its declaration says it opens at first.
    fn group_open(&self, group: &str) -> bool {
        if let Some(open) = self.drawn.borrow().0.open(group) {
            return open;
        }
        let groups = self.settings.edit.groups.get(self.utility.tool.id);
        let kept = groups.and_then(|groups| groups.get(group));
        kept.copied().unwrap_or(self.utility.opens(group))
    }

    fn settings(&self) -> &ToolSettings {
        &self.settings.tool_settings
    }

    fn set_in(&self, rows: &[Row]) -> usize {
        self.count(rows)
    }

    fn wheel(&self) -> parts::Wheel {
        self.drawn.borrow().0.wheel()
    }

    /// A custom row, by the utility's body, and a field, by its [`UtilityTool::field`];
    /// `UtilityDefinition::check` refuses every other row the page drawer leaves to a tool's
    /// kind, each of them one that edits.
    fn own(&self, ui: &mut egui::Ui, row: &Row, _changes: &mut Vec<Change>) {
        let (tool, cx, actions) = &mut *self.drawn.borrow_mut();
        match row {
            Row::Custom { widget, .. } => actions.extend(tool.body(*widget, ui, cx)),
            Row::Field(field) => actions.extend(tool.field(ui, field, cx)),
            _ => {}
        }
    }

    fn title(&self, id: &str, kind: GroupKind) -> String {
        self.words.text(&self.utility.title(id, kind))
    }

    /// Its declaration's (`UtilityDefinition::tips`).
    fn group_tip(&self, id: &str) -> Option<String> {
        let tips = self.utility.tips.iter();
        let (_, tip) = tips.into_iter().find(|(group, _)| *group == id)?;
        Some(self.words.text(tip))
    }

    fn hidden(&self, row: &Row) -> bool {
        self.drawn.borrow().0.hidden(row)
    }

    fn group_warning(&self, id: &str) -> Option<(String, Vec<MenuEntry>)> {
        let (tool, cx, _) = &*self.drawn.borrow();
        tool.group_warning(id, cx)
    }

    fn group_warned(&self, id: &str, chosen: &str) {
        let (tool, cx, _) = &mut *self.drawn.borrow_mut();
        tool.group_warned(id, chosen, cx);
    }

    fn group_later(&self, id: &str) -> Option<String> {
        self.drawn.borrow().0.group_later(id, self.words)
    }

    fn group_summary(&self, id: &str) -> Option<String> {
        self.drawn.borrow().0.group_summary(id, self.words)
    }

    /// A run of facts, by the utility's [`UtilityTool::facts`].
    fn facts(&self, ui: &mut egui::Ui, facts: &[&Fact], _changes: &mut Vec<Change>) {
        let (tool, cx, actions) = &mut *self.drawn.borrow_mut();
        actions.extend(tool.facts(ui, facts, cx));
    }

    /// A setting naming its key in full as the utility keeps it, live but where `--conf`
    /// gives it for the run, drawn disabled at that value as the Settings dialog draws such
    /// a row (decision 43), a change of it refused as it is routed too ([`route_settings`]);
    /// one with no key yet drawn disabled at the value the utility
    /// gives it, as the Import tool's Keep original file name, on; any other as a tool's.
    fn setting(&self, row: &SettingRow) -> Option<(ControlValue, bool)> {
        match row.key {
            None => match self.drawn.borrow().0.setting(row) {
                Some(value) => Some((value, false)),
                None => tool_panel::page::tool_setting(
                    &self.settings.tool_settings,
                    self.utility.tool.id,
                    row,
                ),
            },
            Some(key) => {
                let tool = &self.drawn.borrow().0;
                Some((tool.setting(row)?, !tool.given(key)))
            }
        }
    }

    fn disabled(&self, row: &SettingRow) -> Option<(Vec<usize>, String)> {
        self.drawn.borrow().0.disabled(row, self.words)
    }

    /// The utility's, but for a setting `--conf` gives for the run, which says so.
    fn tip(&self, row: &Row) -> Option<String> {
        let tool = &self.drawn.borrow().0;
        if let Row::Setting(SettingRow { key: Some(key), .. }) = row
            && tool.given(key)
        {
            return Some(overridden(self.words));
        }
        tool.tip(row, self.words)
    }

    fn note(&self, row: &Row) -> Option<Note> {
        self.drawn.borrow().0.note(row, self.words)
    }

    fn fixed(&self, row: &Row) {
        self.drawn.borrow_mut().0.fix(row, self.words);
    }
}

/// Draws the header of the utility `utility` alone, as `head` has it, for a section
/// whose header stays at its tab's top while its page scrolls under it, as History's
/// does: the caller draws the page apart while it is open, with [`rows`], its ⋯'s items
/// `registry`'s actions. Returns what it asked for, its own ↺ among it, for the caller to
/// carry out.
pub fn header(
    ui: &mut egui::Ui,
    registry: &actions::Registry,
    utility: &UtilityDefinition,
    head: Head,
    resettable: bool,
) -> Vec<Pressed> {
    let definition = &utility.tool;
    let words = translator(ui.ctx());
    let [title, reset, name] = titles(&words, definition);
    let about = about(&words, definition);
    let (photo, layout) = (head.photo, head.layout);
    let mut section =
        tool_panel::header::header(definition, &title, &reset, &name, resettable, about, head);
    if let Some(slot) = slot(utility) {
        section = section.slot(slot);
    }
    let out = section.show_header(ui);
    tool_panel::header::pressed(ui, Some(registry), definition, &out, photo, layout)
}

/// What starts `utility`'s header in place of the chevron (decision 115): its own icon,
/// named in its declaration, no button, a click on it the header's; none for a name the
/// design system lacks, which the tests refuse.
fn slot(utility: &UtilityDefinition) -> Option<parts::Slot<'static>> {
    crate::toolbar::named(utility.icon).map(parts::Slot::Icon)
}

/// Whether the utility `definition`'s ↺ can run in `state`: as its action in `registry`
/// can, History's Reset Edit; a utility's own always; none where it has none.
pub fn resettable(
    registry: &actions::Registry,
    definition: &ToolDefinition,
    state: &State,
) -> bool {
    match definition.reset {
        Reset::Action(id) => registry
            .named(id)
            .is_some_and(|action| action.enabled(state)),
        Reset::Own => true,
        Reset::Tool | Reset::None => false,
    }
}

/// What the utility `definition`'s header's tooltip says, where its words hold its
/// sentence: that it edits nothing, and what it measures. Collections, whose sentence is
/// still a design question, says nothing, as before.
fn about(words: &Translator, definition: &ToolDefinition) -> Option<parts::About> {
    let id = definition.id;
    (words.has(&messages::description(id))).then(|| tool_panel::header::about(words, id, None))
}

/// The utility `definition`'s title, its ↺'s name, and its presets button's name where it
/// has one, else empty.
fn titles(words: &Translator, definition: &ToolDefinition) -> [String; 3] {
    let title = words.text(&messages::utility_title(definition.id));
    let reset = tool_panel::header::reset_name(words, definition, &title);
    let name = if definition.presets {
        words.text(&messages::utility_presets(definition.id))
    } else {
        String::new()
    };
    [title, reset, name]
}

#[cfg(test)]
mod tests;
