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

//! The Welcome assistant (decision 155; `docs/gui.md`, The start window; the wireframe's
//! Welcome board): the start window's first column keeps its logo, and the steps take the
//! place of the ways in, the page of the recents, on a first start. It draws and says what
//! the person asked; the app writes each choice to the settings ([`crate::app::welcome`])
//! and the record of where it is to `state.toml` ([`crate::recents::Welcome`]).
//!
//! - **Six pages**, Language, Editing, Look, Import, Updates and Your photos, each a title, a
//!   line of introduction and its choices as rows like the recents', the chosen one on
//!   `accent`. Each choice is asked as it is made ([`Asked`]), so the window takes the
//!   language, the theme and the size at once; Back keeps them. Editing and Updates have
//!   nothing chosen until a row is, but shown again. A snap has no Updates page, five pages
//!   in all ([`Page::all`]).
//! - **The foot:** Skip at the start, quiet, which jumps to Your photos, the pages between
//!   keeping their defaults; Back and Next, the accent button, at the end. The last page
//!   has neither Skip nor Next: its two rows each carry their own button.
//! - **Shown again** by Help › Welcome… ([`Assistant::restart`]), it starts on the first page
//!   with the editor the workspace stands for chosen ([`Editor::of`]) and what the settings
//!   hold on the other pages; it keeps no page in `state.toml`, and its last page has Close,
//!   which Escape presses too, in Skip's place.
//! - **The keys:** Tab and the arrows; Enter is Next, Escape is Skip and Alt+← is Back,
//!   Enter left to a button that has the focus. In the language list typing finds a name.
//! - **Your photos' two lines:** where the sample photos' download failed, one under Sample
//!   photos, Download and Open becoming Try Again ([`Failed`]); where the engine opened a
//!   software renderer, one above the foot ([`Current::software`]).
//! - **To screen readers** a dialog named Welcome to Apertrust, the steps a list marking
//!   the one shown, and each page's choices a list box.
//! - **In Touch mode** it fills the window ([`fills`], [`Columns::filling`]): the logo and
//!   the steps as dots are a header, the page under it keeps its rows at touch size, and
//!   Your photos asks for All files access itself where it is not allowed.

use std::path::Path;

mod filling;
pub use filling::fills;

use apertrust_engine::session::library::SamplesFailure;
use apertrust_ui::components::{
    Button, Segmented, TextField, ToolButton, WarningRow, focus_ring_centred,
};
use apertrust_ui::components::{keep_keys, quiet_scroll};
use apertrust_ui::{Builtin, Icon, Locale, Theme, Tip, fonts, theme, translator};
use eframe::egui::{
    self, Align, Id, Key, Layout, Modifiers, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo,
    accesskit, pos2, vec2,
};

/// The pages, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Language,
    Editing,
    Look,
    Import,
    Updates,
    Photos,
}

impl Page {
    pub const FIRST: Page = Page::Language;

    /// The pages this install shows, in order: Updates only where it checks for updates.
    pub fn all() -> &'static [Page] {
        Page::offered(crate::package::offers_update_check())
    }

    /// The pages of an install that checks for updates, or not.
    fn offered(updates: bool) -> &'static [Page] {
        const WITH: [Page; 6] = [
            Page::Language,
            Page::Editing,
            Page::Look,
            Page::Import,
            Page::Updates,
            Page::Photos,
        ];
        const WITHOUT: [Page; 5] = [
            Page::Language,
            Page::Editing,
            Page::Look,
            Page::Import,
            Page::Photos,
        ];
        if updates { &WITH } else { &WITHOUT }
    }

    /// Its id in `state.toml`.
    pub const fn id(self) -> &'static str {
        match self {
            Page::Language => "language",
            Page::Editing => "editing",
            Page::Look => "look",
            Page::Import => "import",
            Page::Updates => "updates",
            Page::Photos => "photos",
        }
    }

    /// The page a record's id names, if this install shows it.
    pub fn from_id(id: &str) -> Option<Page> {
        Page::all().iter().copied().find(|page| page.id() == id)
    }

    fn place(self) -> usize {
        Page::all()
            .iter()
            .position(|page| *page == self)
            .unwrap_or(0)
    }

    fn next(self) -> Option<Page> {
        Page::all().get(self.place() + 1).copied()
    }

    fn back(self) -> Option<Page> {
        Page::all().get(self.place().checked_sub(1)?).copied()
    }

    /// The step's word in the first column.
    fn step(self) -> &'static str {
        match self {
            Page::Language => "welcome-step-language",
            Page::Editing => "welcome-step-editing",
            Page::Look => "welcome-step-look",
            Page::Import => "welcome-step-import",
            Page::Updates => "welcome-step-updates",
            Page::Photos => "welcome-step-photos",
        }
    }

    /// The page's title and its line of introduction.
    fn heading(self) -> (&'static str, &'static str) {
        match self {
            Page::Language => ("welcome-language-title", "welcome-language-intro"),
            Page::Editing => ("welcome-editing-title", "welcome-editing-intro"),
            Page::Look => ("welcome-look-title", "welcome-look-intro"),
            Page::Import => ("welcome-import-title", "welcome-import-intro"),
            Page::Updates => ("welcome-updates-title", "welcome-updates-intro"),
            Page::Photos => ("welcome-photos-title", "welcome-photos-intro"),
        }
    }
}

/// How the person edits now, which sets the workspace alone (decision 152).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editor {
    Darktable,
    Another,
    New,
}

impl Editor {
    const ALL: [Editor; 3] = [Editor::Darktable, Editor::Another, Editor::New];

    /// The workspace it opens in: darktable's users the Complete one, every control, the
    /// others Essentials.
    pub const fn workspace(self) -> &'static str {
        match self {
            Editor::Darktable => crate::workspaces::COMPLETE,
            Editor::Another | Editor::New => crate::workspaces::ESSENTIALS,
        }
    }

    /// The editor a workspace shown stands for, as Welcome shown again chooses it: Complete
    /// darktable, Essentials another raw editor, any other, a person's own, none.
    pub fn of(workspace: &str) -> Option<Editor> {
        match workspace {
            crate::workspaces::COMPLETE => Some(Editor::Darktable),
            crate::workspaces::ESSENTIALS => Some(Editor::Another),
            _ => None,
        }
    }

    /// Its name, what it says of the tools, and the workspace's name at its end.
    fn words(self) -> [&'static str; 3] {
        match self {
            Editor::Darktable => [
                "welcome-editor-darktable",
                "welcome-editor-darktable-detail",
                "workspace-complete",
            ],
            Editor::Another => [
                "welcome-editor-another",
                "welcome-editor-another-detail",
                "workspace-essentials",
            ],
            Editor::New => [
                "welcome-editor-new",
                "welcome-editor-new-detail",
                "workspace-essentials",
            ],
        }
    }
}

