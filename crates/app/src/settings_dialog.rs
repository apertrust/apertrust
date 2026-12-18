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

//! The Settings dialog's content (`docs/gui.md`, The Settings dialog), drawn from the
//! settings registry (decision 43), as darktable's preferences are, in a Mac settings
//! window's form: the pages a toolbar of tabs across the top, the chosen one marked, and
//! the chosen page's groups, each under its title, in the schema's order, a row per
//! setting the schema puts there. A row is the design system's [`SettingRow`]: its label
//! at the start and its control at the end, in the column, by its kind and the schema's
//! `control`:
//!
//! - a choice a [`Combo`], or [`Segmented`] where the schema says so;
//! - a boolean a [`Switch`], the whole row its target;
//! - a number a [`Slider`] where it has both ends, else a [`Number`] box, as it is where
//!   the schema asks one;
//! - a text a [`Text`] field, or a [`TextArea`] or a [`Folder`] where the schema says so,
//!   and a path pattern a [`Text`] in the mono face offering darktable's variables after
//!   `$(` ([`Text::variables`]); the accent the design system's swatches ([`accent`]);
//! - a list of a choice [`Chips`], in its type's order.
//!
//! - A row's help, where its words have one (`setting-<id>-help`), is its tooltip.
//! - A row off its default has the changed mark after its label, a button that resets it,
//!   its tooltip naming the default; a double-click on its label, Delete on it, or Reset in
//!   its right-click menu, puts the default back too.
//! - A row `--conf` sets for this run is dimmed, its tooltip saying so (decision 43), and
//!   so is one whose required boolean (the schema's `requires`) is off, as the cache's
//!   limit while it is unlimited, and Open Import, Toolbar labels and Show tab names while
//!   the Interface row says Touch (decision 94); none has a mark.
//! - A row whose `platforms` leave out the platform the dialog runs on, as the context's
//!   operating system says, is not drawn: the graphics API's off Windows.
//! - "· after a restart" follows the label of a setting that applies then.
//! - Processing's Hardware acceleration group draws the graphics card as a list of the
//!   adapters the chosen API finds, says what is wrong with a card on its row, and ends in
//!   the In use line, then, while a choice waits for a restart, the waiting line with
//!   Restart now ([`hardware`], decision 82).
//! - Every change is kept as it is committed, with no OK or Apply, and takes effect as its
//!   setting's `applies` says: it goes to the app as a
//!   [`Change`], which keeps it through the settings' keeper and shows it in the main
//!   window; the theme, the accent and the language are shown in this dialog's own window
//!   at once too.
//! - A setting the main window changes while the dialog is open, as View › Touch Mode
//!   does beside the Mac's modeless window, shows in its row at once, the app handing it
//!   over ([`Handed::Settings`]); the other rows stay as they are.
//! - A page that holds nothing yet is dimmed and cannot be chosen. The page last shown is
//!   kept, `settings_window.page`.
//! - Find a setting finds the rows whose label or help holds what it holds, case and
//!   accents aside: the pages with none are dimmed, still chosen, and the shown page draws
//!   only the rows that match (decision 154). It sits at the end of the window's
//!   frame strip, its title bar's row, where the host draws one (Windows and Linux, and
//!   inside the main window: [`Dialog::in_frame`]); where it does not, on the Mac, whose
//!   system title bar holds the title and the window's buttons, or where the field is
//!   taller than the strip, in Touch mode, at the toolbar's end, centred on its tabs.
//!   Ctrl+F (Cmd+F) gives it the focus, and Escape clears it while it holds anything: in
//!   it, which keeps the focus, or from a control that is not a field, a field being typed
//!   in keeping its own.
//! - The toolbar is one Tab stop, the chosen tab; ← and →, Home and End move between its
//!   tabs; Ctrl+Tab and Ctrl+Shift+Tab show the next and the previous page from anywhere in
//!   the window, skipping a page that holds nothing yet and wrapping at the ends. Tab then
//!   walks the rows, Help and Close, and at the strip's end, after the strip's close,
//!   Find a setting.
//! - The window is [`tallest`] high whatever the page, so it never resizes as the page
//!   changes, which would redraw it whole: a short page leaves room under its rows, a long
//!   one's rows scroll under the toolbar, which stays put. Its width is fixed.
//! - The footer, where the window has Close, on Windows and Linux, has Help at its start
//!   and Close at its end; the Mac's window, with no footer, has Help at the page's bottom
//!   start. Help opens the Apertrust Guide's page of the page shown (decision 97).
//! - Its title is the page's name on the Mac, as a settings window of panes has it, and
//!   Settings on Windows and Linux.
//!
//! It is a [`Dialog`] (decision 41), which the dialog host draws in a window of its own:
//! modeless on the Mac and modal on Windows and Linux.

use std::sync::atomic::{AtomicU64, Ordering};

use apertrust_base::settings::{
    Applies, CONF_FLAG, Choice as _, Control, Declared, Kind, Page, Platform,
};
use apertrust_export::variables;
use apertrust_ui::components::settings::{
    Chips, Combo, Folder, Note, Number, PageTab, PageTabs, RowGlyph, Search, Segmented, SettingRow,
    Slider, Switch, Text, TextArea,
};
use apertrust_ui::components::{ColourLabel, HelpButton, Variable, group_label_text};
use apertrust_ui::popup;
use apertrust_ui::{Builtin, Icon, Locale, Mode, Theme, Translator, theme, tr, translator};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{
    self, Key, Modifiers, Rect, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2,
    vec2,
};
use toml::Value;

use apertrust_engine::gpu::Backend;
use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};

use crate::dialog_host::{Asks, Dialog, Form, Handed, KeptWindow, Keys, Look, Output};
use crate::hardware::{self, Hardware};
use crate::palette::Palette;
use crate::settings::registry::{
    ACCENT, IMPORT_WINDOW, INTERFACE_MODE, TOOLBAR_LABELS, TOOLS_PANEL_TAB_NAMES,
};
use crate::settings::{self, Keeper, Position};
use crate::{help, storage, task};

/// The dialog's width, in points, as its design has it, fixed.
pub const WIDTH: f32 = 900.0;
/// The tallest the dialog is, in points, where the screen leaves room ([`tallest`]).
const TALLEST: f32 = 640.0;
/// What the screen leaves out of the dialog's height: the system's bars and the window's
/// frame.
const SCREEN_MARGIN: f32 = 100.0;
/// The room between one group's last row and the next group's title, the artboard's.
const GROUP_GAP: f32 = 14.0;
/// How wide Find a setting is.
const FIND_WIDTH: f32 = 180.0;
/// Find a setting's id, as Ctrl+F (Cmd+F) gives it the focus.
const FIND: &str = "settings find";

/// How many times the dialog has been opened in this run: each opening's number keys what
/// its controls keep only while it is open, so a dialog opened again starts with none of it,
/// though it is drawn in the main window's context, as inside the main window in Touch mode.
static OPENINGS: AtomicU64 = AtomicU64::new(0);

/// One setting's row, as the dialog shows it: what the registry declares of it, its value
/// and its default as `settings.toml` keeps them, and whether `--conf` sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub page: Page,
    pub group: &'static str,
    pub kind: Kind,
    pub applies: Applies,
    /// A choice's options' ids, in its type's order.
    pub options: Vec<&'static str>,
    pub value: Option<Value>,
    pub default: Option<Value>,
    /// Whether its default is one the app works out, as the language's from the system's.
    pub computed: bool,
    pub overridden: bool,
    /// The boolean setting whose row must be on for this one to be enabled.
    pub requires: Option<&'static str>,
    /// The platforms it is drawn on; None for every one.
    pub platforms: Option<&'static [Platform]>,
    /// The control the schema names in place of its kind's own.
    pub control: Option<Control>,
}

impl Row {
    /// `setting`'s row as `keeper` holds it, or none for a setting on no page.
    fn of(setting: &'static dyn Declared, keeper: &Keeper) -> Option<Row> {
        let (page, group) = setting.page()?;
        Some(Row {
            id: setting.id(),
            page,
            group,
            kind: *setting.kind(),
            applies: setting.applies(),
            options: setting.options(),
            value: keeper.value(setting),
            default: setting.default_value(),
            computed: setting.default_is_computed(),
            overridden: keeper.overridden(setting),
            requires: setting.requires(),
            platforms: setting.platforms(),
            control: setting.control(),
        })
    }

    /// Whether the dialog draws it on `os`: on every platform, or on one its `platforms`
    /// name. None of them is any other system's.
    pub fn drawn_on(&self, os: OperatingSystem) -> bool {
        let platform = match os {
            OperatingSystem::Windows => Some(Platform::Windows),
            OperatingSystem::Mac => Some(Platform::Mac),
            OperatingSystem::Nix => Some(Platform::Linux),
            OperatingSystem::Android => Some(Platform::Android),
            _ => None,
        };
        self.platforms
            .is_none_or(|platforms| platform.is_some_and(|p| platforms.contains(&p)))
    }