/// The interface sizes the Look page offers: `scale`, and the segment's word.
const SIZES: [(f32, &str); 3] = [
    (0.9, "welcome-size-smaller"),
    (1.0, "welcome-size-normal"),
    (1.25, "welcome-size-larger"),
];

/// Import's subfolders: the pattern `import.subfolder` takes, the row's word and an example
/// at its end.
const SUBFOLDERS: [(&str, &str, &str); 5] = [
    (
        "",
        "welcome-subfolder-none",
        "welcome-subfolder-none-example",
    ),
    (
        "$(YEAR)-$(MONTH)-$(DAY)",
        "welcome-subfolder-day",
        "welcome-subfolder-day-example",
    ),
    (
        "$(YEAR)/$(YEAR)-$(MONTH)-$(DAY)",
        "welcome-subfolder-year-day",
        "welcome-subfolder-year-day-example",
    ),
    (
        "$(YEAR)/$(YEAR)-$(MONTH)",
        "welcome-subfolder-year-month",
        "welcome-subfolder-year-month-example",
    ),
    (
        "$(YEAR)/$(IMPORT.NAME)",
        "welcome-subfolder-year-name",
        "welcome-subfolder-year-name-example",
    ),
];

/// The updates choices Updates offers: the value `updates.check` takes, and the row's name
/// and what it says.
const UPDATES: [(bool, &str, &str); 2] = [
    (
        true,
        "welcome-updates-check",
        "welcome-updates-check-detail",
    ),
    (false, "welcome-updates-none", "welcome-updates-none-detail"),
];

/// What the person asked of the assistant, for the app to carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// A language chosen: `locale`.
    Locale(Locale),
    /// The workspace an editor opens in, by its id: `workspace`.
    Workspace(&'static str),
    /// A theme chosen: `theme`.
    Theme(Builtin),
    /// An interface size chosen: `scale`.
    Scale(f32),
    /// The import folder typed: `import.default_folder`.
    Folder(String),
    /// Choose…, the system's folder picker for the import folder.
    ChooseFolder,
    /// A subfolder chosen, as its pattern: `import.subfolder`.
    Subfolder(&'static str),
    /// A choice on Updates: `updates.check`.
    Updates(bool),
    /// Download and Open, which gets the sample photos.
    Samples,
    /// Choose Folder…, the system's folder picker for a folder to open.
    OwnFolder,
    /// Allow Access to All Files…, Android's screen for it (decision 122), where Your photos
    /// asks for it in the window's place.
    AllowFiles,
    /// A page reached forward, by Next or Skip, for `state.toml` to keep.
    Step(Page),
    /// Close on the last page of Welcome shown again: the start window shows its recents.
    Leave,
}

/// Why the sample photos' download failed, which Your photos says in one line under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// They could not be got: no connection, the server's answer, a release that is not
    /// there or a download that is not the release looked up.
    Download,
    /// They were got but a file could not be written, a full disk say.
    Save,
}

impl Failed {
    /// The line for `failure`.
    pub fn of(failure: &SamplesFailure) -> Failed {
        match failure {
            SamplesFailure::File { .. } => Failed::Save,
            SamplesFailure::Connection
            | SamplesFailure::Status { .. }
            | SamplesFailure::Damaged
            | SamplesFailure::Release { .. } => Failed::Download,
        }
    }

    /// The line's message.
    fn line(self) -> &'static str {
        match self {
            Failed::Download => "welcome-photos-failed",
            Failed::Save => "welcome-photos-failed-save",
        }
    }
}

/// What the settings hold now, which the pages show as chosen.
#[derive(Clone, Debug)]
pub struct Current<'a> {
    /// The interface's language, and the system's.
    pub locale: Locale,
    pub system: Locale,
    pub theme: Builtin,
    pub scale: f32,
    /// `import.default_folder` and `import.subfolder`.
    pub folder: &'a str,
    pub subfolder: &'a str,
    /// Why Download and Open cannot run here, translated, where it cannot.
    pub samples_off: Option<String>,
    /// Why the Editing page's rows cannot set the workspace, translated, where `--conf`
    /// sets it for this run, as View › Workspace's choices then rest.
    pub workspace_off: Option<String>,
    /// Whether the person's files can be read (`actions::files`).
    pub files: bool,
    /// Whether the engine opened a software renderer, no graphics card having been found.
    pub software: bool,
}

/// Where the start window has put its columns, in points.
#[derive(Clone, Copy, Debug)]
pub struct Columns {
    pub whole: Rect,
    pub first: Rect,
    pub second: Rect,
    /// Where Open sits under the recents, where the foot's buttons go.
    pub foot: Rect,
    /// The strip's lower edge.
    pub top: f32,
    /// The second column's rows' inset from its edge.
    pub inset: f32,
    /// Whether the assistant fills the window, as in Touch mode ([`Columns::filling`]): the
    /// first column is its header, the second the page under it.
    pub filling: bool,
}

/// What a press or a key moves the assistant to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Next,
    Skip,
    Back,
}

/// The assistant as the app keeps it from frame to frame.
#[derive(Debug)]
pub struct Assistant {
    page: Page,
    /// The editor chosen, none until a row is.
    editing: Option<Editor>,
    /// Whether to check for updates as chosen, none until a row is.
    updates: Option<bool>,
    /// The row to give the focus at the next frame.
    focus: Option<Id>,
    /// Whether the page's list is to take the focus, as the page shows.
    refocus: bool,
    /// What was typed in the language list, and when, in egui's seconds.
    typed: (String, f64),
    /// Whether the assistant shows, which the app's folder chooser asks for Choose… by: the
    /// chooser is its own while it is on.
    pub asker: std::rc::Rc<std::cell::Cell<bool>>,
    /// The buttons drawn at the last frame, whose Enter is their own.
    buttons: Vec<Id>,
    /// Why the sample photos' download failed, until Try Again or anything opens.
    pub failed: Option<Failed>,
    /// Whether the engine opened a software renderer, kept by the app before each frame.
    pub software: bool,
    /// Whether it was shown again by Help › Welcome…, the record being done already: it
    /// keeps no page in `state.toml` and ends as anything opens or its window closes.
    again: bool,
}