    /// Whether it is off its default, which the changed mark says.
    pub fn changed(&self) -> bool {
        self.value != self.default
    }

    /// The id as its words' ids write it: dots and underscores as hyphens.
    fn words(&self) -> String {
        self.id.replace(['.', '_'], "-")
    }
}

/// What the dialog shows: every row of every page, the page shown, and whether it ends in a
/// Close button.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub rows: Vec<Row>,
    /// The page whose section is in view, the tab shown chosen; where a tab or the keys
    /// choose one, the list scrolls to its section.
    pub page: Page,
    /// The section the list is to scroll to, from a tab or the page last shown.
    scroll_to: Option<Page>,
    /// Where the list was scrolled to last frame, and how many frames it has been scrolling
    /// to `scroll_to`, so the tab chosen is not taken from the sections it passes.
    scrolled: f32,
    settling: u8,
    /// What Find a setting held last frame: the list goes back to the chosen page's section
    /// as it changes, since the sections it holds change.
    found: String,
    /// The page the list was last arranged for: `page` set to another is scrolled to.
    at: Page,
    /// Whether Processing's section was in view, and whether its tab was chosen, last frame.
    on_processing: (bool, bool),
    /// Whether it ends in a Close button: in the modal window of Windows and Linux, not in
    /// the Mac's window, which its own close button and Cmd+W close, as Apple's Settings
    /// windows have it.
    pub close_button: bool,
    /// Storage's hand-built part, as the app last handed it.
    storage: storage::View,
    /// The kinds whose Clear was pressed since the app last handed the view, disabled
    /// meanwhile, so a second press never asks again.
    pressed: Vec<apertrust_base::cache::Kind>,
    /// Whether Storage asked for the sizes since it was last shown.
    sizes_asked: bool,
    /// Whether its window had the focus at the last frame, so Storage asks for the sizes
    /// again as it comes back.
    focused: bool,
    /// Processing's Hardware acceleration group: the adapters listed, and the one in use.
    hardware: Hardware,
    /// What Find a setting holds.
    query: String,
    /// Why its Help cannot run, translated, where it cannot (decision 97).
    help_why_not: Option<String>,
    /// Which opening of the dialog this is ([`OPENINGS`]): what its controls keep only
    /// while it is open is kept under it, as a hex typed in the accent's field and left.
    opened: u64,
    /// The palette its own window shows, as settings chose it when it opened, made again
    /// from the theme as written as its Theme or Accent colour row changes, the background
    /// kept.
    palette: Palette,
}

/// What the user changed in the dialog: a setting set to a value, as `settings.toml` keeps
/// it, or reset to its default, by its id. The app keeps it with the rest of settings and
/// shows it in the main window; the dialog has applied the theme and the language to its
/// own window already.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Set(&'static str, Value),
    Reset(&'static str),
}

impl Change {
    /// The setting's id, and the value it is set to; none for a reset.
    pub fn parts(&self) -> (&'static str, Option<&Value>) {
        match self {
            Change::Set(id, value) => (id, Some(value)),
            Change::Reset(id) => (id, None),
        }
    }
}

/// What one frame of the dialog asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// What the user changed, in order: a row's change, and a graphics card an API change
    /// left out going back to Automatic with it.
    pub changes: Vec<Change>,
    /// What Storage asked, after the change.
    pub storage: Vec<storage::Asked>,
    /// Restart now was pressed, for the app to run its `restart` action.
    pub restart: bool,
    /// Its Close button was pressed.
    pub close: bool,
    /// Its Help was pressed: the Apertrust Guide's page of the page shown.
    pub help: bool,
}

/// Settings in the dialog host: Apple's Settings window on the Mac, modeless, kept where it
/// was left, with no Close button and Escape doing nothing, its own close button and Close
/// Window (Cmd+W, the menu's) closing it; elsewhere a modal window with a Close button,
/// which Escape closes too (decision 41).
impl Dialog for Settings {
    fn id(&self) -> &'static str {
        "settings"
    }

    /// The page's name on the Mac, whose settings windows name their pane; Settings
    /// elsewhere.
    fn title(&self, ctx: &egui::Context) -> String {
        if ctx.os() == OperatingSystem::Mac {
            tr(ctx, &format!("settings-page-{}", self.page.id()))
        } else {
            tr(ctx, "action-settings")
        }
    }

    fn form(&self, os: OperatingSystem) -> Form {
        if os == OperatingSystem::Mac {
            Form::Modeless
        } else {
            Form::Modal
        }
    }

    /// The panel's colour to its edges: the toolbar and the rows draw their own margins.
    fn look(&self, t: &Theme) -> Look {
        Look {
            background: t.colors.panel,
            margin: 0.0,
        }
    }

    /// The header's: the frame strip and the toolbar one band, a shade darker than the page.
    fn title_bar(&self, t: &Theme) -> Option<egui::Color32> {
        Some(t.colors.dialog_header)
    }

    fn keys(&self, os: OperatingSystem) -> Keys {
        Keys {
            escape: os != OperatingSystem::Mac,
            ..Keys::default()
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) -> Asks {
        // Escape clears Find a setting first, while it holds anything; empty, Find a
        // setting keeps none, though it had the keyboard, so the host's Escape closes.
        let open = self.menu_open(ui.ctx()) || !self.query.is_empty();
        let finding = ui.memory(|m| m.had_focus_last_frame(Search::id_of(FIND)));
        // Escape held to clear what is found repeats, and a repeat is no press of its own:
        // it closes nothing, though Find a setting is empty by then, or egui has taken the
        // focus from it. A fresh press alone closes the dialog.
        let repeat = ui.input(|i| {
            let escape = |repeated| {
                i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key { key: Key::Escape, pressed: true, repeat, .. }
                            if *repeat == repeated
                    )
                })
            };
            escape(true) && !escape(false)
        });
        let gives_escape = finding && self.query.is_empty();
        let asked = self.frame(ui);
        let change = asked.changes.into_iter().map(Output::Settings);
        let storage = asked.storage.into_iter().map(Output::Storage);
        let restart = asked.restart.then_some(Output::Restart);
        let page = help::Place::Settings(self.page).topic();
        let help = asked.help.then_some(Output::Help(page));
        Asks {
            outputs: change.chain(storage).chain(restart).chain(help).collect(),
            close: asked.close,
            keeps_escape: open || repeat,
            gives_escape,
        }
    }

    /// Find a setting, at the strip's end, where the strip has the room for the field.
    fn in_frame(&mut self, ui: &mut egui::Ui, room: Rect) -> f32 {
        let t = theme(ui.ctx());
        if !find_in_frame(ui.ctx(), &t) {
            return 0.0;
        }
        let gap = t.spacing.l;
        let field = Rect::from_center_size(
            pos2(room.right() - gap - FIND_WIDTH / 2.0, room.center().y),
            vec2(FIND_WIDTH, t.sizes.setting_control),
        );
        self.find(ui, field);
        FIND_WIDTH + gap
    }

    fn placed(&self, at: Position) -> Option<Output> {
        Some(Output::Placed {
            dialog: KeptWindow::Settings,
            at,
        })
    }

    /// Takes Storage's view where it shows another, its Hardware acceleration group again
    /// ([`Settings::set_hardware`]), and what the main window changed of its rows
    /// ([`Settings::set_values`]); what is a task window's, nothing.
    fn hand(&mut self, handed: Handed) -> bool {
        match handed {
            Handed::Storage(view) if self.storage != view => {
                self.set_storage(view);
                true
            }
            Handed::Hardware { running, changes } => self.set_hardware(running, &changes),
            Handed::Settings(changes) => self.set_values(&changes),
            Handed::Storage(_)
            | Handed::Library(_)
            | Handed::Folder(_)
            | Handed::PresetNotSaved(_)
            | Handed::Workspace { .. }
            | Handed::WorkspaceNotDone { .. }
            | Handed::WorkspaceImported { .. } => false,
        }
    }
}

impl Settings {
    /// The dialog over the settings `keeper` holds, on the page it last showed, or General
    /// where that page holds nothing yet.
    pub fn new(keeper: &Keeper, close_button: bool) -> Settings {
        let rows: Vec<Row> = settings::shown()
            .into_iter()
            .filter_map(|setting| Row::of(setting, keeper))
            .collect();
        let mut dialog = Settings {
            rows,
            page: Page::General,
            scroll_to: None,
            scrolled: 0.0,
            settling: 0,
            found: String::new(),
            at: Page::General,
            on_processing: (false, false),
            close_button,
            storage: storage::View::default(),
            pressed: Vec::new(),
            sizes_asked: false,
            focused: true,
            hardware: Hardware::default(),
            query: String::new(),
            help_why_not: None,
            palette: keeper.palette(),
            opened: OPENINGS.fetch_add(1, Ordering::Relaxed),
        };
        let kept = keeper.page();
        if dialog.holds(kept, OperatingSystem::from_target_os()) {
            dialog.page = kept;
        }
        dialog
    }

    /// The dialog with its Help drawn disabled, saying `why` it cannot run, translated,
    /// where it cannot; it runs by default.
    pub fn with_help_unavailable(mut self, why: Option<String>) -> Settings {
        self.help_why_not = why;
        self
    }

    /// The dialog with Storage's hand-built part showing `view`.
    pub fn with_storage(mut self, view: storage::View) -> Settings {
        self.set_storage(view);
        self
    }

    /// The dialog with the Hardware acceleration group handed `running`: the adapter in
    /// use, and how to list the others.
    pub fn with_hardware(mut self, running: hardware::Running) -> Settings {
        self.hardware = Hardware::new(running);
        self
    }

    /// Hands the Hardware acceleration group `running` again, as the app changed it, and
    /// takes in `changes` the app made to the settings meanwhile, as Keep's, but for a row
    /// `--conf` sets, whose value the store refuses to change: whether it changed anything,
    /// so its window is drawn again.
    pub fn set_hardware(&mut self, running: hardware::Running, changes: &[Change]) -> bool {
        let mut changed = self.set_values(changes);
        if self.hardware.running() != &running {
            self.hardware.set_running(running);
            changed = true;
        }
        changed
    }

    /// Takes in `changes` the app made to the settings outside the dialog, its rows showing
    /// them, but for a row `--conf` sets, whose value the store refuses to change: whether
    /// it changed anything, so its window is drawn again. Only their rows change: a value
    /// typed in another row and not yet committed stays as it is.
    pub fn set_values(&mut self, changes: &[Change]) -> bool {
        let mut changed = false;
        for change in changes {
            let (id, value) = change.parts();
            let row = self.rows.iter_mut().find(|row| row.id == id);
            if let Some(row) = row.filter(|row| !row.overridden) {
                let value = value.cloned().or_else(|| row.default.clone());
                changed |= row.value != value;
                row.value = value;
            }
        }
        changed
    }

    /// What Storage's hand-built part shows.
    #[cfg(test)]
    pub fn storage(&self) -> &storage::View {
        &self.storage
    }

    /// Storage's hand-built part showing `view`, as the app hands it after a press: a
    /// Clear pressed since is the view's to disable now.
    pub fn set_storage(&mut self, view: storage::View) {
        self.storage = view;
        self.pressed.clear();
    }

    /// Whether `page` holds a row drawn on `os`, so it can be chosen.
    pub fn holds(&self, page: Page, os: OperatingSystem) -> bool {
        self.rows
            .iter()
            .any(|row| row.page == page && row.drawn_on(os))
    }