impl Assistant {
    /// The assistant on `page`.
    fn at(page: Page) -> Assistant {
        Assistant {
            page,
            editing: None,
            updates: None,
            focus: None,
            refocus: true,
            typed: (String::new(), 0.0),
            asker: std::rc::Rc::new(std::cell::Cell::new(true)),
            buttons: Vec::new(),
            failed: None,
            software: false,
            again: false,
        }
    }

    /// The assistant on the page the record names, the first where it names none.
    pub fn resuming(step: Option<&str>) -> Assistant {
        Assistant::at(step.and_then(Page::from_id).unwrap_or(Page::FIRST))
    }

    /// Starts again on the first page with `editing` and `updates` chosen, as Help ›
    /// Welcome… shows it with the settings as they are; `again` where the record is done, so
    /// that it keeps no page. The app's folder chooser stays as it was.
    pub fn restart(&mut self, editing: Option<Editor>, updates: Option<bool>, again: bool) {
        let asker = std::rc::Rc::clone(&self.asker);
        let software = self.software;
        *self = Assistant {
            asker,
            software,
            editing,
            updates,
            again,
            ..Assistant::at(Page::FIRST)
        };
    }

    /// Whether it shows again by Help › Welcome…, its record done.
    pub fn again(&self) -> bool {
        self.again
    }

    /// Ends what Help › Welcome… began: the start window shows its recents again.
    pub fn end_again(&mut self) {
        self.again = false;
    }

    #[cfg(test)]
    pub fn page(&self) -> Page {
        self.page
    }

    /// The editor chosen so far.
    #[cfg(test)]
    pub fn editing(&self) -> Option<Editor> {
        self.editing
    }

    /// Moves as `to` says: forward asks for the page to be kept, Back keeps nothing; the
    /// last page has no Next and no Skip.
    fn go(&mut self, to: Move) -> Option<Asked> {
        let page = match to {
            Move::Next => self.page.next()?,
            Move::Skip if self.page != Page::Photos => Page::Photos,
            // Shown again, Skip on the last page, Escape or Close, leaves it.
            Move::Skip => return self.again.then_some(Asked::Leave),
            Move::Back => {
                self.page = self.page.back()?;
                self.refocus = true;
                return None;
            }
        };
        self.page = page;
        self.refocus = true;
        Some(Asked::Step(page))
    }

    /// The moves the keys ask for, read before anything is drawn: Escape is Skip wherever
    /// the focus is; Alt+← is Back and Enter Next unless a text field has the focus, which
    /// keeps them, and Enter not on a button, which it presses.
    fn keys(&mut self, ctx: &egui::Context) -> Vec<Move> {
        let on_button = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| self.buttons.contains(&id));
        let typing = ctx.text_edit_focused();
        ctx.input_mut(|i| {
            let mut moves = Vec::new();
            if !typing && i.consume_key(Modifiers::ALT, Key::ArrowLeft) {
                moves.push(Move::Back);
            }
            if !on_button && !typing && i.consume_key(Modifiers::NONE, Key::Enter) {
                moves.push(Move::Next);
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                moves.push(Move::Skip);
            }
            moves
        })
    }
}

/// Draws the assistant in the start window's second column and the steps in its first, as
/// `columns` places them, and returns what was asked, in order. `keys` says whether its
/// keys are its own: not while a dialog or alert is over the window.
pub fn show(
    ui: &mut Ui,
    assistant: &mut Assistant,
    current: &Current<'_>,
    columns: Columns,
    keys: bool,
) -> Vec<Asked> {
    let ctx = ui.ctx().clone();
    let words = translator(&ctx);
    let mut asked = Vec::new();
    if keys {
        for to in assistant.keys(&ctx) {
            asked.extend(assistant.go(to));
        }
    }
    let name = words.text("welcome-name");
    let mut buttons = Vec::new();
    let moves = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(columns.whole)
                .accessibility_role(Role::Dialog)
                .accessibility_label(&name),
            |ui| {
                if columns.filling {
                    filling::header(ui, assistant.page, &columns);
                } else {
                    steps(ui, assistant.page, &columns);
                }
                page(ui, assistant, current, &columns, &mut asked, &mut buttons)
            },
        )
        .inner;
    assistant.buttons = buttons;
    for to in moves {
        asked.extend(assistant.go(to));
    }
    asked
}

/// The steps at the first column's foot, in the place of the ways in: a tick for each done,
/// a dot for the one shown, a ring for those to come.
fn steps(ui: &mut Ui, shown: Page, columns: &Columns) {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    let words = translator(&ctx);
    let inset = t.spacing.m + t.spacing.xxs;
    let gap = t.spacing.xxs;
    let height = Page::all().len() as f32 * (t.sizes.row + gap) - gap;
    let label = words.text("welcome-steps");
    let at = Rect::from_min_max(
        pos2(
            columns.first.left() + t.spacing.xxl - inset,
            columns.foot.bottom() - height,
        ),
        pos2(
            columns.first.right() - t.spacing.xxl + inset,
            columns.foot.bottom(),
        ),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(at)
            .layout(Layout::top_down(Align::Min))
            .accessibility_role(Role::List)
            .accessibility_label(&label),
        |ui| {
            ui.spacing_mut().item_spacing.y = gap;
            for page in Page::all() {
                step(ui, *page, shown, &t);
            }
        },
    );
}