    /// The row of the setting `id`.
    #[cfg(test)]
    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.id == id)
    }

    /// Why `row` cannot be changed now, in `words`, or none where it can: `--conf` sets
    /// it, Open Import in Touch mode, which always opens Import inside the main window
    /// (decision 114), Toolbar labels and Show tab names in Touch mode, which always shows
    /// the names (decision 94; [`names_touch`]), or the row it requires is off.
    fn disabled(&self, row: &Row, words: &Translator) -> Option<String> {
        let mut args = apertrust_ui::i18n::Args::new();
        if row.overridden {
            args.set("flag", CONF_FLAG);
            return Some(words.text_with("settings-overridden", Some(&args)));
        }
        let mode = Mode::from_id(self.text(INTERFACE_MODE.id));
        if row.id == IMPORT_WINDOW.id && mode.is_some_and(task::always_inside) {
            return Some(words.text("setting-import-window-touch"));
        }
        if let Some(why) = names_touch(row.id)
            && mode.is_some_and(Mode::names_always_shown)
        {
            return Some(words.text(why));
        }
        let required = row.requires?;
        let other = self.rows.iter().find(|other| other.id == required);
        if other.and_then(|other| other.value.as_ref()?.as_bool()) == Some(true) {
            return None;
        }
        let label = other
            .map(|other| label_of(words, other))
            .unwrap_or_default();
        args.set("setting", label.as_str());
        Some(words.text_with("settings-requires", Some(&args)))
    }

    /// The text the row of the setting `id` holds, empty where it holds none.
    fn text(&self, id: &str) -> &str {
        let row = self.rows.iter().find(|row| row.id == id);
        row.and_then(|row| row.value.as_ref()?.as_str())
            .unwrap_or("")
    }

    /// The graphics API the card's list is for: the API row's, where this build has it,
    /// else Automatic, as the engine takes it.
    fn backend(&self) -> Backend {
        let backend = Backend::from_id(self.text(ENGINE_BACKEND.id));
        backend
            .filter(|backend| self.hardware.built(*backend))
            .unwrap_or_default()
    }

    /// The Hardware acceleration group's parts this frame, on Processing.
    fn hardware_frame(&mut self, ctx: &egui::Context) -> Option<hardware::Frame> {
        // Never listed on Android, whose one card and API have no rows, and where the helper
        // that lists them cannot run (decision 122).
        if !self.holds(Page::Processing, ctx.os()) || ctx.os() == OperatingSystem::Android {
            return None;
        }
        let (stored, backend) = (self.text(ENGINE_ADAPTER.id).to_owned(), self.backend());
        let words = translator(ctx);
        Some(self.hardware.frame(ctx, &words, &stored, backend))
    }

    /// Whether a row's right-click menu is open, which Escape closes first.
    fn menu_open(&self, ctx: &egui::Context) -> bool {
        self.rows
            .iter()
            .any(|row| SettingRow::menu_open(ctx, row.id))
    }

    /// Shows `page`, chosen in the list, keeping it in `changes`.
    fn show_page(&mut self, page: Page, changes: &mut Vec<Change>) {
        self.page = page;
        self.scroll_to = Some(page);
        self.hardware.left();
        changes.push(remember(page));
    }

    /// Draws the dialog in `ui`: the toolbar of pages, with Find a setting at its end where
    /// the window's frame strip has none for it, the page's groups each under its title,
    /// and Help, with Close where it has one.
    fn frame(&mut self, ui: &mut Ui) -> Asked {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let mut asked = Asked::default();
        // A row's open menu is drawn, and takes the pointer, before its answer is read.
        if self.menu_open(&ctx) {
            popup::show(&ctx);
        }
        // Ctrl+F (Cmd+F) finds a setting; Escape clears what is being found from a control
        // that is no field. Find a setting clears itself and keeps the focus, and a field
        // being typed in keeps its own Escape (`dialog_host::typing`). Find a setting empty
        // keeps none: the host closes by its own binding (`Asks::gives_escape`).
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            // A list or menu left open would take the letters typed next, so it closes,
            // giving no focus back: Find a setting takes it.
            popup::dismiss_all(&ctx);
            ctx.memory_mut(|m| m.request_focus(Search::id_of(FIND)));
        }
        let typing = crate::dialog_host::typing(&ctx);
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if escape && !self.query.is_empty() && !typing {
            self.query.clear();
        }
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let top = ui.cursor().min.y;
        // A page chosen shows at once, but while a field is typed in: the page shown is
        // drawn once more then, so the field the choice took the focus from commits what it
        // holds, and the new page shows from the next frame. Every route takes the focus
        // from the field here, a screen reader's click too, which moves none.
        let keyed = self.cycled(&ctx);
        let chosen = self.toolbar(ui, &t).or(keyed);
        let after = self.navigate(&ctx, chosen, typing, &mut asked.changes);
        // The page's own parts, once the page shown this frame is known.
        let gpu = self.hardware_frame(&ctx);
        // The rows take the tallest the window may be less what the frame strip, the toolbar
        // and the footer take, on every page, and scroll under the toolbar past it.
        let room = height(&ctx) - (ui.cursor().min.y - top) - self.bottom(&ctx, &t);
        let room = room.max(t.sizes.row);
        let os = ctx.os();
        let filtering = self.filtering();
        let words = translator(&ctx);
        let pages: Vec<Page> = Page::ALL
            .into_iter()
            .filter(|page| self.holds(*page, os) && (!filtering || self.finds(*page, &words, os)))
            .collect();
        if self.found != self.query {
            self.found.clone_from(&self.query);
            self.scroll_to = Some(self.page);
        }
        if self.page != self.at {
            self.scroll_to = Some(self.page);
        }
        let scroll_to = self.scroll_to;
        let mut tops: Vec<(Page, f32)> = Vec::new();
        let mut matching = 0;
        let mut spans: Vec<(Page, std::ops::RangeInclusive<f32>)> = Vec::new();
        let (in_view, offset, view) = apertrust_ui::components::quiet_scroll(
            ui,
            ScrollArea::vertical()
                .id_salt("settings list")
                .min_scrolled_height(room)
                .max_height(room)
                .auto_shrink([false, false]),
            |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(
                        t.spacing.xxl as i8,
                        t.spacing.l as i8,
                    ))
                    .show(ui, |ui| {
                        let content = ui.available_width();
                        for (n, page) in pages.iter().enumerate() {
                            if n > 0 {
                                page_break(ui, &t, content);
                            }
                            let top = ui.cursor().min;
                            tops.push((*page, top.y));
                            if scroll_to == Some(*page) {
                                let at = Rect::from_min_size(top, vec2(1.0, 1.0));
                                // A jump, not a glide: a tab goes where it says at once.
                                let jump = egui::style::ScrollAnimation::none();
                                ui.scroll_to_rect_animation(at, Some(egui::Align::TOP), jump);
                            }
                            let name = tr(&ctx, &format!("settings-page-{}", page.id()));
                            page_title(ui, &t, &name, content);
                            ui.add_space(t.spacing.m);
                            let shown = self.page_rows(
                                ui,
                                &t,
                                gpu.as_ref().filter(|_| *page == Page::Processing),
                                *page,
                            );
                            spans.push((*page, top.y..=ui.cursor().min.y));
                            matching += shown.matching;
                            asked.restart |= shown.restart;
                            asked.changes.extend(shown.changes);
                            if let Some(storage::Asked::Clear(kind)) = &shown.storage {
                                self.pressed.push(*kind);
                            }
                            asked.storage.extend(shown.storage);
                        }
                        if filtering {
                            announce_matches(ui, &words, matching);
                        }
                    });
                // The section at the top of the view, or the last once the end is in view.
                let (view, end) = (ui.clip_rect(), ui.min_rect().bottom());
                let offset = view.top() - ui.min_rect().top();
                let page = if end <= view.bottom() + 1.0 {
                    tops.last().map(|(page, _)| *page)
                } else {
                    (tops.iter().rev())
                        .find(|(_, top)| *top <= view.top() + 4.0)
                        .map(|(page, _)| *page)
                };
                (page, offset, view.y_range())
            },
        );
        self.follow(&ctx, scroll_to, offset, in_view, &mut asked.changes);
        let visible = |page| {
            (spans.iter())
                .any(|(at, span)| *at == page && *span.start() < view.max && *span.end() > view.min)
        };
        self.arranged(visible(Page::Processing));
        if let Some(page) = after {
            self.show_page(page, &mut asked.changes);
            ctx.request_repaint();
        }
        // A card `--conf` holds for this run is never the API change's to reset.
        let held = self
            .rows
            .iter()
            .any(|row| row.id == ENGINE_ADAPTER.id && row.overridden);
        for change in &asked.changes {
            match change.parts().0 {
                id if id == ENGINE_BACKEND.id && !held => {
                    let stored = self.text(ENGINE_ADAPTER.id).to_owned();
                    self.hardware.api_changed(self.backend(), &stored);
                }
                id if id == ENGINE_ADAPTER.id => self.hardware.card_changed(),
                _ => {}
            }
            self.take(change, &ctx);
        }
        // A card the person's API change left out goes back to Automatic once the new
        // API's listing is in: in this frame too, beside the API's change, where it is.
        if !held
            && self
                .hardware
                .settle(&ctx, &translator(&ctx), self.backend())
        {
            let reset = Change::Reset(ENGINE_ADAPTER.id);
            self.take(&reset, &ctx);
            asked.changes.push(reset);
        }
        asked
            .storage
            .extend(self.sizes_asked(&ctx, visible(Page::Storage)));
        (asked.help, asked.close) = self.help_and_close(ui, &t);
        asked
    }

    /// The tab chosen follows the section in view (`in_view`) as the list is scrolled to
    /// `offset`, but not while it scrolls to one a tab chose (`scroll_to`), which stays
    /// chosen where the list cannot reach it (a short last section, or none while Find a
    /// setting holds something).
    fn follow(
        &mut self,
        ctx: &egui::Context,
        scroll_to: Option<Page>,
        offset: f32,
        in_view: Option<Page>,
        changes: &mut Vec<Change>,
    ) {
        // A tenth of a point is a scroll: a slow drag or a coast's tail moves less than half
        // a point a frame, and may stop just past a section's edge.
        let moved = (offset - std::mem::replace(&mut self.scrolled, offset)).abs() > 0.1;
        if let Some(target) = scroll_to {
            self.settling = self.settling.saturating_add(1);
            if !moved && self.settling >= 2 {
                (self.scroll_to, self.settling, self.page) = (None, 0, target);
            } else {
                ctx.request_repaint();
            }
        } else if moved && let Some(page) = in_view.filter(|page| *page != self.page) {
            // Kept as a tab's choice is, so that the window opens on it again.
            self.page = page;
            changes.push(remember(page));
        }
    }

    /// The list is arranged for the page now chosen. What an API change said goes as the
    /// list scrolls away from Processing (`shown`: its section in view), a search takes it
    /// from the list, or another tab is chosen, however it was.
    fn arranged(&mut self, shown: bool) {
        let chosen = self.page == Page::Processing;
        let (was_shown, was_chosen) = std::mem::replace(&mut self.on_processing, (shown, chosen));
        if (was_shown && !shown) || (was_chosen && !chosen) {
            self.hardware.left();
        }
        self.at = self.page;
    }

    /// Storage's ask for the sizes, while any of its section is in view (`shown`), as the
    /// list scrolls to it or Find a setting leaves it alone on the page: each time it comes
    /// into view, and as its window comes back to the front.
    fn sizes_asked(&mut self, ctx: &egui::Context, shown: bool) -> Option<storage::Asked> {
        let focused = ctx.input(|i| i.focused);
        let was = std::mem::replace(&mut self.focused, focused);
        let back = focused && !was;
        if !shown {
            self.sizes_asked = false;
            return None;
        }
        (!std::mem::replace(&mut self.sizes_asked, true) || back).then_some(storage::Asked::Sizes)
    }

    /// Makes `page` the page shown, or, while a field is typed in (`typing`), takes the
    /// focus from the field and hands `page` back, for the frame's end. Returns the choice
    /// deferred, if any.
    fn navigate(
        &mut self,
        ctx: &egui::Context,
        page: Option<Page>,
        typing: bool,
        changes: &mut Vec<Change>,
    ) -> Option<Page> {
        let page = page?;
        if !typing {
            self.show_page(page, changes);
            return None;
        }
        ctx.memory_mut(|m| {
            let tab = |id| Page::ALL.into_iter().any(|page| page_id(page) == id);
            if let Some(field) = m.focused().filter(|id| !tab(*id)) {
                m.surrender_focus(field);
            }
        });
        Some(page)
    }

    /// The page Ctrl+Tab or Ctrl+Shift+Tab asks for, if either was pressed: the next one
    /// after the page shown, or before it, that holds something, wrapping at the ends.
    /// The key is taken from wherever the focus is.
    fn cycled(&self, ctx: &egui::Context) -> Option<Page> {
        let press = |modifiers| ctx.input_mut(|i| i.consume_key(modifiers, Key::Tab));
        // Shift's first: a pattern without it takes a press with it too.
        let by = if press(Modifiers::CTRL | Modifiers::SHIFT) {
            -1
        } else if press(Modifiers::CTRL) {
            1
        } else {
            return None;
        };
        self.cycle(by, ctx.os())
    }

    /// The page `by` 1 after the page shown, or −1 before it, that can be chosen on `os`,
    /// wrapping at the ends; none where no other can.
    fn cycle(&self, by: isize, os: OperatingSystem) -> Option<Page> {
        let at = Page::ALL.iter().position(|page| *page == self.page)? as isize;
        let count = Page::ALL.len() as isize;
        (1..count)
            .map(|step| Page::ALL[(at + by * step).rem_euclid(count) as usize])
            .find(|page| self.holds(*page, os))
    }

    /// The room under the toolbar and the tabs the footer, or the Mac's Help, takes: what
    /// it took last frame, or what it takes at its smallest before it has been drawn.
    fn bottom(&self, ctx: &egui::Context, t: &Theme) -> f32 {
        let high = t.sizes.target_of(t.sizes.control) + 2.0 * t.spacing.l;
        ctx.data(|d| d.get_temp(bottom_id()))
            .unwrap_or(high + t.shape.hairline)
    }

    /// Help and Close: the footer, where the window has Close, on Windows and Linux, a
    /// hairline above it, Help at its start and Close at its end; with no footer, on the
    /// Mac, Help alone at the page's bottom start. Help is drawn after the page's rows
    /// either way, so Tab reaches it after them, and Close after it in the footer. Returns
    /// whether Help was pressed, and whether Close was.
    fn help_and_close(&self, ui: &mut Ui, t: &Theme) -> (bool, bool) {
        let from = ui.cursor().min.y;
        let help = HelpButton::new(self.help_why_not.as_deref());
        let close = tr(ui.ctx(), "settings-close");
        if self.close_button {
            hairline(ui, t, WIDTH);
        }
        let pressed = egui::Frame::NONE
            .inner_margin(egui::Margin::same(t.spacing.l as i8))
            .show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * t.spacing.l);
                ui.horizontal(|ui| {
                    // The row starts a target high, so Help and Close centre on one line.
                    ui.spacing_mut().interact_size.y = t.sizes.target_of(t.sizes.control);
                    let help = help.show(ui);
                    let close =
                        self.close_button && crate::dialog_host::buttons(ui, &[&close]).is_some();
                    (help, close)
                })
                .inner
            })
            .inner;
        // What it took is what the rows leave it, next frame.
        let took = ui.cursor().min.y - from;
        let id = bottom_id();
        if ui.data(|d| d.get_temp::<f32>(id)) != Some(took) {
            ui.data_mut(|d| d.insert_temp(id, took));
            ui.request_repaint();
        }
        pressed
    }

    /// Takes in `change`: its row shows it, and a theme, an accent, a language or the
    /// interface's mode shows in this dialog's own window at once, the theme and the accent
    /// through the palette, made again from the theme as written.
    fn take(&mut self, change: &Change, ctx: &egui::Context) {
        let (id, value) = change.parts();
        let Some(row) = self.rows.iter_mut().find(|row| row.id == id) else {
            return;
        };
        row.value = value.cloned().or_else(|| row.default.clone());
        let chosen = row.value.as_ref().and_then(Value::as_str);
        if id == settings::registry::THEME.id
            && let Some(theme) = chosen.and_then(Builtin::from_id)
        {
            self.palette.theme = theme;
            apertrust_ui::set_theme(ctx, self.palette.theme());
        }
        if id == ACCENT.id {
            self.palette.accent = chosen.and_then(apertrust_ui::theme::read_rgb);
            apertrust_ui::set_theme(ctx, self.palette.theme());
        }
        if id == settings::registry::LOCALE.id
            && let Some(locale) = chosen.and_then(Locale::from_id)
        {
            apertrust_ui::set_locale(ctx, locale);
        }
        if id == settings::registry::INTERFACE_MODE.id
            && let Some(mode) = chosen.and_then(apertrust_ui::Mode::from_id)
        {
            apertrust_ui::set_mode(ctx, mode);
        }
    }

    /// The toolbar, on the header's colour with no line under it: each page a tab, its icon
    /// above its name, Find a setting at its end where the window's frame strip has none for
    /// it ([`find_in_frame`]). The shown one's is in the accent on a plate; those that hold
    /// nothing yet are dimmed, saying they come later, and never chosen. While Find a
    /// setting holds something, the pages with no row that matches it are dimmed too, but
    /// chosen still. A click, or ← and →, Home and End while a tab has the focus, chooses
    /// one. Returns the page chosen.
    fn toolbar(&mut self, ui: &mut Ui, t: &Theme) -> Option<Page> {
        let ctx = ui.ctx().clone();
        let os = ctx.os();
        let words = translator(&ctx);
        let names: Vec<String> = Page::ALL
            .into_iter()
            .map(|page| tr(&ctx, &format!("settings-page-{}", page.id())))
            .collect();
        let searching = !self.query.trim().is_empty();
        let tabs: Vec<PageTab> = Page::ALL
            .into_iter()
            .zip(&names)
            .map(|(page, name)| PageTab {
                id: page_id(page),
                name,
                icon: page_icon(page),
                enabled: self.holds(page, os),
                dimmed: searching && !self.finds(page, &words, os),
            })
            .collect();
        let at = Page::ALL.iter().position(|page| *page == self.page);
        let pages = tr(&ctx, "settings-pages");
        let later = tr(&ctx, "settings-page-later");
        // The tabs' plates clear of the page by the header's own room under them.
        let side = egui::Margin {
            left: t.spacing.m as i8,
            right: t.spacing.m as i8,
            top: 0,
            bottom: t.spacing.m as i8,
        };
        let in_row = !find_in_frame(&ctx, t);
        let end = if in_row {
            FIND_WIDTH + t.spacing.l - t.spacing.m + t.spacing.s
        } else {
            0.0
        };
        let top = ui.cursor().min;
        let fill = ui.painter().add(egui::Shape::Noop);
        let bar = egui::Frame::NONE.inner_margin(side).show(ui, |ui| {
            PageTabs::new(&pages, &tabs, at.unwrap_or_default(), &later)
                .keep_end(end)
                .show(ui)
        });
        if in_row {
            // Centred on the tabs, above the room under their plates.
            let row = bar.response.rect;
            let middle = (row.top() + row.bottom() - t.spacing.m) / 2.0;
            let field = Rect::from_center_size(
                pos2(row.right() - t.spacing.l - FIND_WIDTH / 2.0, middle),
                vec2(FIND_WIDTH, t.sizes.setting_control),
            );
            self.find(ui, field);
        }
        // The header's colour under it, the frame strip's above it, with no line under it.
        let band = Rect::from_min_max(top, pos2(top.x + WIDTH, bar.response.rect.bottom()));
        ui.painter().set(
            fill,
            egui::Shape::rect_filled(band, 0.0, t.colors.dialog_header),
        );
        bar.inner.map(|i| Page::ALL[i])
    }

    /// Find a setting, in `field`: what is typed is what the pages and rows follow, from
    /// the next frame where the field is drawn after them, in the frame strip or at the
    /// toolbar's end.
    fn find(&mut self, ui: &mut Ui, field: Rect) {
        let name = tr(ui.ctx(), "settings-find");
        let mut inside = ui.new_child(UiBuilder::new().max_rect(field));
        if let Some(typed) = Search::new(FIND, &name, &self.query).show(&mut inside) {
            self.query = typed;
            ui.request_repaint();
        }
    }

    /// Whether `text` holds what Find a setting holds, case and accents aside.
    fn has_query(&self, text: &str) -> bool {
        let wanted = apertrust_ui::i18n::fold(self.query.trim());
        !wanted.is_empty() && apertrust_ui::i18n::fold(text).contains(&wanted)
    }

    /// Whether `row` matches what Find a setting holds: its label or its help, in `words`,
    /// holds it, case and accents aside.
    fn matches(&self, row: &Row, words: &Translator) -> bool {
        let help = format!("setting-{}-help", row.words());
        let help = words.has(&help).then(|| words.text(&help));
        std::iter::once(label_of(words, row))
            .chain(help)
            .any(|text| self.has_query(&text))
    }

    /// Whether `page` holds a row drawn on `os`, or on Storage a line of its own, that
    /// matches what Find a setting holds.
    fn finds(&self, page: Page, words: &Translator, os: OperatingSystem) -> bool {
        let own = match page {
            Page::Storage => storage::texts(words, &self.storage),
            Page::Processing => self.hardware_texts(words, os),
            _ => Vec::new(),
        }
        .iter()
        .any(|text| self.has_query(text));
        own || (self.rows.iter())
            .filter(|row| row.page == page && row.drawn_on(os))
            .any(|row| self.matches(row, words))
    }

    /// The texts of the Hardware acceleration group's own lines on `os`, as the page draws
    /// them ([`hardware::texts`]): none where the group is not drawn.
    fn hardware_texts(&self, words: &Translator, os: OperatingSystem) -> Vec<String> {
        let drawn = os != OperatingSystem::Android
            && (self.rows.iter()).any(|row| {
                row.page == Page::Processing && row.group == HARDWARE_GROUP && row.drawn_on(os)
            });
        if !drawn {
            return Vec::new();
        }
        let running = self.hardware.running();
        let waiting = self.waiting() || running.restart_failed.is_some();
        hardware::texts(words, running.in_use.as_ref(), waiting)
    }

    /// Whether a setting that applies after a restart has a value other than the one this
    /// run started with, which the waiting line says (decision 82).
    fn waiting(&self) -> bool {
        let started = &self.hardware.running().started;
        self.rows.iter().any(|row| {
            row.applies == Applies::AfterRestart && started.differs(row.id, row.value.as_ref())
        })
    }

    /// Whether Find a setting holds anything, so the shown page draws only what matches it.
    fn filtering(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The shown page's groups, each under its title, in the order of their first rows,
    /// and their rows; on Storage, its Folders group first and its In the cache group last;
    /// on Processing, the Hardware acceleration group's parts as `gpu` has them, its In use
    /// line, and the waiting line while a change waits for a restart. While Find a setting
    /// holds something only the rows and lines that match it are drawn, with the titles of
    /// the groups that still hold one, and an announcement of how many do. Returns what the
    /// user changed, every row's change in the rows' order, as a switch's click and a
    /// field's commit as it loses the focus can come in one frame; what Storage asked; and
    /// whether Restart now was pressed.
    fn page_rows(
        &self,
        ui: &mut Ui,
        t: &Theme,
        gpu: Option<&hardware::Frame>,
        page: Page,
    ) -> Shown {
        let ctx = ui.ctx().clone();
        // The page's rows drawn on this platform.
        let os = ctx.os();
        let words = translator(&ctx);
        let filtering = self.filtering();
        let rows = || {
            self.rows
                .iter()
                .filter(move |row| row.page == page && row.drawn_on(os))
        };
        let has = |text: &str| self.has_query(text);
        let find = storage::Find::new(&has, filtering);
        let in_use = gpu.and(self.hardware.running().in_use.as_ref());
        let failed = self.hardware.running().restart_failed.as_deref();
        let waiting = gpu.is_some() && (self.waiting() || failed.is_some());
        let mut groups: Vec<&str> = Vec::new();
        for row in rows() {
            if !groups.contains(&row.group) {
                groups.push(row.group);
            }
        }
        // A group is drawn while nothing filters, or while a row of it or, in the Hardware
        // acceleration group, a line of its own matches.
        let lines = || hardware::texts(&words, in_use, waiting);
        let hardware_found = || lines().iter().any(|text| self.has_query(text));
        groups.retain(|group| {
            !filtering
                || rows()
                    .filter(|row| row.group == *group)
                    .any(|row| self.matches(row, &words))
                || (*group == HARDWARE_GROUP && hardware_found())
        });
        let content = ui.available_width();
        // A group's title, after a gap where it is not the page's first.
        let started = std::cell::Cell::new(false);
        let title = |ui: &mut Ui, group: &str| {
            if started.replace(true) {
                ui.add_space(GROUP_GAP);
            }
            group_title(ui, t, &group_name(&ctx, group), content);
        };
        let storage = page == Page::Storage;
        let mut shown = Shown::default();
        let mut matching = 0;
        if storage {
            let folders = |ui: &mut Ui| title(ui, STORAGE_FOLDERS);
            shown.storage = storage::folders(ui, t, &self.storage, &find, &folders);
        }
        for group in groups {
            title(ui, group);
            for row in rows().filter(|row| row.group == group) {
                if filtering && !self.matches(row, &words) {
                    continue;
                }
                matching += 1;
                let extra = Extra::of(row, gpu, (self.palette, self.opened));
                let disabled = self.disabled(row, &words);
                if let Some(changed) = draw_row(ui, row, disabled.as_deref(), extra) {
                    shown.changes.push(changed);
                }
            }
            // What runs now, under the rows that choose what runs after a restart.
            if let Some(in_use) = in_use.filter(|_| group == HARDWARE_GROUP) {
                ui.add_space(t.spacing.m);
                hardware::in_use(ui, t, in_use, &find);
            }
            // And while what is chosen differs from what this run started with, that it
            // waits for a restart, with Restart now.
            if waiting && group == HARDWARE_GROUP {
                ui.add_space(t.spacing.m);
                shown.restart = hardware::waiting(ui, t, content, failed, &find);
            }
        }
        if storage {
            let pressed = &self.pressed;
            let contents = |ui: &mut Ui| title(ui, STORAGE_CONTENTS);
            if let Some(asked) = storage::contents(ui, t, &self.storage, pressed, &find, &contents)
            {
                shown.storage = Some(asked);
            }
        }
        shown.matching = matching + find.kept();
        shown
    }
}