/// One step's row: its mark, then its word, the one shown in `text_strong` and medium.
fn step(ui: &mut Ui, page: Page, shown: Page, t: &Theme) {
    let words = translator(ui.ctx());
    let label = words.text(page.step());
    let size = vec2(ui.available_width(), t.sizes.row);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let (now, done) = (page == shown, page.place() < shown.place());
    let pad = t.spacing.m + t.spacing.xxs;
    let mark = Rect::from_center_size(
        pos2(rect.left() + pad + t.sizes.icon / 2.0, rect.center().y),
        vec2(t.sizes.icon, t.sizes.icon),
    );
    let painter = ui.painter();
    if done {
        Icon::Check.paint(painter, mark, t.colors.text_secondary);
    } else if now {
        painter.circle_filled(mark.center(), 4.0, t.colors.accent);
    } else {
        let ring = egui::Stroke::new(1.5, t.colors.text_disabled);
        painter.circle_stroke(mark.center(), 3.25, ring);
    }
    let (family, ink) = if now {
        (
            egui::FontFamily::Name(fonts::MEDIUM.into()),
            t.colors.text_strong,
        )
    } else {
        (egui::FontFamily::Proportional, t.colors.text_secondary)
    };
    let font = egui::FontId::new(t.text.body, family);
    let galley = painter.layout_no_wrap(label.clone(), font, ink);
    let y = rect.center().y - galley.size().y / 2.0;
    painter.galley(pos2(mark.right() + t.spacing.m, y), galley, ink);
    describe_step(ui, &response, &label, now, done);
}

/// What screen readers hear of a step: a list item named by its word, marked as the current
/// one while shown and described as done once it is.
fn describe_step(ui: &Ui, response: &egui::Response, label: &str, now: bool, done: bool) {
    let words = translator(ui.ctx());
    response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, label));
    let finished = done.then(|| words.text("welcome-step-done"));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        if now {
            node.set_aria_current(accesskit::AriaCurrent::Step);
        }
        if let Some(finished) = finished {
            node.set_description(finished);
        }
    });
}

/// The second column: the title and its line, the page's choices and the foot. Returns the
/// moves the foot's buttons ask for, and gives `buttons` the ids of the buttons drawn.
fn page(
    ui: &mut Ui,
    assistant: &mut Assistant,
    current: &Current<'_>,
    columns: &Columns,
    asked: &mut Vec<Asked>,
    buttons: &mut Vec<Id>,
) -> Vec<Move> {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    let words = translator(&ctx);
    let (title, intro) = assistant.page.heading();
    let (title, intro) = (words.text(title), words.text(intro));
    let left = columns.second.left() + t.spacing.xxl;
    let font = egui::FontId::new(
        t.text.section_title,
        egui::FontFamily::Name(fonts::MEDIUM.into()),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(title.clone(), font, t.colors.text_strong);
    let at = pos2(left, columns.top + t.spacing.xs);
    let title_bottom = at.y + galley.size().y;
    ui.painter().galley(at, galley, t.colors.text_strong);
    let wide = Rect::from_min_max(
        pos2(left, title_bottom + t.spacing.xxs),
        pos2(columns.second.right() - t.spacing.xxl, columns.foot.top()),
    );
    let mut line = ui.new_child(UiBuilder::new().max_rect(wide));
    line.style_mut().interaction.selectable_labels = false;
    let intro = egui::RichText::new(intro)
        .size(t.text.body)
        .color(t.colors.text_secondary);
    let intro = line.add(egui::Label::new(intro).wrap_mode(egui::TextWrapMode::Wrap));
    let rows = Rect::from_min_max(
        pos2(
            columns.second.left() + columns.inset,
            intro.rect.bottom() + t.spacing.m,
        ),
        pos2(
            columns.second.right() - columns.inset,
            columns.foot.top() - t.spacing.l,
        ),
    );
    let mut body = ui.new_child(
        UiBuilder::new()
            .max_rect(rows)
            .layout(Layout::top_down(Align::Min)),
    );
    let mut context = Choose {
        assistant,
        current,
        title: &title,
        asked,
        buttons,
        filling: columns.filling,
    };
    // Filling a window of a few hundred points, the page under the header may be taller than
    // its room: it scrolls, but the language list, which scrolls itself.
    if columns.filling && context.assistant.page != Page::Language {
        let area = egui::ScrollArea::vertical()
            .id_salt("welcome page")
            .auto_shrink([false, false]);
        quiet_scroll(&mut body, area, |ui| context.draw(ui));
    } else {
        context.draw(&mut body);
    }
    if assistant.page == Page::Photos && current.software {
        slow(ui, columns, &words);
    }
    foot(ui, assistant.page, assistant.again, columns, buttons)
}

/// Your photos' warning above the foot: editing will be slow on a software renderer.
fn slow(ui: &mut Ui, columns: &Columns, words: &apertrust_ui::Translator) {
    let t = theme(ui.ctx());
    let line = words.text("welcome-photos-slow");
    let height = t.sizes.panel_line;
    let at = Rect::from_min_max(
        pos2(
            columns.second.left() + columns.inset + t.spacing.l,
            columns.foot.top() - t.spacing.l - height,
        ),
        pos2(
            columns.second.right() - columns.inset,
            columns.foot.top() - t.spacing.l,
        ),
    );
    let mut warning = ui.new_child(UiBuilder::new().max_rect(at));
    WarningRow::new(&line).show(&mut warning);
}

/// What a page is drawn with and asks into.
struct Choose<'a> {
    assistant: &'a mut Assistant,
    current: &'a Current<'a>,
    title: &'a str,
    asked: &'a mut Vec<Asked>,
    buttons: &'a mut Vec<Id>,
    /// Whether the assistant fills the window ([`Columns::filling`]), which has no first
    /// column to ask for All files access in.
    filling: bool,
}

/// One choice's row.
struct Row<'a> {
    name: &'a str,
    detail: Option<&'a str>,
    /// What it shows at its end, quiet.
    end: Option<&'a str>,
    lead: Lead,
}

/// What a row shows before its words.
#[derive(Clone, Copy)]
enum Lead {
    None,
    Icon(Icon),
    Swatch(Builtin),
}

/// A row's size and its icon's, in points, as the recents' are.
const ROW: f32 = 52.0;
const PLAIN_ROW: f32 = 40.0;
const SWATCH_ROW: f32 = 44.0;
const LEAD_COLUMN: f32 = 44.0;
const ICON: f32 = 28.0;

impl Choose<'_> {
    /// The page's choices.
    fn draw(&mut self, ui: &mut Ui) {
        match self.assistant.page {
            Page::Language => self.language(ui),
            Page::Editing => self.editing(ui),
            Page::Look => self.look(ui),
            Page::Import => self.import(ui),
            Page::Updates => self.updates(ui),
            Page::Photos => self.photos(ui),
        }
    }

    /// Language: the system's first and chosen, then every language by its own name, in a
    /// list that scrolls; typing finds a name.
    fn language(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let system = self.current.system;
        let offered = |locale: &Locale| crate::offered(*locale, cfg!(debug_assertions));
        let mut rest: Vec<Locale> = Locale::ALL
            .into_iter()
            .filter(|l| *l != system && offered(l))
            .collect();
        rest.sort_by_key(|l| l.native_name().to_lowercase());
        let listed: Vec<Locale> = Some(system)
            .filter(offered)
            .into_iter()
            .chain(rest)
            .collect();
        let rows: Vec<Row<'_>> = listed
            .iter()
            .map(|l| Row {
                name: l.native_name(),
                detail: None,
                end: None,
                lead: Lead::None,
            })
            .collect();
        let chosen = listed.iter().position(|l| *l == self.current.locale);
        let typed = self.typed(&ctx, &listed);
        let key = Id::unique("welcome language");
        let mut picked = typed.filter(|at| Some(*at) != chosen);
        if let Some(at) = picked {
            self.assistant.focus = Some(key.with(at));
        }
        let area = egui::ScrollArea::vertical()
            .id_salt("welcome languages")
            .auto_shrink([false, false]);
        let label = self.title.to_owned();
        ui.scope_builder(
            UiBuilder::new()
                .layout(Layout::top_down(Align::Min))
                .accessibility_role(Role::ListBox)
                .accessibility_label(&label),
            |ui| {
                let divided = listed.first() == Some(&system) && listed.len() > 1;
                quiet_scroll(ui, area, |ui| {
                    ui.spacing_mut().item_spacing.y = t.spacing.xxs;
                    let list = List {
                        key,
                        rows: &rows,
                        chosen,
                        height: PLAIN_ROW,
                        divided: divided.then_some(1),
                    };
                    picked = list.show(ui, self.assistant).or(picked);
                });
            },
        );
        if let Some(locale) = picked.and_then(|at| listed.get(at)) {
            self.asked.push(Asked::Locale(*locale));
        }
    }

    /// The language the typing so far names, by place in `listed`: the first whose name
    /// begins with it, spaces and case left out. What was typed more than a second ago is
    /// forgotten. Typing in a field, a dialog's over the window, finds nothing.
    fn typed(&mut self, ctx: &egui::Context, listed: &[Locale]) -> Option<usize> {
        if ctx.text_edit_focused() {
            return None;
        }
        let (now, texts) = ctx.input(|i| {
            let texts: String = (i.events.iter())
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            (i.time, texts)
        });
        let letters: String = texts.chars().filter(|c| !c.is_whitespace()).collect();
        if letters.is_empty() {
            return None;
        }
        let (typed, at) = &mut self.assistant.typed;
        if now - *at > 1.0 {
            typed.clear();
        }
        typed.push_str(&letters.to_lowercase());
        *at = now;
        let name = |l: &Locale| l.native_name().to_lowercase().replace(' ', "");
        listed
            .iter()
            .position(|l| name(l).starts_with(typed.as_str()))
    }

    /// Editing: how the person edits now, which sets the workspace; none chosen at first.
    /// Where `--conf` sets the workspace, the rows rest, saying why.
    fn editing(&mut self, ui: &mut Ui) {
        let words = translator(ui.ctx());
        let text: Vec<[String; 3]> = Editor::ALL
            .iter()
            .map(|e| e.words().map(|id| words.text(id)))
            .collect();
        let icons = [Icon::Sliders, Icon::Photo, Icon::Learn];
        let rows: Vec<Row<'_>> = text
            .iter()
            .zip(icons)
            .map(|([name, detail, end], icon)| Row {
                name,
                detail: Some(detail),
                end: Some(end),
                lead: Lead::Icon(icon),
            })
            .collect();
        let chosen = Editor::ALL
            .iter()
            .position(|e| Some(*e) == self.assistant.editing);
        let list = List {
            key: Id::unique("welcome editing"),
            rows: &rows,
            chosen,
            height: ROW,
            divided: None,
        };
        let off = self.current.workspace_off.as_deref();
        let shown = ui.add_enabled_ui(off.is_none(), |ui| {
            list.show_named(ui, self.title, self.assistant)
        });
        if let Some(off) = off {
            drop(shown.response.disabled_tip(off));
        }
        let picked = shown.inner;
        if let Some(editor) = picked.and_then(|at| Editor::ALL.get(at)) {
            self.assistant.editing = Some(*editor);
            self.asked.push(Asked::Workspace(editor.workspace()));
        }
    }

    /// Look: the theme, a swatch before each, and the interface's size.
    fn look(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let words = translator(&ctx);
        let names: Vec<String> = Builtin::ALL
            .iter()
            .map(|b| words.text(&format!("setting-theme-option-{}", b.id())))
            .collect();
        let rows: Vec<Row<'_>> = names
            .iter()
            .zip(Builtin::ALL)
            .map(|(name, theme)| Row {
                name,
                detail: None,
                end: None,
                lead: Lead::Swatch(theme),
            })
            .collect();
        let chosen = Builtin::ALL.iter().position(|b| *b == self.current.theme);
        let list = List {
            key: Id::unique("welcome look"),
            rows: &rows,
            chosen,
            height: SWATCH_ROW,
            divided: None,
        };
        let picked = list.show_named(ui, self.title, self.assistant);
        if let Some(theme) = picked.and_then(|at| Builtin::ALL.get(at)) {
            self.asked.push(Asked::Theme(*theme));
        }
        ui.add_space(t.spacing.m);
        let label = words.text("setting-scale-label");
        let options: Vec<String> = SIZES.iter().map(|(_, id)| words.text(id)).collect();
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        // A size of the person's own, set in Settings, is none of the three.
        let selected = SIZES
            .iter()
            .position(|(scale, _)| (scale - self.current.scale).abs() < 0.01)
            .unwrap_or(usize::MAX);
        let size = labelled(ui, &label, |ui| {
            Segmented::new(&label, &options, selected).show(ui)
        });
        if let Some((scale, _)) = size.and_then(|at| SIZES.get(at)) {
            self.asked.push(Asked::Scale(*scale));
        }
    }

    /// Import: the folder photos from a card go to, a field with Choose…, and the subfolder.
    fn import(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let words = translator(&ctx);
        let label = words.text("welcome-import-folder");
        let choose = words.text("welcome-import-choose");
        let folder = self.current.folder;
        let field = labelled(ui, &label, |ui| {
            let pressed = Button::new(&choose).height(plate(&t)).show(ui);
            self.buttons.push(pressed.id);
            ui.add_space(t.spacing.s);
            let id = Id::unique("welcome folder");
            let field = TextField::new(id, &label, folder)
                .width(250.0)
                .height(t.sizes.target_of(t.sizes.field));
            let (_, typed) = field.show(ui);
            (pressed.clicked(), typed)
        });
        if let (true, _) = field {
            self.asked.push(Asked::ChooseFolder);
        }
        if let (_, Some(typed)) = field {
            self.asked.push(Asked::Folder(typed));
        }
        ui.add_space(t.spacing.s);
        let heading = words.text("welcome-import-subfolder");
        let font = egui::FontId::proportional(t.text.title);
        let galley = ui
            .painter()
            .layout_no_wrap(heading.clone(), font, t.colors.text_strong);
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
        ui.painter().galley(
            pos2(rect.left() + t.spacing.l, rect.top()),
            galley,
            t.colors.text_strong,
        );
        ui.add_space(t.spacing.xs);
        let text: Vec<[String; 2]> = SUBFOLDERS
            .iter()
            .map(|(_, name, example)| [words.text(name), words.text(example)])
            .collect();
        let rows: Vec<Row<'_>> = text
            .iter()
            .map(|[name, example]| Row {
                name,
                detail: None,
                end: Some(example),
                lead: Lead::None,
            })
            .collect();
        let chosen = SUBFOLDERS
            .iter()
            .position(|(pattern, ..)| *pattern == self.current.subfolder);
        let list = List {
            key: Id::unique("welcome subfolder"),
            rows: &rows,
            chosen,
            height: PLAIN_ROW,
            divided: None,
        };
        let picked = list.show_named(ui, &heading, self.assistant);
        if let Some((pattern, ..)) = picked.and_then(|at| SUBFOLDERS.get(at)) {
            self.asked.push(Asked::Subfolder(pattern));
        }
    }

    /// Updates: whether to check for updates, none chosen at first.
    fn updates(&mut self, ui: &mut Ui) {
        let words = translator(ui.ctx());
        let text: Vec<[String; 2]> = UPDATES
            .iter()
            .map(|(_, name, detail)| [words.text(name), words.text(detail)])
            .collect();
        let rows: Vec<Row<'_>> = text
            .iter()
            .map(|[name, detail]| Row {
                name,
                detail: Some(detail),
                end: None,
                lead: Lead::None,
            })
            .collect();
        let chosen = UPDATES
            .iter()
            .position(|(check, ..)| Some(*check) == self.assistant.updates);
        let list = List {
            key: Id::unique("welcome updates"),
            rows: &rows,
            chosen,
            height: ROW,
            divided: None,
        };
        let picked = list.show_named(ui, self.title, self.assistant);
        if let Some((check, ..)) = picked.and_then(|at| UPDATES.get(at)) {
            self.assistant.updates = Some(*check);
            self.asked.push(Asked::Updates(*check));
        }
    }

    /// Your photos: the sample photos, or a folder of the person's own, each a row with its
    /// own button.
    fn photos(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let words = translator(&ctx);
        ui.spacing_mut().item_spacing.y = t.spacing.xxs;
        let (name, detail) = (
            words.text("welcome-photos-samples"),
            words.text("welcome-photos-samples-detail"),
        );
        let failed = self.assistant.failed;
        let again = failed.map(|_| words.text("welcome-photos-samples-again"));
        let button = again.unwrap_or_else(|| words.text("welcome-photos-samples-button"));
        // Both rows need the person's files, which Android asks for first.
        let no_files = words.text(crate::actions::NO_FILES);
        let files_off = (!self.current.files).then_some(no_files.as_str());
        let off = self.current.samples_off.as_deref().or(files_off);
        let pressed = self.photo_row(ui, Icon::Photos, [&name, &detail], &button, off, true);
        if pressed {
            self.asked.push(Asked::Samples);
        }
        if let Some(failed) = failed {
            let line = words.text(failed.line());
            let indent = t.spacing.l + LEAD_COLUMN + t.spacing.m;
            ui.horizontal(|ui| {
                ui.add_space(indent);
                WarningRow::new(&line).show(ui);
            });
        }
        let (name, detail) = (
            words.text("welcome-photos-own"),
            words.text("welcome-photos-own-detail"),
        );
        let button = words.text("welcome-photos-own-button");
        if self.photo_row(
            ui,
            Icon::Folder,
            [&name, &detail],
            &button,
            files_off,
            false,
        ) {
            self.asked.push(Asked::OwnFolder);
        }
        if self.filling && !self.current.files {
            self.allow_files(ui);
        }
    }

    /// Why nothing opens yet and the way to allow it, the start window's own request
    /// (decision 122), which the first column makes where there is one.
    fn allow_files(&mut self, ui: &mut Ui) {
        let t = theme(ui.ctx());
        let words = translator(ui.ctx());
        ui.add_space(t.spacing.m);
        // In line with the page's title, whose left edge is the rows' own inset further out.
        let inset = t.spacing.xxl - (t.spacing.m + t.spacing.xxs);
        let margin = egui::Margin::symmetric(inset as i8, 0);
        egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
            let why = egui::RichText::new(words.text("start-files-needed"))
                .size(t.text.body)
                .color(t.colors.text_secondary);
            ui.add(egui::Label::new(why).wrap_mode(egui::TextWrapMode::Wrap));
            ui.add_space(t.spacing.m);
            let allow = words.text("start-files-allow");
            let pressed = Button::new(&allow).primary(true).height(plate(&t)).show(ui);
            self.buttons.push(pressed.id);
            if pressed.clicked() {
                self.asked.push(Asked::AllowFiles);
            }
        });
    }

    /// One of Your photos' rows: its icon, `words` as its name and what it says, and its
    /// `button` at its end, accent where `primary`, disabled with `off` as its tooltip.
    /// Returns whether the button was pressed.
    fn photo_row(
        &mut self,
        ui: &mut Ui,
        icon: Icon,
        [name, detail]: [&str; 2],
        button: &str,
        off: Option<&str>,
        primary: bool,
    ) -> bool {
        let t = theme(ui.ctx());
        let size = vec2(ui.available_width(), t.sizes.target_of(ROW));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter().clone();
        let lead = Rect::from_center_size(
            pos2(
                rect.left() + t.spacing.l + LEAD_COLUMN / 2.0,
                rect.center().y,
            ),
            vec2(ICON, ICON),
        );
        icon.paint(&painter, lead, t.colors.text);
        let text_left = rect.left() + t.spacing.l + LEAD_COLUMN + t.spacing.m;
        paint_words(
            &painter,
            &t,
            (text_left, rect.center().y),
            [name, detail],
            false,
        );
        let mut end = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(rect.left(), rect.top()),
                    pos2(rect.right() - t.spacing.l, rect.bottom()),
                ))
                .layout(Layout::right_to_left(Align::Center)),
        );
        let mut pressed = (Button::new(button).primary(primary))
            .height(plate(&t))
            .enabled(off.is_none());
        if let Some(why) = off {
            pressed = pressed.tip(why);
        }
        let response = pressed.show(&mut end);
        self.buttons.push(response.id);
        response.clicked()
    }
}