/// Says how many rows and lines match Find a setting, in a polite live region a screen
/// reader hears as the count changes, with nothing drawn: "3 settings match", or "No
/// setting matches" where the page is empty.
fn announce_matches(ui: &mut Ui, words: &Translator, count: usize) {
    let said = if count == 0 {
        words.text("settings-find-none")
    } else {
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("count", count as i64);
        words.text_with("settings-find-count", Some(&args))
    };
    let at = Rect::from_min_size(ui.cursor().min, vec2(1.0, 1.0));
    let live = ui.interact(at, egui::Id::unique("settings find count"), Sense::hover());
    live.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    ui.ctx()
        .accesskit_node_builder(live.id, |node| node.set_live(egui::accesskit::Live::Polite));
}

/// What a group's rows drew in a frame, and asked.
#[derive(Default)]
struct Shown {
    changes: Vec<Change>,
    storage: Option<storage::Asked>,
    restart: bool,
    /// How many rows and lines drawn match Find a setting, while it holds something.
    matching: usize,
}

/// The room a page's section spans, edge to edge: the list's content and the margin each side.
fn across(ui: &Ui, t: &Theme, content: f32) -> egui::Rangef {
    let left = ui.cursor().min.x - t.spacing.xxl;
    egui::Rangef::new(left, left + content + 2.0 * t.spacing.xxl)
}

/// The setting that keeps `page` as the one the window opens on.
fn remember(page: Page) -> Change {
    Change::Set(
        settings::registry::SETTINGS_WINDOW_PAGE.id,
        Value::String(page.id().to_owned()),
    )
}

/// The border between regions, as the window's panels have it (`separator_width`, in
/// `separator`'s colour), edge to edge, in a gap above: parts one page's section from the
/// next, where a group's hairline only parts its own.
fn page_break(ui: &mut Ui, t: &Theme, content: f32) {
    ui.add_space(GROUP_GAP);
    let x = across(ui, t, content);
    let (line, _) = ui.allocate_exact_size(vec2(1.0, t.shape.separator_width), Sense::hover());
    let band = Rect::from_x_y_ranges(x, line.y_range());
    ui.painter().rect_filled(band, 0.0, t.colors.separator);
}

/// A page's title, `name`, in the heading size and the text colour, on the header's colour
/// edge to edge, so it reads apart from the group titles under it, which are small capitals.
fn page_title(ui: &mut Ui, t: &Theme, name: &str, content: f32) {
    let high = t.sizes.row.max(t.sizes.panel_line);
    let (line, response) = ui.allocate_exact_size(vec2(content, high), Sense::hover());
    let band = Rect::from_x_y_ranges(across(ui, t, content), line.y_range());
    ui.painter().rect_filled(band, 0.0, t.colors.dialog_header);
    let font = egui::FontId::new(
        t.text.heading,
        egui::FontFamily::Name(apertrust_ui::fonts::MEDIUM.into()),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, t.colors.text);
    let at = pos2(line.left(), line.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, t.colors.text);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}

/// The hairline across `width`, `separator` coloured, which a footer starts
/// with.
pub(crate) fn hairline(ui: &mut Ui, t: &Theme, width: f32) {
    let (line, _) = ui.allocate_exact_size(vec2(width, t.shape.hairline), Sense::hover());
    ui.painter().rect_filled(line, 0.0, t.colors.separator);
}

/// A group's title, `name`, on a line of its own across `content`, drawn as a tool's group
/// titles are (`group_label_text`: 11-point Medium capitals, a little apart, in
/// `text_secondary`), centred on the line, then a `divider` hairline to the line's end. No
/// chevron: a page's groups are always open. The line is a row high (`sizes.row`), and a
/// tool's one-line row (`sizes.panel_line`) at least, 48 in Touch mode.
pub(crate) fn group_title(ui: &mut Ui, t: &Theme, name: &str, content: f32) {
    let high = t.sizes.row.max(t.sizes.panel_line);
    let (line, response) = ui.allocate_exact_size(vec2(content, high), Sense::hover());
    let colour = t.colors.text_secondary;
    let galley = ui
        .painter()
        .layout_job(group_label_text(t, name, content, colour));
    let at = pos2(line.left(), line.center().y - galley.size().y / 2.0);
    let from = at.x + galley.size().x + t.spacing.m;
    ui.painter().galley(at, galley, colour);
    if from < line.right() {
        let stroke = Stroke::new(t.shape.hairline, t.colors.divider);
        ui.painter()
            .hline(from..=line.right(), line.center().y, stroke);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}

/// The id of `page`'s tab in the toolbar.
fn page_id(page: Page) -> egui::Id {
    egui::Id::unique(("settings page", page.id()))
}

/// Where the height of what the rows leave below them, Help and Close, is kept.
fn bottom_id() -> egui::Id {
    egui::Id::unique("settings bottom")
}

/// Whether Find a setting sits in the window's frame strip, in the title bar's row, as the
/// host draws one ([`crate::dialog_host::framed`]) and the field fits in it: not on the
/// Mac, whose system title bar holds the title and the window's buttons, nor where Touch
/// mode makes the field taller than the strip, which puts it at the toolbar's end.
fn find_in_frame(ctx: &egui::Context, t: &Theme) -> bool {
    crate::dialog_host::framed(ctx) && t.sizes.setting_control <= crate::dialog_host::FRAME
}

/// The tallest the dialog's window is: [`TALLEST`], or the screen's height less
/// [`SCREEN_MARGIN`] where that is less and the window's screen is known.
fn tallest(ctx: &egui::Context) -> f32 {
    let screen = ctx.input(|i| i.viewport().monitor_size);
    TALLEST.min(screen.map_or(f32::INFINITY, |size| size.y - SCREEN_MARGIN))
}

/// The height a dialog's content has in its window: [`tallest`] less the frame strip the host
/// draws above it ([`crate::dialog_host::framed`]), which Settings and Customise Workspace
/// both fill.
pub(crate) fn height(ctx: &egui::Context) -> f32 {
    let strip = if crate::dialog_host::framed(ctx) {
        crate::dialog_host::FRAME
    } else {
        0.0
    };
    tallest(ctx) - strip
}

/// A group's title: its words, `settings-group-<group>`; Storage's two built by hand are in
/// the same form.
fn group_name(ctx: &egui::Context, group: &str) -> String {
    tr(ctx, &format!("settings-group-{}", group.replace('_', "-")))
}

/// Storage's Folders group, built by hand, its first.
const STORAGE_FOLDERS: &str = "folders";
/// Storage's In the cache group, built by hand, its last.
const STORAGE_CONTENTS: &str = "cache_contents";

/// The icon before a page's name.
fn page_icon(page: Page) -> Icon {
    match page {
        Page::General => Icon::Settings,
        Page::Import => Icon::Import,
        Page::Photos => Icon::Photo,
        Page::Editing => Icon::Adjust,
        Page::Processing => Icon::Cpu,
        Page::Storage => Icon::HardDrive,
        Page::Shortcuts => Icon::Keyboard,
        Page::Presets => Icon::Presets,
        Page::Ai => Icon::CpuAi,
    }
}

/// The message saying why the row of the setting `id` is disabled where the names are
/// always shown, in Touch mode (decision 94): Toolbar labels' and Show tab names', each
/// keeping its value; none for any other row.
fn names_touch(id: &str) -> Option<&'static str> {
    [
        (TOOLBAR_LABELS.id, "setting-toolbar-labels-touch"),
        (
            TOOLS_PANEL_TAB_NAMES.id,
            "setting-tools-panel-tab-names-touch",
        ),
    ]
    .into_iter()
    .find_map(|(row, why)| (row == id).then_some(why))
}