/// A button's height: a control's, a target high in Touch mode.
fn plate(t: &Theme) -> f32 {
    t.sizes.target_of(t.sizes.control)
}

/// A line with `label` at its start and the control `add` draws at its end.
fn labelled<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = theme(ui.ctx());
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(vec2(width, t.sizes.target_of(t.sizes.row)), Sense::hover());
    let font = egui::FontId::proportional(t.text.title);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, t.colors.text_strong);
    let y = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(
        pos2(rect.left() + t.spacing.l, y),
        galley,
        t.colors.text_strong,
    );
    let inner = Rect::from_min_max(rect.min, pos2(rect.right() - t.spacing.l, rect.bottom()));
    let mut end = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::right_to_left(Align::Center)),
    );
    add(&mut end)
}

/// One list of choices, its rows one of them the chosen.
struct List<'a> {
    key: Id,
    rows: &'a [Row<'a>],
    chosen: Option<usize>,
    height: f32,
    /// A rule drawn before this row, setting those after it apart.
    divided: Option<usize>,
}

impl List<'_> {
    /// Shows the rows as one list box named `label`, as [`List::show`] does.
    fn show_named(self, ui: &mut Ui, label: &str, assistant: &mut Assistant) -> Option<usize> {
        let builder = UiBuilder::new()
            .layout(Layout::top_down(Align::Min))
            .accessibility_role(Role::ListBox)
            .accessibility_label(label);
        ui.scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing.y = theme(ui.ctx()).spacing.xxs;
            self.show(ui, assistant)
        })
        .inner
    }

    /// Draws the rows, `chosen` on `accent`, and returns the one the person chose: by a
    /// click, or ↑, ↓, Home or End while a row has the focus, which keeps the arrows. The
    /// row chosen, or the first where none is, is the one Tab stops on.
    fn show(self, ui: &mut Ui, assistant: &mut Assistant) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let count = self.rows.len();
        let stop = self.chosen.unwrap_or(0);
        let id = |at: usize| self.key.with(at);
        if std::mem::take(&mut assistant.refocus) {
            assistant.focus = Some(id(stop));
        }
        let mut picked = None;
        if count > 0 && ctx.memory(|m| m.has_focus(id(stop))) {
            let last = count - 1;
            let moved = ctx.input_mut(|i| {
                let mut pressed = |key| i.consume_key(Modifiers::NONE, key);
                let next = self.chosen.map_or(0, |at| (at + 1).min(last));
                let before = self.chosen.map_or(0, |at| at.saturating_sub(1));
                if pressed(Key::ArrowDown) {
                    Some(next)
                } else if pressed(Key::ArrowUp) {
                    Some(before)
                } else if pressed(Key::Home) {
                    Some(0)
                } else if pressed(Key::End) {
                    Some(last)
                } else {
                    None
                }
            });
            if let Some(at) = moved.filter(|at| Some(*at) != self.chosen) {
                assistant.focus = Some(id(at));
                picked = Some(at);
            }
            let keep = egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            };
            keep_keys(&ctx, id(stop), keep);
        }
        for (at, row) in self.rows.iter().enumerate() {
            if self.divided == Some(at) {
                let line = t.shape.separator_width;
                let (rect, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), line + 2.0 * t.spacing.xxs),
                    Sense::hover(),
                );
                let inset = t.spacing.l;
                let rule = Rect::from_x_y_ranges(
                    rect.left() + inset..=rect.right() - inset,
                    rect.center().y - line / 2.0..=rect.center().y + line / 2.0,
                );
                ui.painter().rect_filled(rule, 0.0, t.colors.divider);
            }
            let chosen = Some(at) == self.chosen;
            let height = t.sizes.target_of(self.height);
            let (rect, response) = row_response(ui, id(at), at == stop, height);
            if assistant.focus == Some(id(at)) {
                assistant.focus = None;
                response.request_focus();
                response.scroll_to_me(None);
            }
            if response.clicked() && !chosen {
                picked = Some(at);
                // The row clicked keeps the arrows, as one an arrow chose does.
                assistant.focus = Some(id(at));
            }
            paint_row(ui, &t, &response, rect, row, chosen);
        }
        picked
    }
}