/// The words of `row`'s label.
fn label_of(words: &Translator, row: &Row) -> String {
    words.text(&format!("setting-{}-label", row.words()))
}

/// The Hardware acceleration group, whose rows [`Extra`] adds to, by its id.
const HARDWARE_GROUP: &str = "hardware_acceleration";

/// What a row of the Hardware acceleration group draws in place of its kind's (decision
/// 82): the graphics card's list for its text, and what is said under it or the API's; the
/// accent's swatches for its text, as the palette chooses it;
/// and the mark before a Ratings and labels row's label.
#[derive(Clone, Copy, Debug, Default)]
struct Extra<'a> {
    card: Option<&'a hardware::Card>,
    note: Option<&'a hardware::Note>,
    /// The palette the accent's row shows, and the dialog's opening ([`Settings::opened`]).
    accent: Option<(Palette, u64)>,
    glyph: Option<RowGlyph>,
}

impl<'a> Extra<'a> {
    /// `row`'s, as `gpu` has the group this frame and `palette` the window of the dialog
    /// `opened`.
    fn of(
        row: &Row,
        gpu: Option<&'a hardware::Frame>,
        (palette, opened): (Palette, u64),
    ) -> Extra<'a> {
        if row.id == ACCENT.id {
            return Extra {
                accent: Some((palette, opened)),
                ..Extra::default()
            };
        }
        match gpu {
            Some(gpu) if row.id == ENGINE_ADAPTER.id => Extra {
                card: Some(&gpu.card),
                note: gpu.card.note.as_ref(),
                ..Extra::default()
            },
            Some(gpu) if row.id == ENGINE_BACKEND.id => Extra {
                note: gpu.api_note.as_ref(),
                ..Extra::default()
            },
            _ => Extra {
                glyph: glyph(row.id),
                ..Extra::default()
            },
        }
    }
}

/// The mark before the label of a row that names a rating or a colour label, drawn as the
/// caption draws it: the reject's, a star, or the label's dot.
fn glyph(id: &str) -> Option<RowGlyph> {
    if id == settings::registry::RATINGS_NOTE_REJECT.id {
        return Some(RowGlyph::Icon(Icon::Reject));
    }
    if settings::STARS_NOTES.iter().any(|setting| setting.id == id) {
        return Some(RowGlyph::Icon(Icon::StarFilled));
    }
    let at = (settings::LABELS_NOTES.iter()).position(|setting| setting.id == id)?;
    Some(RowGlyph::Label(ColourLabel::ALL[at]))
}

/// Draws `row` as a [`SettingRow`]: its label, its help as its tooltip, the changed mark
/// while it is off its default, "after a restart" where it applies then, its control, and
/// what `extra` says under it; dimmed for the reason `disabled` gives. A boolean's whole
/// row toggles it. Returns what the user changed.
fn draw_row(ui: &mut Ui, row: &Row, disabled: Option<&str>, extra: Extra<'_>) -> Option<Change> {
    let ctx = ui.ctx().clone();
    let words = translator(&ctx);
    let label = label_of(&words, row);
    let help = format!("setting-{}-help", row.words());
    let help = words.has(&help).then(|| words.text(&help));
    let default = row.changed().then(|| default_words(&ctx, row, extra));
    let switch = matches!(row.kind, Kind::Boolean) && extra.card.is_none();
    let mut setting = SettingRow::new(row.id, &label)
        .after_restart(row.applies == Applies::AfterRestart)
        .whole_row(switch);
    if let Some(help) = &help {
        setting = setting.help(help);
    }
    if let Some(glyph) = extra.glyph {
        setting = setting.glyph(glyph);
    }
    if let Some(default) = &default {
        setting = setting.changed(default);
    }
    if let Some(why) = disabled {
        setting = setting.disabled(why);
    }
    if let Some(note) = extra.note {
        setting = setting.note(Note {
            text: &note.text,
            warning: note.warning,
            live: note.live,
        });
    }
    // What screen readers hear on a combo after its value: what is said under it, or that
    // it applies after a restart, which its label's note says only to those who read it.
    let restart =
        (row.applies == Applies::AfterRestart).then(|| words.text("settings-restart-note"));
    let said = extra
        .note
        .map(|note| note.text.as_str())
        .or(restart.as_deref());
    let out = setting.show(ui, |ui| control(ui, row, &label, extra, said));
    let on = row.value.as_ref().and_then(Value::as_bool).unwrap_or(false);
    if out.reset {
        Some(Change::Reset(row.id))
    } else if switch && out.clicked {
        // The row's toggle after the switch's own, where both came in this frame: two
        // toggles leave the value as it was.
        let switched = match &out.inner {
            Some(Change::Set(_, Value::Boolean(switched))) => *switched,
            _ => on,
        };
        (switched == on).then_some(Change::Set(row.id, Value::Boolean(!on)))
    } else {
        out.inner
    }
}

/// `row`'s default as its mark's tooltip names it, in the dialog's language: an option's
/// words, a number with its unit, On or Off, a text, or for none the words the setting gives
/// it (`setting-<id>-default`), and a list's options; the graphics card's Automatic.
fn default_words(ctx: &egui::Context, row: &Row, extra: Extra<'_>) -> String {
    let words = translator(ctx);
    if extra.card.is_some() {
        return words.text("settings-gpu-automatic");
    }
    let default = row.default.as_ref();
    match row.kind {
        Kind::Boolean => match default.and_then(Value::as_bool) {
            Some(true) => words.text("settings-default-on"),
            _ => words.text("settings-default-off"),
        },
        // A default the app works out, as the language's from the system's, is named by the
        // setting's own words, "the system's language", never by the option it gives today.
        Kind::Choice(_) if row.computed => words.text(&format!("setting-{}-default", row.words())),
        Kind::Choice(_) => {
            let (ids, names) = options(ctx, row);
            let chosen = default.and_then(Value::as_str);
            let at = ids.iter().position(|id| Some(*id) == chosen);
            at.map(|at| names[at].clone()).unwrap_or_default()
        }
        Kind::Number(number) => {
            let kept = default.and_then(as_number).unwrap_or(0.0);
            let shown =
                words.format_number(as_shown(&number, kept), shown_decimals(&number), false);
            match number.unit {
                Some(unit) => {
                    let mut args = apertrust_ui::i18n::Args::new();
                    args.set("value", shown.as_str());
                    args.set("unit", words.text(&format!("unit-{unit}")));
                    words.text_with("settings-value-with-unit", Some(&args))
                }
                None => shown,
            }
        }
        Kind::Text => match default.and_then(Value::as_str) {
            Some(text) if !text.is_empty() => text.to_owned(),
            // A text with none whose words name what it is then, as the accent's "theme
            // default".
            _ if words.has(&format!("setting-{}-default", row.words())) => {
                words.text(&format!("setting-{}-default", row.words()))
            }
            _ => words.text("settings-default-empty"),
        },
        Kind::List {
            of: Kind::Choice(_),
            ..
        } => {
            let (ids, names) = options(ctx, row);
            let items: Vec<&str> = default
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let named: Vec<&str> = ids
                .iter()
                .zip(&names)
                .filter(|(id, _)| items.contains(id))
                .map(|(_, name)| name.as_str())
                .collect();
            named.join(", ")
        }
        Kind::List { .. } | Kind::Table { .. } => String::new(),
    }
}

/// How many decimals `number` is shown with, as the schema's generator counts them
/// (`Number::shown_places`): the fewest that hold its kept step times its factor.
fn shown_decimals(number: &apertrust_base::settings::Number) -> usize {
    number.shown_places() as usize
}