/// A row's place and its response: only the stop takes the focus.
fn row_response(ui: &mut Ui, id: Id, stop: bool, height: f32) -> (Rect, egui::Response) {
    let rect = ui.allocate_space(vec2(ui.available_width(), height)).1;
    let sense = if stop { Sense::click() } else { Sense::CLICK };
    (rect, ui.interact(rect, id, sense))
}

/// Paints one choice's row as the recents' are: its lead, its words, what it says under
/// them and a quiet word at its end, the chosen one on `accent` with `text_on_accent`.
fn paint_row(
    ui: &mut Ui,
    t: &Theme,
    response: &egui::Response,
    rect: Rect,
    row: &Row<'_>,
    chosen: bool,
) {
    let painter = ui.painter().clone();
    let (ink, quiet) = if chosen {
        painter.rect_filled(rect, t.shape.radius, t.colors.accent);
        (t.colors.text_on_accent, t.colors.text_on_accent)
    } else {
        if response.hovered() {
            painter.rect_filled(rect, t.shape.radius, t.colors.hover);
        }
        (t.colors.text_strong, t.colors.text_secondary)
    };
    let mut left = rect.left() + t.spacing.l;
    match row.lead {
        Lead::None => {}
        Lead::Icon(icon) => {
            let ink = if chosen { ink } else { t.colors.text };
            let at = Rect::from_center_size(
                pos2(left + LEAD_COLUMN / 2.0, rect.center().y),
                vec2(ICON, ICON),
            );
            icon.paint(&painter, at, ink);
            left += LEAD_COLUMN + t.spacing.m - t.spacing.l;
        }
        Lead::Swatch(theme) => {
            swatch(
                &painter,
                Rect::from_center_size(
                    pos2(left + LEAD_COLUMN / 2.0, rect.center().y),
                    vec2(ICON, ICON),
                ),
                theme,
            );
            left += LEAD_COLUMN + t.spacing.m - t.spacing.l;
        }
    }
    let mut end = rect.right() - t.spacing.l;
    if let Some(word) = row.end {
        let font = egui::FontId::proportional(t.text.caption);
        let galley = painter.layout_no_wrap(word.to_owned(), font, quiet);
        end -= galley.size().x;
        let y = rect.center().y - galley.size().y / 2.0;
        painter.galley(pos2(end, y), galley, quiet);
    }
    let detail = row.detail;
    let words = [row.name, detail.unwrap_or_default()];
    paint_words(&painter, t, (left, rect.center().y), words, chosen);
    if response.has_focus() {
        focus_ring_centred(&painter, rect, t);
    }
    let name = row.name.to_owned();
    response.widget_info(|| WidgetInfo::labeled(Role::ListBoxOption, true, &name));
    let described = [row.detail, row.end]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let described = described.join(", ");
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_selected(chosen);
        if !described.is_empty() {
            node.set_description(described);
        }
    });
}

/// A name at `at` (its left edge, the row's middle), with what it says under it where
/// there is any; both in `text_on_accent` where `on_accent`.
fn paint_words(
    painter: &egui::Painter,
    t: &Theme,
    at: (f32, f32),
    [name, detail]: [&str; 2],
    on_accent: bool,
) {
    let (strong, quiet) = if on_accent {
        (t.colors.text_on_accent, t.colors.text_on_accent)
    } else {
        (t.colors.text_strong, t.colors.text_secondary)
    };
    let name = painter.layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(t.text.title),
        strong,
    );
    if detail.is_empty() {
        let y = at.1 - name.size().y / 2.0;
        painter.galley(pos2(at.0, y), name, strong);
        return;
    }
    let small = egui::FontId::proportional(t.text.small);
    let detail = painter.layout_no_wrap(detail.to_owned(), small, quiet);
    let top = at.1 - (name.size().y + detail.size().y) / 2.0;
    let below = top + name.size().y;
    painter.galley(pos2(at.0, top), name, strong);
    painter.galley(pos2(at.0, below), detail, quiet);
}

/// A theme's swatch: its panel's colour with its sunken strip at the end, outlined in its
/// own border.
fn swatch(painter: &egui::Painter, rect: Rect, which: Builtin) {
    let colours = Theme::builtin(which).colors;
    painter.rect_filled(rect, 5.0, colours.panel);
    let strip = Rect::from_min_max(pos2(rect.right() - 9.0, rect.top()), rect.max);
    painter.rect_filled(strip, 0.0, colours.sunken);
    let outline = egui::Stroke::new(1.0, colours.border);
    painter.rect_stroke(rect, 5.0, outline, egui::StrokeKind::Inside);
}

/// The foot: Skip at its start, quiet, and Back and Next at its end, Next the accent
/// button; the last page has neither Skip nor Next, but where the assistant is shown again
/// a Close in Skip's place. Returns the moves pressed.
fn foot(
    ui: &mut Ui,
    page: Page,
    again: bool,
    columns: &Columns,
    buttons: &mut Vec<Id>,
) -> Vec<Move> {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    let words = translator(&ctx);
    let mut moves = Vec::new();
    let (skip, close) = (words.text("welcome-skip"), words.text("welcome-close"));
    let (back, next) = (words.text("welcome-back"), words.text("welcome-next"));
    // Each as the button measures its words.
    let body = egui::FontId::proportional(t.text.body);
    let width = |text: &str| {
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_owned(), body.clone(), t.colors.text);
        galley.size().x + 2.0 * t.spacing.m
    };
    let (back_width, next_width) = (width(&back), width(&next));
    let top = columns.foot;
    let place = |ui: &mut Ui, from: f32, to: f32| {
        let at = Rect::from_min_max(pos2(from, top.top()), pos2(to, top.bottom()));
        ui.new_child(
            UiBuilder::new()
                .max_rect(at)
                .layout(Layout::left_to_right(Align::Center)),
        )
    };
    // Shown again, the last page has Close in Skip's place, which leaves it.
    if page != Page::Photos || again {
        let mut at = place(ui, columns.foot.left(), columns.foot.left() + 200.0);
        let text = if page == Page::Photos { &close } else { &skip };
        let pressed = ToolButton::new(text).show(&mut at);
        buttons.push(pressed.id);
        if pressed.clicked() {
            moves.push(Move::Skip);
        }
    }
    let right = columns.foot.right();
    let last = page == Page::Photos;
    let (next_width, gap) = if last {
        (0.0, 0.0)
    } else {
        (next_width, t.spacing.s)
    };
    let back_at = right - next_width - gap - back_width;
    if page != Page::Language {
        let mut at = place(ui, back_at, back_at + back_width);
        let pressed = Button::new(&back).height(plate(&t)).show(&mut at);
        buttons.push(pressed.id);
        if pressed.clicked() {
            moves.push(Move::Back);
        }
    }
    if !last {
        let mut at = place(ui, right - next_width, right);
        let pressed = (Button::new(&next).primary(true))
            .height(plate(&t))
            .show(&mut at);
        buttons.push(pressed.id);
        if pressed.clicked() {
            moves.push(Move::Next);
        }
    }
    moves
}

/// The folder a choice of Choose… names, as `import.default_folder` keeps it.
pub fn folder_setting(folder: &Path) -> String {
    crate::export::folder::as_pattern(folder, crate::export::folder::WINDOWS)
}

#[cfg(test)]
mod tests;