/// `n`, an `f32` of the schema, as the decimal number it was written as
/// (`settings::written`): 0.7, not the `f32`'s 0.699999988.
fn decimal(n: f32) -> f64 {
    apertrust_base::settings::written(n)
}

/// `value`, kept, as `number` shows it: times its factor, at the decimals it is shown
/// with, which keep every value it keeps apart.
fn as_shown(number: &apertrust_base::settings::Number, value: f64) -> f64 {
    let factor = decimal(number.factor.unwrap_or(1.0));
    let scale = 10f64.powi(shown_decimals(number) as i32);
    (value * factor * scale).round() / scale + 0.0
}

/// `row`'s control by its kind and the schema's `control`, `label` its full name, in the
/// row's column; the graphics card's is its list, as `extra` has it, described to screen
/// readers by `said`, what the row says under it. Returns the value the user gave it.
fn control(
    ui: &mut Ui,
    row: &Row,
    label: &str,
    extra: Extra<'_>,
    said: Option<&str>,
) -> Option<Change> {
    let ctx = ui.ctx().clone();
    let set = |value| Some(Change::Set(row.id, value));
    if let Some(card) = extra.card {
        return card_control(ui, row, card, (label, said));
    }
    if let Some((palette, opened)) = extra.accent {
        return accent::control(ui, row, label, palette, opened);
    }
    match row.kind {
        Kind::Boolean => {
            let mut on = row.value.as_ref().and_then(Value::as_bool).unwrap_or(false);
            Switch::new(&mut on, label)
                .show(ui)
                .changed()
                .then_some(Value::Boolean(on))
                .and_then(set)
        }
        Kind::Choice(_) => {
            let (ids, names) = options(&ctx, row);
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let chosen = row.value.as_ref().and_then(Value::as_str);
            let selected = ids.iter().position(|id| Some(*id) == chosen);
            let picked = if row.control == Some(Control::Segmented) {
                Segmented::new(label, &names, selected).show(ui)
            } else {
                let mut combo = Combo::new(label, &names, selected);
                if let Some(said) = said {
                    combo = combo.description(said);
                }
                combo.show(ui)
            };
            picked.and_then(|i| set(Value::String(ids[i].to_owned())))
        }
        Kind::Number(number) => {
            // One representation, the schema's decimal numbers, shown through the factor:
            // its bounds, step, `above` and the value, so 0.7 typed meets a maximum of 0.7;
            // and one rounding, the store's, as the controls' grid.
            let shown = |n: f64| as_shown(&number, n);
            let kept = row.value.as_ref().and_then(as_number).unwrap_or(0.0);
            // An open end stays the largest number there, as the controls take it.
            let open = f64::from(f32::MAX);
            let start = number.min.map_or(-open, |min| shown(decimal(min)));
            let range = start..=number.max.map_or(open, |max| shown(decimal(max)));
            let decimals = shown_decimals(&number);
            let kept_decimals = number.decimals.unwrap_or(2) as i32;
            let grid = shown(10f64.powi(-kept_decimals));
            // With no step of its own, one kept step: the next value the store keeps.
            let step = number.step.map_or(grid, |step| shown(decimal(step)));
            let unit = number.unit.map(|unit| tr(&ctx, &format!("unit-{unit}")));
            let slider = number.min.is_some()
                && number.max.is_some()
                && row.control != Some(Control::Number);
            let typed = if slider {
                let mut slider = Slider::new(row.id, label, shown(kept), range)
                    .step(step)
                    .grid(grid)
                    .decimals(decimals);
                if let Some(unit) = &unit {
                    slider = slider.unit(unit);
                }
                slider.show(ui)
            } else {
                let mut field = Number::new(row.id, label, shown(kept), range)
                    .step(step)
                    .grid(grid)
                    .decimals(decimals);
                if let Some(unit) = &unit {
                    field = field.unit(unit);
                }
                // What it must be more than, which no range holds.
                if let Some(above) = number.above {
                    field = field.above(shown(decimal(above)));
                }
                field.show(ui)
            };
            // On the grid, its ends too (the schema's generator refuses an end that is not),
            // so this is exact but for the float's last digits.
            let factor = decimal(number.factor.unwrap_or(1.0));
            let scale = 10f64.powi(kept_decimals);
            let kept = (typed? / factor * scale).round() / scale;
            set(if kept_decimals == 0 {
                Value::Integer(kept as i64)
            } else {
                Value::Float(kept)
            })
        }
        Kind::Text => {
            let text = row.value.as_ref().and_then(Value::as_str).unwrap_or("");
            match row.control {
                Some(Control::Area) => TextArea::new(row.id, label, text).show(ui),
                // No setting is a folder yet: the app's folder dialog comes with the first,
                // and with it what the button asks of it.
                Some(Control::Folder) => {
                    let choose = tr(&ctx, "export-choose-folder");
                    Folder::new(row.id, label, text, &choose).show(ui).text
                }
                // A path pattern, Import's default folder and Subfolder: darktable's variables
                // after `$(`, as the Import tool's and Export's paths offer them.
                Some(Control::Pattern) => {
                    let listed: Vec<Variable> = (variables::list().iter())
                        .map(|v| Variable {
                            insert: v.insert(),
                            description: v.description(),
                        })
                        .collect();
                    Text::new(row.id, label, text).variables(&listed).show(ui)
                }
                _ => {
                    // What it shows while empty, where its words say: `setting-<id>-hint`.
                    let words = translator(&ctx);
                    let hint = format!("setting-{}-hint", row.words());
                    let hint = words.has(&hint).then(|| words.text(&hint));
                    let mut field = Text::new(row.id, label, text);
                    if let Some(hint) = &hint {
                        field = field.hint(hint);
                    }
                    field.show(ui)
                }
            }
            .and_then(|typed| set(Value::String(typed)))
        }
        Kind::List {
            of: Kind::Choice(_),
            ..
        } => {
            let ticked: Vec<&str> = row
                .value
                .as_ref()
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let (ids, names) = options(&ctx, row);
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let on: Vec<bool> = ids.iter().map(|id| ticked.contains(id)).collect();
            let (changed, now) = Chips::new(label, &names, &on).show(ui)?;
            // The options on after the change, in the type's order.
            let items = ids
                .iter()
                .enumerate()
                .filter(|(i, _)| if *i == changed { now } else { on[*i] })
                .map(|(_, id)| Value::String((*id).to_owned()));
            set(Value::Array(items.collect()))
        }
        // No other list, and no table, is on a page yet.
        Kind::List { .. } | Kind::Table { .. } => None,
    }
}

/// The graphics card's list (decision 82), `named` its row's full name and what is said
/// under it, which screen readers hear on the box: Automatic, the cards, a card not found,
/// then CPU after a separator, as `card` has them; disabled while they are listed. Choosing
/// Automatic resets the setting, so it leaves the file.
fn card_control(
    ui: &mut Ui,
    row: &Row,
    card: &hardware::Card,
    named: (&str, Option<&str>),
) -> Option<Change> {
    let (label, said) = named;
    let names: Vec<&str> = card.words.iter().map(String::as_str).collect();
    let missing: Vec<usize> = card.missing.iter().map(|(at, _)| *at).collect();
    let missing_tip = card.missing.as_ref().map_or("", |(_, tip)| tip.as_str());
    let mut combo = Combo::new(label, &names, card.selected)
        .enabled(!card.listing)
        .disabled_options(&missing, missing_tip);
    if let Some((at, tip)) = &card.unlisted {
        combo = combo.unlisted(*at, tip);
    }
    if let Some(at) = card.separator {
        combo = combo.separator_before(at);
    }
    if let Some(said) = said {
        combo = combo.description(said);
    }
    let item = combo.show(ui)?;
    Some(match card.stores(item) {
        Some(stored) => Change::Set(row.id, Value::String(stored.to_owned())),
        None => Change::Reset(row.id),
    })
}

/// A number as `settings.toml` keeps it, whole or not.
fn as_number(value: &Value) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))
}

/// A choice's options, the ids and their words: the language's each in its own language,
/// those this build offers; any other's its messages, `setting-<id>-option-<option>`.
fn options(ctx: &egui::Context, row: &Row) -> (Vec<&'static str>, Vec<String>) {
    if row.id == settings::registry::LOCALE.id {
        let offered = row
            .options
            .iter()
            .filter_map(|id| Locale::from_id(id).map(|locale| (*id, locale)))
            .filter(|(_, locale)| crate::offered(*locale, cfg!(debug_assertions)));
        return offered
            .map(|(id, locale)| (id, locale.native_name().to_owned()))
            .unzip();
    }
    let names = row
        .options
        .iter()
        .map(|option| tr(ctx, &format!("setting-{}-option-{option}", row.words())))
        .collect();
    (row.options.clone(), names)
}

mod accent;

#[cfg(test)]
mod tests;
