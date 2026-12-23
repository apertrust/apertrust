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

//! The Toolbar (`docs/gui.md`, The Toolbar): the menu button, drawn first where the app
//! draws the menus, Windows and Linux ([`Toolbar::menu_button`], decision 39), as the app's
//! icon with a caret or as ☰ ([`MenuButtonStyle`]), no entry of the list; then a list of
//! entries drawn in order (decision 92; [`ToolbarEntry`], [`Toolbar::entries`]), which the
//! app works out from the workspace's list, so it knows parts and buttons only as plain
//! data: buttons that run actions ([`ToolbarButton`]), a list beside one where it has one,
//! opened by its chevron ([`ToolbarButton::list`]); fixed and flexible spaces; the
//! cursors' well ([`Toolbar::cursors`]); the jobs spinner ([`Toolbar::jobs`]); and the
//! edit's save state ([`SaveState`]), which shows only when a save goes wrong. Its buttons show their words
//! under their icons while labels are on ([`Toolbar::labels`]), in a taller panel
//! ([`Toolbar::height`]), the rest centred in it. The entries before the first
//! flexible space stand at the start, those after the last at the end, and those between
//! two in the middle of the room the flexible spaces share. The spinner and the save state
//! each sit in a slot of its own, as wide as its widest form at the fold, kept whether it
//! shows anything or not, so neither ever moves anything. Each tooltip carries its
//! action's keys, which the app's actions registry gives. As it narrows it gives way one
//! step at a time ([`Fold`]), the same with labels or without, its buttons going under »
//! (`toolbar-more`) from its end, words and all, » drawn last, and its parts never,
//! always keeping empty panel to move the window by; it records how wide that leaves it
//! at least, for the app to keep the window so wide ([`Toolbar::least_width`]). An item
//! under » says its button's menu words ([`ToolbarButton::menu_words`]) where it has them,
//! else its name.
//!
//! **Guards** (decision 92): with no save state, a failed write still shows its warning at
//! the end, and its live region stays; with no jobs, the spinner still shows at the end
//! while a failed job is left; the edit state draws them too, before », outside its line. With no entries at all, the whole panel but the menu button
//! is empty area.
//!
//! **The toolbar menu** (decision 92): a right-click anywhere on the panel, on an entry or
//! its empty areas, title bar or not, but the caption buttons and, on the title bar, the
//! menu button, asks for it with the entry under the pointer, as do the menu key, Shift+F10 and a screen reader's
//! ShowContextMenu on a focused button, a button's chevron, the menu button, the spinner
//! or a face or chevron of the well ([`ToolbarAction::ContextMenu`]); the app builds it, the toolbar menu's
//! items alone, a button with a list shown under » as a submenu
//! ([`ToolbarButton::menu`]). Where the panel is the
//! title bar, a right-click on the menu button asks for the window's menu instead, as on a
//! title bar's icon ([`ToolbarAction::WindowMenu`]), which also stays on the system's own
//! key.
//!
//! It runs to the window's top edge and is the window's title bar ([`Toolbar::title_bar`];
//! `docs/gui.md`, The window frame and menus, decision 39): it keeps room at its start for
//! the window's own buttons where the system draws them there, as macOS does
//! ([`Toolbar::start_inset`]), and reports a drag starting or a double-click on its empty
//! areas, the same on every platform, for the app to move the window or do what the
//! system does on a double-click, and keeps where those areas, its controls and its
//! maximise button are, for Windows' hit testing ([`HitAreas`]). It
//! draws the caption buttons Windows and Linux need, minimise, maximise or restore and
//! close, at its very end when asked, in either system's style ([`Toolbar::caption_buttons`],
//! [`CaptionStyle`]). It knows nothing of platforms: the app says whether it is the title
//! bar, how much room the system's buttons take, whether to draw its own and in which
//! style, and whether the window is maximised.

use apertrust_base::settings::Choice;
use egui::accesskit::{HasPopup, Live};
use egui::{
    Align, FocusDirection, FontId, Id, Key, Layout, Modifiers, Pos2, Rect, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::cursor_well::paint_chevron;
use super::icon_button::{On, colour, paint_dot};
use super::plate::{ButtonState, Touch, paint_focus, undimmed_painter};
use super::{
    CursorWell, CursorWellAction, IconButton, Jobs, focus_ring, focus_ring_round, menu_asked,
    menu_asked_of, pull_down, report_shortcut,
};
use crate::Tip as _;
use crate::i18n::Args;
use crate::theme::holding;
use crate::touch::{self, Secondary};
use crate::{Icon, popup, theme, tr, translator};

/// What the user did to the Toolbar this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToolbarAction {
    /// The menu button ([`Toolbar::menu_button`]), pressed or given ↓ while its menu is
    /// closed: the menus should open, hung from [`Toolbar::menu_anchor`] as the popup
    /// [`Toolbar::menu_popup`].
    Menu,
    /// The button of this id ([`ToolbarButton::new`]), pressed on the panel or chosen
    /// under ».
    Button(&'static str),
    /// An empty part of the panel pressed and dragged, where the panel is the title bar:
    /// the window should follow the pointer. Reported once a press.
    MoveWindow,
    /// An empty part of the panel double-clicked, where the panel is the title bar: the
    /// window should do what a double-click on its title bar does.
    TitleBarDoubleClick,
    /// The menu button right-clicked, where the panel is the title bar: the window's menu
    /// should open at the pointer, as on a title bar's icon (decision 92).
    WindowMenu,
    /// The toolbar menu asked for (decision 92): by a right-click anywhere on the panel but
    /// its caption buttons and, on the title bar, the menu button, on an entry or its empty
    /// areas, or a Control-click on the Mac, or by the menu key, Shift+F10 or a screen reader's
    /// ShowContextMenu on a focused button.
    ContextMenu(ToolbarMenu),
    /// The jobs spinner ([`Toolbar::jobs`]): the jobs window should open, or come to the
    /// front.
    Jobs,
    /// The save warning ([`SaveState::Failed`]): why the edit is not saved should show,
    /// with Try again.
    NotSaved,
    /// The cursors' well ([`Toolbar::cursors`]): what was pressed or chosen in it.
    Cursors(CursorWellAction),
    /// The caption buttons ([`Toolbar::caption_buttons`]): minimise the window.
    Minimise,
    /// Maximise the window, or restore it where it is maximised.
    MaximiseOrRestore,
    /// Close the window.
    Close,
    /// What was done to the Toolbar while it is customised ([`Toolbar::customising`]).
    Edit(ToolbarEdit),
    /// The Update button ([`Toolbar::update`]), pressed on the panel or chosen under ».
    Update,
    /// Release Notes, the link in the Update button's tooltip, pressed: the notes of the
    /// update that waits should open.
    UpdateNotes,
}

/// Where the toolbar menu was asked for ([`ToolbarAction::ContextMenu`]), for the app to
/// build it: on which entry, where it hangs from, and the control the focus goes back to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarMenu {
    /// The entry it was asked on, by its place in [`Toolbar::entries`]: a button, the
    /// cursors' well, the spinner or the save state. None on the empty areas, », and the
    /// menu button, which is no entry.
    pub entry: Option<usize>,
    /// Where it hangs from, in points: the pointer, or under the button from the keys.
    pub at: Pos2,
    /// The button the focus goes back to as it closes, asked for from the keys; none from
    /// the pointer, the focus going back to what had it.
    pub opener: Option<Id>,
}

/// One entry of the Toolbar's list (decision 92), drawn in the list's order, after the
/// menu button where it is drawn ([`Toolbar::menu_button`]), which is no entry. Each part
/// and button is meant to be listed once; the spaces any number of times.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a Toolbar's dozen entries, made once a frame: boxing a button saves nothing"
)]
pub enum ToolbarEntry {
    /// A button that runs an action.
    Button(ToolbarButton),
    /// 16 points (`spacing.xl`) between its neighbours, in place of the usual gap; drawn
    /// only between two entries drawn, none of them a flexible space. As the panel
    /// narrows, the fixed spaces narrow to 8 points, then go one at a time from the end.
    Space,
    /// An equal share of the room the rest leave.
    FlexibleSpace,
    /// The cursors' well, as [`Toolbar::cursors`] gives it.
    Cursors,
    /// The jobs spinner's slot, as [`Toolbar::jobs`] gives it.
    Jobs,
    /// The save state's slot ([`Toolbar::saved`]).
    SaveState,
}

/// A button of the Toolbar that runs an action: its icon, drawn at 22 points with labels
/// on or off, its translated name, its word under its icon while labels are on, whether it
/// can run now, drawn disabled where it cannot, for a toggle whether it is on, a list
/// beside it where its action has one, what » holds for it where that is more than the
/// button, the words its item there says where they are not its name, and whether it rests
/// under a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarButton {
    id: &'static str,
    icon: Icon,
    name: String,
    menu_words: Option<String>,
    label: Option<String>,
    enabled: bool,
    toggled: Option<bool>,
    menu: Option<OwnMenu>,
    list: Option<OwnList>,
    list_always: bool,
    first: bool,
    last: bool,
    at_rest: bool,
    dot: Option<String>,
    tip: Option<String>,
    why: Option<String>,
}

/// A button's list, which its chevron opens ([`ToolbarButton::list`]).
#[derive(Clone, Debug, PartialEq)]
struct OwnList {
    /// Its chevron's name, translated.
    name: String,
    entries: Vec<popup::Entry>,
    /// The ids its items may answer with, each reported as a button's.
    ids: Vec<&'static str>,
}

/// What » holds for a button (decision 92; [`ToolbarButton::menu`]).
#[derive(Clone, Debug, PartialEq)]
struct OwnMenu {
    /// What » holds for it, as a submenu.
    entries: Vec<popup::Entry>,
    /// The ids its items may answer with, each reported as a button's.
    ids: Vec<&'static str>,
}

impl ToolbarButton {
    /// The button `id`, which a press reports as [`ToolbarAction::Button`], drawn as `icon`
    /// and named `name`. Enabled by default.
    pub fn new(id: &'static str, icon: Icon, name: impl Into<String>) -> Self {
        ToolbarButton {
            id,
            icon,
            name: name.into(),
            menu_words: None,
            label: None,
            enabled: true,
            toggled: None,
            menu: None,
            list: None,
            list_always: false,
            first: false,
            last: false,
            at_rest: false,
            dot: None,
            tip: None,
            why: None,
        }
    }

    /// Its id, which a press reports.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Its translated name, its full words.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The words its item says under » (decision 92), where they are not its name: a menu's
    /// words, as `Translator::menu_text` has them, in title case in English. Its name stays
    /// its tooltip's and its screen reader's.
    pub fn menu_words(mut self, words: impl Into<String>) -> Self {
        self.menu_words = Some(words.into());
        self
    }

    /// The words its item says under »: [`menu_words`](Self::menu_words), else its name.
    fn in_menu(&self) -> &str {
        self.menu_words.as_deref().unwrap_or(&self.name)
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Drawn at rest whatever the pointer does, as under a sheet (decision 86, Modality): no
    /// light under the pointer, no pressed look and no focus ring, never greyed; a toggle
    /// still shows whether it is on. A press is still reported, the caller's to ignore.
    pub fn at_rest(mut self, at_rest: bool) -> Self {
        self.at_rest = at_rest;
        self
    }

    /// A toggle (decision 92, States): while `on`, its filled icon in `text_strong`, where
    /// it has one, never the accent, the Toolbar being always in view and its Browser on by
    /// default; an AccessKit toggle, pressed; under », its item checked.
    pub fn toggled(mut self, on: bool) -> Self {
        self.toggled = Some(on);
        self
    }

    /// What » holds for it (decision 92, An action's own list): under » the button is a
    /// submenu under its name holding `entries`, the action itself first as the app builds
    /// them, an item chosen there reported as [`ToolbarAction::Button`] with its id, one of
    /// `ids`. On the panel it changes nothing: its right-click and menu keys ask for
    /// [`ToolbarAction::ContextMenu`], the toolbar menu's, and its tooltip names no menu.
    pub fn menu(mut self, entries: Vec<popup::Entry>, ids: Vec<&'static str>) -> Self {
        self.menu = Some(OwnMenu { entries, ids });
        self
    }

    /// A chevron right against it (`docs/gui.md`, An action's own list), opening
    /// `entries`, a pull-down of the popup service hung under it, as a cursor group's chevron
    /// opens its list: an item chosen there reported as [`ToolbarAction::Button`] with its
    /// id, one of `ids`. The face and the chevron are two focus stops, the chevron named
    /// `name`, translated, and opened by a press, a tap, Space, Enter or ↓; drawn disabled
    /// and at rest as the face is. Its right-click and menu keys ask for the toolbar menu,
    /// as the face's do, and a Control-click on the Mac is its own click, as »'s. Under »
    /// the button is its item alone, its list's items being actions of their own.
    pub fn list(
        mut self,
        name: impl Into<String>,
        entries: Vec<popup::Entry>,
        ids: Vec<&'static str>,
    ) -> Self {
        self.list = Some(OwnList {
            name: name.into(),
            entries,
            ids,
        });
        self
    }

    /// Its list's chevron opens it while the face is disabled too, its tooltip then giving
    /// no reason: for a list whose items change nothing in what the face acts on, as Auto
    /// adjust's checks. Still drawn disabled and at rest where `enabled` is false for the
    /// whole Toolbar, as under a sheet.
    pub fn list_always(mut self) -> Self {
        self.list_always = true;
        self
    }

    /// The width its chevron adds to it, `labelled` or not: none without a list, nor
    /// labelled in Standard mode, where the chevron stands inside its column
    /// ([`chevron_inside`]).
    fn chevron_width(&self, ctx: &egui::Context, labelled: bool) -> f32 {
        if self.list.is_none() || labelled && chevron_inside(ctx) {
            0.0
        } else {
            theme(ctx).sizes.cursor_chevron
        }
    }

    /// A dot, `accent` and 6 points, at its icon's top end, labels on or off, while `says`
    /// is some, translated: a line of its tooltip after its words and keys, and its
    /// description to screen readers and its item's tip under » where no
    /// [`why`](Self::why) takes their place: Import… while a card with new photos is in,
    /// "EOS_DIGITAL: 214 new photos" (decision 85). The caller says it once, politely, as it
    /// appears.
    pub fn dot(mut self, says: Option<String>) -> Self {
        self.dot = says;
        self
    }

    /// A line of its tooltip after its words and keys while `says` is some, translated, as
    /// [`dot`](Self::dot) gives one, with no dot, and likewise its description to screen
    /// readers and its item's tip under », where no `why` takes their place. Apply edit's, what it applies: "Copied from
    /// IMG_2041.ARW: 5 tools" (decision 106).
    pub fn tip(mut self, says: Option<String>) -> Self {
        self.tip = says;
        self
    }

    /// Why it cannot run while it is disabled, translated, where its action gives a reason:
    /// its tooltip's first line, before its words and keys, as a disabled control says why
    /// first, which a tap shows in Touch mode (decision 94), and its description to screen
    /// readers and its item's tip under », in place of [`dot`](Self::dot)'s and
    /// [`tip`](Self::tip)'s words. Never shown while it can run.
    pub fn why(mut self, why: Option<String>) -> Self {
        self.why = why;
        self
    }

    /// Its reason while disabled, then its name: its tooltip's start, its keys after it;
    /// none while it can run or has no reason.
    fn reason_and_name(&self) -> Option<String> {
        let why = self.reason()?;
        Some(format!("{why}\n{}", self.name))
    }

    /// Its reason while it is disabled; none while it can run or has no reason.
    fn reason(&self) -> Option<&str> {
        self.why.as_deref().filter(|_| !self.enabled)
    }

    /// What it says beyond its words: the dot's, then its own line's; none where neither.
    fn says(&self) -> Option<&str> {
        self.dot.as_deref().or(self.tip.as_deref())
    }

    /// Its description to screen readers, and its item's tip under »: its reason while it is
    /// disabled, else what it [`says`](Self::says).
    fn description(&self) -> Option<&str> {
        self.reason().or_else(|| self.says())
    }

    /// The lines its tooltip has after its words and keys: the dot's, then its own line.
    fn tip_lines(&self) -> Option<String> {
        let lines: Vec<&str> = (self.dot.as_deref().into_iter())
            .chain(self.tip.as_deref())
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Its word under its icon while the Toolbar shows labels ([`Toolbar::labels`]),
    /// translated, short and on one line: the action's `.toolbar` word (decision 92). Its
    /// name where none is given.
    pub fn label(mut self, word: impl Into<String>) -> Self {
        self.label = Some(word.into());
        self
    }

    /// The word under its icon.
    fn word(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }

    /// Goes under » before the buttons of its group, between the same flexible spaces, that
    /// do not, as a tool's items do (decision 92).
    pub fn folds_first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    /// Goes under » only at the narrowing's last step, after every other button and the
    /// status words, as Undo and Redo do.
    pub fn folds_last(mut self, last: bool) -> Self {
        self.last = last;
        self
    }
}

/// Where saving the edit stands, for the save state where the Toolbar's list places it
/// (`docs/gui.md`, The edit, saved). Only a save going wrong shows: nothing while saving works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveState<'a> {
    /// No edit to save: no photo open, one opening, or one open for viewing only, whose
    /// caption says so (decision 43).
    #[default]
    None,
    /// Saving works: nothing shows.
    Saved,
    /// A write of the open photo's edit still unconfirmed about two seconds after it
    /// started, as on a slow network folder: "Saving…".
    Saving,
    /// The last write failed, for this reason, in the system's words: the warning sign and
    /// "Not saved", a button, until a write succeeds.
    Failed(&'a str),
}

/// How the menu button is drawn, as the menu button setting chooses on Windows and Linux
/// (`toolbar.menu_button`; `docs/gui.md`, The Toolbar).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MenuButtonStyle {
    /// The app's icon in one colour, then a caret: the default.
    #[default]
    Icon,
    /// ☰.
    Menu,
}

/// The menu button setting's options (decision 43).
impl Choice for MenuButtonStyle {
    const OPTIONS: &'static [(MenuButtonStyle, &'static str)] = &[
        (MenuButtonStyle::Icon, "icon"),
        (MenuButtonStyle::Menu, "menu"),
    ];
}

impl MenuButtonStyle {
    /// The button's width, in points, in theme `t`: ☰ in the Toolbar's square
    /// (`toolbar_button`), or the app's icon and its caret with their padding, and
    /// `toolbar_button` at least.
    fn width(self, t: &crate::Theme) -> f32 {
        match self {
            MenuButtonStyle::Menu => t.sizes.toolbar_button,
            MenuButtonStyle::Icon => app_icon_width().max(t.sizes.toolbar_button),
        }
    }
}

/// The app's icon and its caret with their padding: the menu button's content in its
/// [`MenuButtonStyle::Icon`] style.
fn app_icon_width() -> f32 {
    2.0 * ICON_PADDING + Icon::AppIcon.size() + CARET_GAP + Icon::Caret.size()
}

mod edit;
mod update;

pub use edit::{Customising, EditMenu, ToolbarEdit, ToolbarSpot};
pub use update::{UpdateButton, UpdateTip};

#[derive(Default)]
pub struct Toolbar<'a> {
    entries: Vec<ToolbarEntry>,
    focus: Vec<usize>,
    labels: bool,
    cursors: Option<CursorWell<'a>>,
    saved: SaveState<'a>,
    jobs: Option<Jobs<'a>>,
    shortcuts: Vec<(ToolbarAction, &'a str)>,
    start_inset: f32,
    menu: bool,
    menu_style: MenuButtonStyle,
    title_bar: bool,
    caption_buttons: Option<CaptionStyle>,
    maximised: bool,
    customising: Option<Customising>,
    at_rest: bool,
    update: Option<UpdateButton>,
}

/// How the window's caption buttons are drawn (`docs/gui.md`, Windows' and Linux's
/// frames), by [`Toolbar::caption_buttons`] and [`caption_button`]. The app chooses it for
/// its platform; the Toolbar knows none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptionStyle {
    /// Windows 11's: 46-point cells as tall as the panel, side by side and meeting the
    /// window's edge, `hover` behind one under the pointer, close's red, with 1-unit
    /// glyphs in a 10-unit box.
    #[default]
    Windows,
    /// libadwaita's window controls: 24-point buttons (the theme's `caption_button`, 44 in
    /// Touch mode) centred on the panel's height, 13 points apart and the last 12 points
    /// from its end, a circle behind one under the pointer (`caption_plate_hover`) and a
    /// stronger one held down (`caption_plate_pressed`), none at rest, close as the
    /// others, with 16-point symbolic glyphs at the other icons' stroke, in
    /// `text_secondary` at rest and `text` on the circle.
    Linux,
}

/// Between two Linux caption buttons: libadwaita's 3 points between its buttons and the
/// 5 points each keeps round its circle, so a press within egui's margin round a button is
/// its own and the 3 points between those margins are the title bar's.
const LINUX_GAP: f32 = 13.0;
/// From the last Linux caption button to the panel's end: libadwaita's header bar's 7
/// points and the button's own 5 round its circle.
const LINUX_END: f32 = 12.0;

impl CaptionStyle {
    /// The room the three buttons take at the end of a panel in theme `t`, in points, what
    /// lies after the last included: 138 points on Windows, 110 on Linux in Standard's
    /// sizes.
    pub fn width(self, t: &crate::Theme) -> f32 {
        match self {
            CaptionStyle::Windows => 3.0 * CAPTION_BUTTON,
            CaptionStyle::Linux => 3.0 * t.sizes.caption_button + 2.0 * LINUX_GAP + LINUX_END,
        }
    }

    /// The room between the last button and the end of the panel or strip it ends: none
    /// on Windows, whose buttons meet the window's edge; 12 points on Linux. A caller
    /// drawing a close alone with [`caption_button`] keeps it there.
    pub fn end_margin(self) -> f32 {
        match self {
            CaptionStyle::Windows => 0.0,
            CaptionStyle::Linux => LINUX_END,
        }
    }

    /// The three buttons' rectangles, minimise, maximise or restore and close, at the end
    /// of `bar` in theme `t`: on Windows each as tall as it, on Linux centred on its height.
    fn buttons(self, bar: Rect, t: &crate::Theme) -> [Rect; 3] {
        let (size, gap) = match self {
            CaptionStyle::Windows => (vec2(CAPTION_BUTTON, bar.height()), 0.0),
            CaptionStyle::Linux => (Vec2::splat(t.sizes.caption_button), LINUX_GAP),
        };
        let end = bar.max.x - self.end_margin();
        [2.0, 1.0, 0.0].map(|after: f32| {
            let right = end - after * (size.x + gap);
            Rect::from_center_size(pos2(right - size.x / 2.0, bar.center().y), size)
        })
    }

    /// The glyph this style draws for `icon`, one of Windows' four.
    fn glyph(self, icon: Icon) -> Icon {
        match (self, icon) {
            (CaptionStyle::Linux, Icon::Minimise) => Icon::MinimiseLinux,
            (CaptionStyle::Linux, Icon::Maximise) => Icon::MaximiseLinux,
            (CaptionStyle::Linux, Icon::Restore) => Icon::RestoreLinux,
            (CaptionStyle::Linux, Icon::Close) => Icon::CloseLinux,
            _ => icon,
        }
    }
}

/// An action's button with labels off, its icon [`ACTION_ICON`] at its centre.
const ACTION: f32 = 32.0;
/// The side an action's icon is drawn at, labelled or not, as the Tools panel's tabs'.
const ACTION_ICON: f32 = 22.0;
/// An action's icon's lines, labelled or not, in points: half as heavy again as every other
/// icon's [`STROKE`](crate::icons::STROKE), 1.875 (`docs/gui.md`, The Toolbar).
const ACTION_STROKE: f32 = crate::icons::STROKE * 1.5;
/// The room each side of the menu button's app icon and caret.
const ICON_PADDING: f32 = 5.0;
/// Between the menu button's app icon and its caret.
const CARET_GAP: f32 = 3.0;
/// A caption button's width in Windows' style, as Windows 11's; it is as tall as the panel.
const CAPTION_BUTTON: f32 = 46.0;
/// What the folded "Saving…" shows.
const ELLIPSIS: &str = "…";
/// The empty panel always left to move the window by, however narrow.
const EMPTY: f32 = 24.0;
/// The room beyond its own width a step needs to be undone, so a resize never flickers.
const SPARE: f32 = 16.0;
/// A labelled button's icon's square, [`ACTION_ICON`] wide, below the item's top, and its
/// word below it, in the panel [`Toolbar::height`] makes taller for them: in Standard's
/// sizes as much room above the icon, and under the word, as the panel leaves above and
/// below the icon without labels.
const LABEL_TOP: f32 = 9.0;
const LABEL_GAP: f32 = 4.0;

/// What a labelled button holds over its word: its icon's square, [`LABEL_TOP`] under its
/// top, and [`LABEL_GAP`] under that, the word's line starting there.
const OVER_WORD: f32 = LABEL_TOP + ACTION_ICON + LABEL_GAP;

/// A labelled button's height in theme `t`: `toolbar_item`, or where the caption's line
/// needs more, the room over its word, the line and 6 points under it (`spacing.s`)
/// ([`holding`]).
fn item_height(t: &crate::Theme) -> f32 {
    holding(
        t.sizes.toolbar_item,
        t.text.caption,
        OVER_WORD + t.spacing.s,
    )
}

/// A labelled button's rectangle in the panel `bar`, in theme `t`, `width` wide and centred
/// on `x`: [`item_height`] high, centred above the panel's bottom line, so a margin is left
/// above and below for the focus ring.
fn labelled_rect(t: &crate::Theme, bar: Rect, x: f32, width: f32) -> Rect {
    let middle = bar.center().y - t.shape.separator_width / 2.0;
    Rect::from_center_size(pos2(x, middle), vec2(width, item_height(t)))
}

/// The square a labelled button's icon is drawn in, at rest or on its plate while
/// customising: [`ACTION_ICON`] wide, centred on `x`, [`LABEL_TOP`] below its item's top.
fn label_square(t: &crate::Theme, bar: Rect, x: f32) -> Rect {
    let top = labelled_rect(t, bar, x, 0.0).top() + LABEL_TOP;
    Rect::from_min_size(pos2(x - ACTION_ICON / 2.0, top), Vec2::splat(ACTION_ICON))
}

/// The side `icon` is drawn at as an action: [`ACTION_ICON`], but for an icon that keeps a
/// box of its own, as Full Screen's, drawn at its own size.
fn action_icon(icon: Icon) -> f32 {
    if icon.keeps_its_box() {
        icon.size()
    } else {
        ACTION_ICON
    }
}

/// How far the panel gives way to its width (decision 92; `docs/gui.md`, The Toolbar,
/// Narrowing): the overflow's steps, taken in this order, one at a time
/// ([`Toolbar::steps`]). The parts never fold, nor the menu button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Fold {
    /// The fixed spaces narrow to 8 points.
    narrow: bool,
    /// How many fixed spaces have gone, from the list's end.
    spaces: usize,
    /// How many buttons are under », in the order they go ([`Toolbar::fold_order`]).
    actions: usize,
    /// The save state folds to its sign.
    status: bool,
    /// The buttons that fold last, Undo and Redo, are under » too.
    last: bool,
    /// The Update button is under » too, the very last to go.
    update: bool,
}

/// What the panel draws at a fold, in order: the entries that show, and » where buttons
/// are under it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drawn<'e> {
    Menu,
    Button(&'e ToolbarButton),
    Space,
    Flexible,
    Cursors,
    Jobs,
    Save,
    More,
}

impl<'a> Toolbar<'a> {
    pub fn new() -> Self {
        Toolbar::default()
    }

    /// What it draws, in order (decision 92). None by default: the panel is then all
    /// empty area, the guards apart.
    pub fn entries(mut self, entries: Vec<ToolbarEntry>) -> Self {
        self.entries = entries;
        self
    }

    /// Gives the focus to the first of `entries`, by their places in the list, that it draws
    /// able to take it: an enabled button not under », the cursors' well or the spinner.
    /// None by default; the app asks for it for one frame, as after Hide from the keys.
    pub fn focus(mut self, entries: Vec<usize>) -> Self {
        self.focus = entries;
        self
    }

    /// Draws each button's word under its icon (decision 92, Toolbar Labels): the item as
    /// wide as its word or its icon, the wider, with 8 points at each side, the panel
    /// [`Toolbar::height`] tall. The words never fold: a button that does not fit goes
    /// under » with them, as without. Off by default.
    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    /// The panel's height in theme `t` with labels `on` or off ([`Toolbar::labels`]): the
    /// theme's `toolbar_labelled`, or where the words' caption needs more, a labelled
    /// button's height holding its word and 6 points more (`spacing.s`), half above it
    /// and half below ([`holding`]); or `toolbar`. It follows the setting and the type
    /// alone, never the width. The app sizes the panel it draws the Toolbar in, and the
    /// window's own buttons placed in it, by this.
    pub fn height(t: &crate::Theme, on: bool) -> f32 {
        if on {
            let room = OVER_WORD + 2.0 * t.spacing.s;
            holding(t.sizes.toolbar_labelled, t.text.caption, room)
        } else {
            t.sizes.toolbar
        }
    }

    /// Keeps `points` clear at the panel's start, in place of its margin there: room for
    /// the window's own buttons where the system draws them at the start, as macOS does, as
    /// the app measures them where they are.
    pub fn start_inset(mut self, points: f32) -> Self {
        self.start_inset = points;
        self
    }

    /// Says the app draws the menus here, where the system has no menu bar: on Windows and
    /// Linux (decision 39). The menu button is drawn only then, first, before every entry,
    /// as [`Toolbar::menu_button_style`] says; it is no entry of the list (decision 92),
    /// and it never folds. Pressed, or given ↓, it reports [`ToolbarAction::Menu`] for the
    /// app to open the menus as the popup [`Toolbar::menu_popup`], hung from it
    /// ([`Toolbar::menu_anchor`]); it is drawn on while that popup hangs from it, and a
    /// press then closes it. Off by default.
    pub fn menu_button(mut self, on: bool) -> Self {
        self.menu = on;
        self
    }

    /// How the menu button is drawn: the app's icon with a caret, the default, or ☰.
    /// Everything else about it is the same either way: its name, its popup, its tooltip
    /// and its keys.
    pub fn menu_button_style(mut self, style: MenuButtonStyle) -> Self {
        self.menu_style = style;
        self
    }

    /// The popup the menu button's menu opens as ([`popup::open`]).
    pub fn menu_popup() -> Id {
        Id::unique("apertrust-ui toolbar menu")
    }

    /// Where the menus hang from as last drawn: the menu button's rectangle; None before a
    /// Toolbar has drawn one.
    pub fn menu_anchor(ctx: &egui::Context) -> Option<Rect> {
        ctx.data(|d| d.get_temp(menu_anchor_id()))
    }

    /// Where the jobs spinner stands as last drawn: its slot's rectangle, kept with or without
    /// jobs, the guard's at the panel's end where the list leaves it out; None where the last
    /// panel drew neither: what the jobs window's card in Touch mode hangs under.
    pub fn jobs_anchor(ctx: &egui::Context) -> Option<Rect> {
        ctx.data(|d| d.get_temp(jobs_anchor_id()))
    }

    /// Where a panel opened by the button `id` hangs from, as last drawn (decision 97,
    /// Learn's): the button's rectangle; where it is folded under », or not on the panel,
    /// »'s; with neither, the panel's end, under its bar. None before a Toolbar has drawn,
    /// and while it is customised.
    pub fn anchor(ctx: &egui::Context, id: &str) -> Option<Rect> {
        let anchors: Anchors = ctx.data(|d| d.get_temp(anchors_id()))?;
        let button = anchors.buttons.iter().find(|(button, _)| *button == id);
        Some(button.map_or(anchors.more.unwrap_or(anchors.end), |(_, rect)| *rect))
    }

    /// The least width, in whole points, the panel last drawn needs for what never folds
    /// (decision 92): its parts, the cursors' well among them, », the caption buttons and
    /// the empty panel left to move the window by, at the scale and in the language it was
    /// drawn in. The guards count as if they showed, so a failure never changes it. The app
    /// keeps the window at least this wide. None before a Toolbar has drawn.
    pub fn least_width(ctx: &egui::Context) -> Option<f32> {
        ctx.data(|d| d.get_temp(least_width_id()))
    }

    /// Makes the panel the window's title bar: a drag that starts on an empty part of it
    /// reports [`ToolbarAction::MoveWindow`] once it has moved, never on the press, so a
    /// double-click stays one and reports [`ToolbarAction::TitleBarDoubleClick`]. Its
    /// buttons take their presses as before; the spaces and the status slots count as
    /// empty but for the save warning and the spinner. It keeps where it was drawn, its
    /// controls and its maximise button for the system's hit testing ([`HitAreas`]).
    pub fn title_bar(mut self, on: bool) -> Self {
        self.title_bar = on;
        self
    }

    /// Draws the window's caption buttons at the panel's very end, after a group's gap,
    /// where the system draws none: minimise, maximise or restore, and close, in `style`,
    /// taking [`CaptionStyle::width`]. Their clicks report [`ToolbarAction::Minimise`],
    /// [`ToolbarAction::MaximiseOrRestore`] and [`ToolbarAction::Close`]; the panel
    /// between and round them stays empty area. None, the default, draws none.
    pub fn caption_buttons(mut self, style: Option<CaptionStyle>) -> Self {
        self.caption_buttons = style;
        self
    }

    /// Whether the window is maximised, so the caption buttons offer Restore in place of
    /// Maximise.
    pub fn maximised(mut self, maximised: bool) -> Self {
        self.maximised = maximised;
        self
    }

    /// The save state, in [`ToolbarEntry::SaveState`]'s slot. Its slot is kept at its
    /// widest at every state, so it never moves the fold or the spinner. A press of the
    /// save warning comes back as [`ToolbarAction::NotSaved`]. Not listed, a failed write
    /// still shows at the panel's end.
    pub fn saved(mut self, saved: SaveState<'a>) -> Self {
        self.saved = saved;
        self
    }

    /// The jobs, whose spinner [`ToolbarEntry::Jobs`]'s slot draws while there are jobs to
    /// show, its live region kept in the tree, empty while there are none. Its press comes
    /// back as [`ToolbarAction::Jobs`]. Its slot is kept with or without jobs, a group's
    /// gap before the save state's where that follows, so neither moves the other or
    /// anything else. The spinner has no words, so it never folds. Not listed, it shows
    /// at the panel's end while a failed job is left.
    pub fn jobs(mut self, jobs: Jobs<'a>) -> Self {
        self.jobs = Some(jobs);
        self
    }

    /// The cursors' well (decision 104; `docs/gui.md`, The Toolbar), drawn where
    /// [`ToolbarEntry::Cursors`] stands, by default centred between two flexible spaces,
    /// a group's gap before it at least. It never folds: the buttons fold before it, and
    /// the empty panel left to move the window by is counted on both sides of it
    /// together. It is no empty area: a press on it never moves the window. What it
    /// reports comes back as [`ToolbarAction::Cursors`].
    pub fn cursors(mut self, well: CursorWell<'a>) -> Self {
        self.cursors = Some(well);
        self
    }

    /// » drawn at rest whatever the pointer does, never greyed, and opening nothing, its
    /// list left open closing: the Toolbar under a task inside the main window (decision
    /// 114), whose buttons the caller draws at rest ([`ToolbarButton::at_rest`]) and whose
    /// well too ([`CursorWell::at_rest`]).
    pub fn at_rest(mut self, at_rest: bool) -> Self {
        self.at_rest = at_rest;
        self
    }

    /// The Update button (decision 149; [`UpdateButton`]) while an update waits, at the
    /// panel's end after the guards, no entry of the list, and under » last of all. Its
    /// press comes back as [`ToolbarAction::Update`], Release Notes in its tooltip as
    /// [`ToolbarAction::UpdateNotes`].
    pub fn update(mut self, update: Option<UpdateButton>) -> Self {
        self.update = update;
        self
    }

    /// The keys that run `action`, in the platform's spelling (`Ctrl+E`), for its tooltip;
    /// the app's actions registry handles them.
    pub fn shortcut(mut self, action: ToolbarAction, keys: &'a str) -> Self {
        self.shortcuts.push((action, keys));
        self
    }

    /// Draws the window's caption buttons at the end of `bar`, where asked for: what was
    /// pressed, and their rectangles.
    fn captions(&self, ui: &mut Ui, bar: Rect) -> (Option<ToolbarAction>, Vec<Rect>) {
        let mut action = None;
        let mut captions = Vec::new();
        let Some(style) = self.caption_buttons else {
            return (action, captions);
        };
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let (icon, middle) = if self.maximised {
            (Icon::Restore, "window-restore")
        } else {
            (Icon::Maximise, "window-maximise")
        };
        let buttons = [
            (
                Icon::Minimise,
                "window-minimise",
                false,
                ToolbarAction::Minimise,
            ),
            (icon, middle, false, ToolbarAction::MaximiseOrRestore),
            (Icon::Close, "window-close", true, ToolbarAction::Close),
        ];
        for ((icon, id, close, done), rect) in buttons.into_iter().zip(style.buttons(bar, &t)) {
            let button = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                caption_button(ui, icon, &tr(&ctx, id), close, style, &t)
            });
            captions.push(rect);
            if button.inner.clicked() {
                action = Some(done);
            }
        }
        (action, captions)
    }

    /// Puts the panel into its edit state, as the Toolbar's customise mode draws it
    /// (decision 92; [`Customising`]): every entry drawn enabled and at rest on a plate, on
    /// one line that never folds, Done at its end, what the person does reported as
    /// [`ToolbarAction::Edit`]. No part of it moves the window; the caption buttons still
    /// report.
    pub fn customising(mut self, customising: Customising) -> Self {
        self.customising = Some(customising);
        self
    }

    /// Whether the list holds `entry`.
    fn lists(&self, entry: &ToolbarEntry) -> bool {
        self.entries.contains(entry)
    }

    /// The overflow's steps, from nothing folded to all that folds (decision 92), the same
    /// with labels or without: the fixed spaces narrow to 8 points, then go one at a time
    /// from the end; the buttons go under » one at a time ([`Toolbar::fold_order`]);
    /// the status words fold; then the buttons that fold last, Undo and Redo,
    /// together; and last the Update button.
    fn steps(&self) -> Vec<Fold> {
        let spaces = (self.entries.iter())
            .filter(|entry| **entry == ToolbarEntry::Space)
            .count();
        let mut fold = Fold::default();
        let mut steps = vec![fold];
        fold.narrow = true;
        steps.push(fold);
        for _ in 0..spaces {
            fold.spaces += 1;
            steps.push(fold);
        }
        for _ in self.fold_order() {
            fold.actions += 1;
            steps.push(fold);
        }
        fold.status = true;
        steps.push(fold);
        fold.last = true;
        steps.push(fold);
        if self.update.is_some() {
            fold.update = true;
            steps.push(fold);
        }
        steps
    }

    /// The buttons that go under » before the status words fold, by their place in the
    /// list, in the order they go: in reverse reading order across the whole panel, the
    /// end's group first, and within each group between flexible spaces those that fold
    /// first, a tool's items, before the rest.
    fn fold_order(&self) -> Vec<usize> {
        let mut order = Vec::new();
        let mut end = self.entries.len();
        while end > 0 {
            let start = (self.entries[..end].iter())
                .rposition(|entry| *entry == ToolbarEntry::FlexibleSpace)
                .map_or(0, |at| at + 1);
            for first in [true, false] {
                let group = (self.entries[start..end].iter().enumerate().rev()).filter_map(
                    |(at, entry)| match entry {
                        ToolbarEntry::Button(b) if !b.last && b.first == first => Some(start + at),
                        _ => None,
                    },
                );
                order.extend(group);
            }
            end = start.saturating_sub(1);
        }
        order
    }

    /// Whether each entry has gone at `fold`, by its place in the list: a button under »,
    /// or a fixed space removed.
    fn folded(&self, fold: Fold) -> Vec<bool> {
        let mut folded: Vec<bool> = (self.entries.iter())
            .map(|entry| matches!(entry, ToolbarEntry::Button(b) if b.last && fold.last))
            .collect();
        for at in self.fold_order().into_iter().take(fold.actions) {
            folded[at] = true;
        }
        let spaces = (self.entries.iter().enumerate().rev())
            .filter(|(_, entry)| **entry == ToolbarEntry::Space)
            .take(fold.spaces);
        for (at, _) in spaces {
            folded[at] = true;
        }
        folded
    }

    /// The buttons under » at `fold`, in the list's order.
    fn under_more(&self, fold: Fold) -> Vec<&ToolbarButton> {
        (self.entries.iter().zip(self.folded(fold)))
            .filter_map(|(entry, folded)| match entry {
                ToolbarEntry::Button(button) if folded => Some(button),
                _ => None,
            })
            .collect()
    }

    /// Whether each entry is gone at `fold`, `well` the cursors' well given, by its place in
    /// the list: a button under », a fixed space removed, and a fixed space [`arrange`] skips,
    /// one with no entry drawn on a side of it before a flexible space, the menu button
    /// counting before the first.
    ///
    /// [`arrange`]: Toolbar::arrange
    fn dropped(&self, fold: Fold, well: bool) -> Vec<bool> {
        let mut gone = self.folded(fold);
        let shows = |at: usize| {
            !gone[at]
                && match &self.entries[at] {
                    ToolbarEntry::Cursors => well,
                    ToolbarEntry::Jobs => self.jobs.is_some(),
                    _ => true,
                }
        };
        let drawn: Vec<bool> = (0..self.entries.len()).map(shows).collect();
        let item = |at: usize| drawn[at] && self.entries[at] != ToolbarEntry::Space;
        let flexible = |at: &usize| self.entries[*at] != ToolbarEntry::FlexibleSpace;
        for at in 0..self.entries.len() {
            if self.entries[at] != ToolbarEntry::Space || !drawn[at] {
                continue;
            }
            let before = (0..at).rev().take_while(flexible).any(item)
                || (self.menu && (0..at).all(|at| flexible(&at)));
            let after = (at + 1..self.entries.len()).take_while(flexible).any(item);
            gone[at] = !(before && after);
        }
        gone
    }

    /// What the panel draws at `fold`, `well` the cursors' well given, in order: the menu
    /// button first where the menus are drawn here, the entries that show, a fixed space
    /// only between two of them with no flexible space between, and », where any button is
    /// under it, last, after whatever is drawn.
    fn arrange(&self, fold: Fold, well: bool) -> Vec<Drawn<'_>> {
        let folded = self.folded(fold);
        let menu = self.menu.then_some(Drawn::Menu);
        let listed = (self.entries.iter().zip(&folded)).filter_map(|(entry, folded)| match entry {
            _ if *folded => None,
            ToolbarEntry::Button(button) => Some(Drawn::Button(button)),
            ToolbarEntry::Space => Some(Drawn::Space),
            ToolbarEntry::FlexibleSpace => Some(Drawn::Flexible),
            ToolbarEntry::Cursors => well.then_some(Drawn::Cursors),
            ToolbarEntry::Jobs => self.jobs.is_some().then_some(Drawn::Jobs),
            ToolbarEntry::SaveState => Some(Drawn::Save),
        });
        let shown: Vec<Drawn> = menu.into_iter().chain(listed).collect();
        let item = |d: &&Drawn| !matches!(d, Drawn::Space);
        let within = |d: &&Drawn| **d != Drawn::Flexible;
        let mut drawn: Vec<Drawn> = Vec::new();
        for (at, d) in shown.iter().enumerate() {
            if *d == Drawn::Space {
                let before = shown[..at]
                    .iter()
                    .rev()
                    .take_while(within)
                    .any(|d| item(&d));
                let after = shown[at + 1..].iter().take_while(within).any(|d| item(&d));
                if !(before && after) {
                    continue;
                }
            }
            drawn.push(*d);
        }
        let hidden = (self.entries.iter().zip(&folded))
            .any(|(entry, folded)| *folded && matches!(entry, ToolbarEntry::Button(_)));
        if hidden || (fold.update && self.update.is_some()) {
            drawn.push(Drawn::More);
        }
        drawn
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the Toolbar's drawing and its input, in the order egui needs them"
    )]
    pub fn show(mut self, ui: &mut Ui) -> Option<ToolbarAction> {
        let mut well = self.cursors.take();
        let t = theme(ui.ctx());
        let ctx = ui.ctx().clone();
        let (bar, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), Toolbar::height(&t, self.labels)),
            Sense::hover(),
        );
        let toolbar_name = tr(&ctx, "toolbar");
        response.widget_info(|| WidgetInfo::labeled(Role::Toolbar, true, &toolbar_name));
        ui.painter().rect_filled(bar, 0.0, t.colors.surface);
        ui.painter().hline(
            bar.x_range(),
            bar.bottom() - t.shape.separator_width / 2.0,
            Stroke::new(t.shape.separator_width, t.colors.separator),
        );
        let mut action = None;
        // Every control's rectangle, enabled or not: none of them is an empty area.
        let mut controls = Vec::new();
        let mut pressed = |response: egui::Response| {
            controls.push(response.rect);
            response.clicked()
        };
        let shortcuts = &self.shortcuts;
        let keys = |action: ToolbarAction| {
            shortcuts
                .iter()
                .find(|(a, _)| *a == action)
                .map(|(_, keys)| *keys)
        };
        let mut inner = bar.shrink2(vec2(t.spacing.m, 0.0));
        inner.min.x = bar.min.x + self.start_inset.max(t.spacing.m);
        // The caption buttons take the panel's end, a group's gap before them.
        if let Some(style) = self.caption_buttons {
            inner.max.x = bar.max.x - style.width(&t) - t.spacing.xl;
        }

        // The save state's slot, at its widest form at each fold, Saving… or the warning,
        // whatever it shows, so a save never moves the fold, the spinner or anything else.
        let saving = SaveSlot::measure(ui);
        // The guards (decision 92): a part the list leaves out that still has something to
        // say shows at the end, after the list: a failed write, then before it the spinner
        // while a failed job is left.
        let save_guard = !self.lists(&ToolbarEntry::SaveState);
        let jobs_guard = !self.lists(&ToolbarEntry::Jobs)
            && (self.jobs.as_ref()).is_some_and(|jobs| jobs.failed());
        let failed = matches!(self.saved, SaveState::Failed(_));
        let guard_save = |fold: Fold| {
            let shows = save_guard && failed;
            if shows {
                saving.width(fold.status)
            } else {
                0.0
            }
        };
        let guard_jobs = if jobs_guard {
            t.sizes.toolbar_button
        } else {
            0.0
        };
        // The room the guards take after the list, the save warning `save` wide and the
        // spinner `jobs`: a group's gap before them, and one between them.
        let guards = |save: f32, jobs: f32, update: f32| {
            let apart = if save > 0.0 && jobs > 0.0 {
                t.spacing.m
            } else {
                0.0
            };
            let room = save + jobs + apart;
            let room = match (room > 0.0, update > 0.0) {
                (true, true) => room + t.spacing.m + update,
                (false, true) => update,
                _ => room,
            };
            if room > 0.0 { room + t.spacing.m } else { 0.0 }
        };
        // The Update button, after the guards, until it is under ».
        let update_width = (self.update.as_ref()).map_or(0.0, |_| update::width(ui));
        let update_at = |fold: Fold| if fold.update { 0.0 } else { update_width };
        // Where the list ends at `fold`: before the guards and the button that show.
        let list_end =
            |fold: Fold| inner.max.x - guards(guard_save(fold), guard_jobs, update_at(fold));

        let labelled = self.labels;
        let width = |drawn: Drawn, fold: Fold| match drawn {
            Drawn::Menu => self.menu_style.width(&t),
            Drawn::Button(button) if labelled => {
                Labelled::of(ui, button).width + button.chevron_width(ui.ctx(), true)
            }
            Drawn::Button(button) => ACTION + button.chevron_width(ui.ctx(), false),
            Drawn::Jobs | Drawn::More => t.sizes.toolbar_button,
            Drawn::Space if fold.narrow => t.spacing.m,
            Drawn::Space => t.spacing.xl,
            Drawn::Flexible => 0.0,
            Drawn::Cursors => well.as_ref().map_or(0.0, |well| well.width(ui)),
            Drawn::Save => saving.width(fold.status),
        };
        // Between two neighbours ([`between`]).
        let between = |a: Drawn, b: Drawn| between(&t, a, b);
        // The room `drawn` takes but for the flexible spaces' shares.
        let taken = |drawn: &[Drawn], fold: Fold| {
            let widths: f32 = drawn.iter().map(|d| width(*d, fold)).sum();
            let gaps: f32 = drawn.windows(2).map(|w| between(w[0], w[1])).sum();
            widths + gaps
        };
        // The room `drawn` needs at `fold` with the empty panel: the cursors' well after a
        // flexible space asks for a group's gap of it.
        let needs = |drawn: &[Drawn], fold: Fold| {
            let after_flexible = drawn
                .windows(2)
                .any(|w| w == [Drawn::Flexible, Drawn::Cursors]);
            let well_gap = if after_flexible { t.spacing.xl } else { 0.0 };
            taken(drawn, fold) + well_gap + EMPTY
        };

        // How far to fold: the first step whose entries leave the empty panel, measured at
        // the current scale and language as egui lays them out. A step before the last
        // frame's needs room to spare.
        let id = response.id.with("fold");
        let last = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
        let steps = self.steps();
        let all = steps[steps.len() - 1];
        let (step, fold) = (steps.iter().copied().enumerate())
            .find(|&(step, fold)| {
                let spare = if step < last { SPARE } else { 0.0 };
                needs(&self.arrange(fold, well.is_some()), fold) + spare
                    <= list_end(fold) - inner.min.x
            })
            .unwrap_or((steps.len() - 1, all));
        ui.data_mut(|d| d.insert_temp(id, step));
        // The least width for what never folds: everything that folds folded, the guards
        // as if they showed, and the room outside the list, the start's margin or inset and
        // the end's margin or the caption buttons.
        let save = if save_guard { saving.width(true) } else { 0.0 };
        let jobs = if !self.lists(&ToolbarEntry::Jobs) && self.jobs.is_some() {
            t.sizes.toolbar_button
        } else {
            0.0
        };
        let outside =
            (inner.min.x - bar.min.x) + (bar.max.x - inner.max.x) + guards(save, jobs, 0.0);
        let least = needs(&self.arrange(all, well.is_some()), all) + outside;
        ctx.data_mut(|d| d.insert_temp(least_width_id(), least.ceil()));
        // At rest, what the edit state kept goes.
        if self.customising.is_none() {
            edit::rest(&ctx, response.id);
        }
        // Customised, the panel never folds: it draws every entry on one line that scrolls,
        // marking what the fold at rest would take at this width.
        if let Some(customising) = self.customising.take() {
            // No spinner stands where it would at rest: nothing hangs from it, unless a guard shows.
            ctx.data_mut(|d| {
                d.remove::<Rect>(jobs_anchor_id());
                d.remove::<Anchors>(anchors_id());
            });
            let folded = self.dropped(fold, well.is_some());
            let more = self.arrange(fold, well.is_some()).last() == Some(&Drawn::More);
            let frame = edit::Frame {
                bar,
                inner,
                response,
                saving,
                folded,
                more,
                guards: (save_guard && failed, jobs_guard),
            };
            return edit::show(&self, customising, well, ui, frame);
        }
        let mut drawn = self.arrange(fold, well.is_some());
        // » stands at the panel's end, with or without a flexible space, after the guards
        // where they show.
        let mut guards_end = inner.max.x;
        let mut more_last = None;
        if drawn.last() == Some(&Drawn::More) {
            drawn.pop();
            let more_gap = drawn.last().map_or(0.0, |d| between(*d, Drawn::More));
            guards_end -= t.sizes.toolbar_button + more_gap;
            more_last = Some((
                Drawn::More,
                inner.max.x - t.sizes.toolbar_button,
                t.sizes.toolbar_button,
            ));
        }

        // Where each entry goes: those before the first flexible space from the start,
        // those after the last to the end, and each run between two flexible spaces after
        // its share of the room left, its centre on a whole point, so the cursors' well
        // between two stands in the middle of the room between its neighbours.
        let end = list_end(fold) - (inner.max.x - guards_end);
        let runs: Vec<&[Drawn]> = drawn.split(|d| *d == Drawn::Flexible).collect();
        let flexible = runs.len() - 1;
        let share = ((end - inner.min.x - taken(&drawn, fold)) / flexible.max(1) as f32).max(0.0);
        let mut placed: Vec<(Drawn, f32, f32)> = Vec::new();
        let mut x = inner.min.x;
        for (at, run) in runs.iter().enumerate() {
            let run_width = taken(run, fold);
            if at > 0 && at == flexible {
                x = end - run_width;
            } else if at > 0 {
                x = (x + share + run_width / 2.0).round() - run_width / 2.0;
            }
            for (i, d) in run.iter().enumerate() {
                if i > 0 {
                    x += between(run[i - 1], *d);
                }
                let w = width(*d, fold);
                placed.push((*d, x, w));
                x += w;
            }
        }
        placed.extend(more_last);
        let room =
            |x: f32, w: f32| Rect::from_min_max(pos2(x, inner.top()), pos2(x + w, inner.bottom()));
        // The Update button stands at the end, before », the guards before it.
        let update_room = (update_at(fold) > 0.0).then(|| {
            let rect = room(guards_end - update_width, update_width);
            guards_end -= update_width + t.spacing.m;
            rect
        });

        // Where each entry drawn stands, by its place in the list, for the toolbar menu
        // asked for on it; and the menu asked for from the keys on a focused button. The
        // menu button has none: it is no entry.
        let entry_of = |d: Drawn| {
            (self.entries.iter()).position(|entry| match (d, entry) {
                (Drawn::Button(drawn), ToolbarEntry::Button(listed)) => drawn.id == listed.id,
                (Drawn::Cursors, ToolbarEntry::Cursors)
                | (Drawn::Jobs, ToolbarEntry::Jobs)
                | (Drawn::Save, ToolbarEntry::SaveState) => true,
                _ => false,
            })
        };
        let mut items: Vec<(Option<usize>, Rect)> = Vec::new();
        let mut keyed = None;
        // The entries drawn that can take the focus, by their places in the list.
        let mut focusable: Vec<(Option<usize>, Id)> = Vec::new();
        let mut menu_rect = None;
        // The buttons' chevrons, which take a Control-click on the Mac as their own.
        let mut chevrons = Vec::new();
        let mut well_rect = None;
        let mut jobs_rect = None;
        let mut more_rect = None;
        let mut more_at = None;
        let mut anchors = Anchors {
            buttons: Vec::new(),
            more: None,
            end: Rect::from_min_max(
                pos2(inner.max.x, bar.top()),
                pos2(inner.max.x, bar.bottom()),
            ),
        };
        for (d, x, w) in placed {
            let rect = room(x, w);
            if let Drawn::Button(button) = d {
                items.push((entry_of(d), rect));
                anchors.buttons.push((button.id, rect));
            }
            let builder = |salt: &str| UiBuilder::new().id_salt(salt).max_rect(rect);
            let left = |salt: &str| builder(salt).layout(Layout::left_to_right(Align::Center));
            let right = |salt: &str| builder(salt).layout(Layout::right_to_left(Align::Center));
            match d {
                Drawn::Menu => {
                    menu_rect = Some(rect);
                    ui.scope_builder(left("menu button"), |ui| {
                        let (button, press) =
                            menu_button(ui, self.menu_style, keys(ToolbarAction::Menu));
                        if menu_asked(&ctx, &button) {
                            keyed = Some(keyed_menu(entry_of(d), &button));
                        }
                        focusable.push((entry_of(d), button.id));
                        pressed(button);
                        match press {
                            Some(MenuPress::Open) => action = Some(ToolbarAction::Menu),
                            Some(MenuPress::Close) => popup::close(&ctx, Toolbar::menu_popup()),
                            None => {}
                        }
                    });
                }
                Drawn::Button(button) => {
                    let done = ToolbarAction::Button(button.id);
                    let (response, list) = ui
                        .scope_builder(left(button.id), |ui| {
                            let face = if labelled {
                                Labelled::of(ui, button).show(ui, bar, keys(done))
                            } else {
                                let icon = icon_button(button.icon, &button.name, keys(done))
                                    .size(ACTION)
                                    .icon_size(action_icon(button.icon))
                                    .stroke(ACTION_STROKE)
                                    .enabled(button.enabled);
                                let icon = if button.at_rest {
                                    icon.state(ButtonState::Rest)
                                } else {
                                    icon
                                };
                                let head = button.reason_and_name();
                                let icon = match &head {
                                    Some(head) => icon.tip(head),
                                    None => icon,
                                };
                                let lines = button.tip_lines();
                                let icon = match &lines {
                                    Some(lines) => icon.tip_line(lines),
                                    None => icon,
                                }
                                .dot(button.dot.is_some());
                                match button.toggled {
                                    Some(on) => icon.toggled(on).neutral(),
                                    None => icon,
                                }
                                .show(ui)
                            };
                            // Its list's chevron, against its icon.
                            let list = button.list.as_ref().map(|list| {
                                let (rect, middle) = chevron_place(ui, bar, face.rect, labelled);
                                list_chevron(ui, button, list, &face, rect, middle)
                            });
                            (face, list)
                        })
                        .inner;
                    if let Some(description) = button.description() {
                        ctx.accesskit_node_builder(response.id, |node| {
                            node.set_description(description);
                        });
                    }
                    if menu_asked(&ctx, &response) {
                        keyed = Some(keyed_menu(entry_of(d), &response));
                    }
                    if button.enabled {
                        focusable.push((entry_of(d), response.id));
                    }
                    if pressed(response) {
                        action = Some(done);
                    }
                    if let Some((chevron, chosen)) = list {
                        if menu_asked(&ctx, &chevron) {
                            keyed = Some(keyed_menu(entry_of(d), &chevron));
                        }
                        chevrons.push(chevron.rect);
                        // Its press opens its list; it is no empty area either.
                        let _ = pressed(chevron);
                        if let Some(id) = chosen {
                            action = Some(ToolbarAction::Button(id));
                        }
                    }
                }
                // » is drawn after the guards, last as it stands.
                Drawn::More => more_at = Some(rect),
                Drawn::Cursors => {
                    let Some(well) = well.take() else {
                        continue;
                    };
                    let rect = Rect::from_center_size(
                        pos2(rect.center().x, bar.center().y),
                        vec2(w, t.sizes.cursor_well),
                    );
                    let drawn = ui.scope_builder(
                        UiBuilder::new()
                            .id_salt("cursors")
                            .max_rect(rect)
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| well.show(ui),
                    );
                    if let Some(chosen) = drawn.inner {
                        action = Some(ToolbarAction::Cursors(chosen));
                    }
                    // Its Tab stop, the chosen cursor's face or the first, takes the focus
                    // asked for as a button does: the one target of the well that can.
                    let stop = ctx.viewport(|v| {
                        (v.this_pass.widgets.get_layer(ui.layer_id()))
                            .find(|w| {
                                w.enabled && w.sense.is_focusable() && rect.contains_rect(w.rect)
                            })
                            .map(|w| w.id)
                    });
                    if let Some(stop) = stop {
                        focusable.push((entry_of(d), stop));
                    }
                    // The menu keys on a focused face or chevron ask for the menu on the
                    // well, as on a button.
                    let focused = ctx.memory(|m| m.focused()).and_then(|id| {
                        let face = ctx.viewport(|v| v.this_pass.widgets.get(id).copied())?;
                        rect.contains_rect(face.rect).then_some(face)
                    });
                    if let Some(face) = focused
                        && menu_asked_of(&ctx, face.id, true)
                    {
                        keyed = Some(ToolbarMenu {
                            entry: entry_of(d),
                            at: face.rect.left_bottom(),
                            opener: Some(face.id),
                        });
                    }
                    items.push((entry_of(d), rect));
                    well_rect = Some(rect);
                }
                Drawn::Jobs => {
                    let Some(jobs) = self.jobs else {
                        continue;
                    };
                    jobs_rect = Some(rect);
                    ui.scope_builder(right("jobs"), |ui| {
                        if let Some(spinner) = jobs.spinner(ui) {
                            if menu_asked(&ctx, &spinner) {
                                keyed = Some(keyed_menu(entry_of(d), &spinner));
                            }
                            focusable.push((entry_of(d), spinner.id));
                            items.push((entry_of(d), spinner.rect));
                            if pressed(spinner) {
                                action = Some(ToolbarAction::Jobs);
                            }
                        }
                    });
                }
                Drawn::Save => {
                    let save = ui.scope_builder(right("save state"), |ui| {
                        saving.show(ui, self.saved, fold.status, true)
                    });
                    if let Some(button) = save.inner {
                        items.push((entry_of(d), button.rect));
                        if pressed(button) {
                            action = Some(ToolbarAction::NotSaved);
                        }
                    }
                }
                Drawn::Space | Drawn::Flexible => {}
            }
        }

        // The guards, after the list in the focus order as they stand: the spinner's, then
        // the save state's at the end before », its live region kept, shown or not.
        if let Some(jobs) = self.jobs.filter(|_| jobs_guard) {
            let save = guard_save(fold);
            let at = guards_end - save - if save > 0.0 { t.spacing.m } else { 0.0 };
            let rect = room(at - t.sizes.toolbar_button, t.sizes.toolbar_button);
            jobs_rect = Some(rect);
            ui.scope_builder(
                UiBuilder::new()
                    .id_salt("jobs")
                    .max_rect(rect)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    if let Some(spinner) = jobs.spinner(ui)
                        && pressed(spinner)
                    {
                        action = Some(ToolbarAction::Jobs);
                    }
                },
            );
        }
        ctx.data_mut(|d| match jobs_rect {
            Some(rect) => {
                d.insert_temp(jobs_anchor_id(), rect);
            }
            None => d.remove::<Rect>(jobs_anchor_id()),
        });
        if save_guard {
            let width = guard_save(fold);
            let save = ui.scope_builder(
                UiBuilder::new()
                    .id_salt("save state")
                    .max_rect(room(guards_end - width, width))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| saving.show(ui, self.saved, fold.status, false),
            );
            if let Some(button) = save.inner
                && pressed(button)
            {
                action = Some(ToolbarAction::NotSaved);
            }
        }
        // The Update button, after the guards in the focus order and before ».
        if let (Some(button), Some(rect)) = (&self.update, update_room) {
            let response = ui.scope_builder(
                UiBuilder::new()
                    .id_salt("update")
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| update::show(ui, button, rect),
            );
            let (response, notes) = response.inner;
            if menu_asked(&ctx, &response) {
                keyed = Some(keyed_menu(None, &response));
            }
            if pressed(response) {
                action = Some(ToolbarAction::Update);
            } else if notes {
                action = Some(ToolbarAction::UpdateNotes);
            }
        }
        // » last, after the guards, in the focus order as it stands.
        if let Some(rect) = more_at {
            let left = UiBuilder::new()
                .id_salt("more")
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center));
            let hidden = self.under_more(fold);
            let at_rest = self.at_rest;
            let chosen = ui
                .scope_builder(left, |ui| {
                    let name = tr(&ctx, "toolbar-more");
                    let mut more =
                        IconButton::new(Icon::ToolbarMore, &name).size(t.sizes.toolbar_button);
                    if at_rest {
                        more = more.state(ButtonState::Rest);
                    }
                    let more = more.show(ui);
                    pressed(more.clone());
                    more_rect = Some(more.rect);
                    anchors.more = Some(more.rect);
                    if at_rest {
                        popup::close(ui.ctx(), popup::button_menu(more.id));
                        return None;
                    }
                    // Each with its keys, and disabled where it can't run. Screen
                    // readers hear its name, and the keys as its shortcut, as on
                    // every control.
                    pull_down(ui, &more, &name, || {
                        let update = (fold.update).then_some(self.update.as_ref()).flatten();
                        let update = update.map(|button| {
                            let word = update::word(ui.ctx());
                            popup::Item::new(update::ID, word).tip(button.tip()).into()
                        });
                        (hidden.iter())
                            .map(|button| {
                                // An item given entries for » ([`ToolbarButton::menu`]) is a submenu.
                                if let Some(menu) = &button.menu {
                                    let name = button.in_menu();
                                    let entries = menu.entries.clone();
                                    return popup::Submenu::new(button.id, name, entries).into();
                                }
                                let mut item = popup::Item::new(button.id, button.in_menu())
                                    .enabled(button.enabled);
                                if let Some(on) = button.toggled {
                                    item = item.checked(on);
                                }
                                if let Some(description) = button.description() {
                                    item = item.tip(description);
                                }
                                match keys(ToolbarAction::Button(button.id)) {
                                    Some(keys) => item.shortcut(keys),
                                    None => item,
                                }
                                .into()
                            })
                            .chain(update)
                            .collect()
                    })
                })
                .inner;
            if chosen.as_deref() == Some(update::ID) {
                action = Some(ToolbarAction::Update);
            }
            // A button, or an item of one's list, by its id.
            let chosen = chosen.and_then(|chosen| {
                hidden.iter().find_map(|b| {
                    let ids = b.menu.iter().flat_map(|menu| menu.ids.iter().copied());
                    std::iter::once(b.id).chain(ids).find(|id| *id == chosen)
                })
            });
            if let Some(id) = chosen {
                action = Some(ToolbarAction::Button(id));
            }
        }
        ctx.data_mut(|d| d.insert_temp(anchors_id(), anchors));
        // At the very end: the window's caption buttons, after everything else in the focus
        // order too, each in its own place, the panel round them empty.
        let (caption, captions) = self.captions(ui, bar);
        controls.extend(captions.iter().copied());
        if caption.is_some() {
            action = caption;
        }
        // The well is no empty area, between its buttons too.
        controls.extend(well_rect);
        // Where the panel is the title bar, what the system's hit testing needs of it.
        if self.title_bar {
            let margin = ui.style().interaction.interact_radius;
            HitAreas {
                bar,
                controls: controls.iter().map(|rect| rect.expand(margin)).collect(),
                maximise: captions.get(1).copied(),
            }
            .keep(&ctx);
        }
        // The focus asked for, on the first of those entries that can take it.
        let wanted = (self.focus.iter()).find_map(|at| {
            let found = focusable.iter().find(|(entry, _)| *entry == Some(*at));
            found.map(|(_, id)| *id)
        });
        if let Some(id) = wanted {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        // The toolbar menu, asked for on whatever is under the pointer or from the keys,
        // in place of a press its Control-click on the Mac made; never on the caption
        // buttons, which are the platform's, nor a Control-click on », the well or a
        // button's chevron, whose list that click opens.
        // Where the panel is the title bar, a right-click on the menu button is the window's
        // menu, as on a title bar's icon; its keys still ask for the toolbar menu.
        let mut window_menu = false;
        let menu = keyed.or_else(|| {
            let (at, control) = menu_click(ui, bar)?;
            let owns = |rect: Option<Rect>| rect.is_some_and(|r| r.contains(at));
            let caption = captions.iter().any(|r| r.contains(at));
            let chevron = chevrons.iter().any(|r: &Rect| r.contains(at));
            if caption || (control && (owns(more_rect) || owns(well_rect) || chevron)) {
                return None;
            }
            if self.title_bar && !control && owns(menu_rect) {
                window_menu = true;
                return None;
            }
            let entry = items.iter().find(|(_, rect)| rect.contains(at));
            let entry = entry.and_then(|(entry, _)| *entry);
            Some(ToolbarMenu {
                entry,
                at,
                opener: None,
            })
        });
        if menu.is_some() || window_menu {
            touch::take(&ctx, Secondary::Menu);
        }
        if let Some(menu) = menu {
            action = Some(ToolbarAction::ContextMenu(menu));
        } else if window_menu {
            action = Some(ToolbarAction::WindowMenu);
        }
        if self.title_bar {
            action = action.or_else(|| title_bar_gesture(ui, bar, response.id, &controls));
        }
        // What follows starts under the panel, whatever its last part left.
        ui.advance_cursor_after_rect(bar);
        action
    }
}

/// The room between two neighbours drawn: a space or a flexible space is the whole room
/// between them; the menu button stands a group's gap before the rest, the cursors' well one
/// after what it follows, and the spinner one before the save state.
fn between(t: &crate::Theme, a: Drawn, b: Drawn) -> f32 {
    let gap = t.spacing.xxs;
    match (a, b) {
        (Drawn::Space | Drawn::Flexible, _) | (_, Drawn::Space | Drawn::Flexible) => 0.0,
        (Drawn::Menu, _) => gap + t.spacing.s,
        (_, Drawn::Cursors) => t.spacing.xl,
        (Drawn::Jobs, Drawn::Save) => t.spacing.m,
        _ => gap,
    }
}

/// The save state's slot, where the list places it or, as a guard, at the end, measured at
/// the current scale and language: "Saving…" or the save warning, whichever is wider, with
/// its word or, folded, without.
struct SaveSlot {
    full: f32,
    folded: f32,
}

/// What the save state's live region last heard of, kept in egui's memory.
#[derive(Clone, Default)]
struct SaveHeard {
    /// Why the last write failed, while it is the open photo's.
    failed: Option<String>,
    said: String,
}

impl SaveSlot {
    fn measure(ui: &Ui) -> SaveSlot {
        let t = theme(ui.ctx());
        let word = |text: String| {
            let font = FontId::proportional(t.text.small);
            (ui.painter())
                .layout_no_wrap(text, font, t.colors.text_secondary)
                .size()
                .x
        };
        let sign = 2.0 * t.spacing.s + Icon::Warning.size();
        let warning = sign + t.spacing.xs + word(tr(ui.ctx(), "status-not-saved"));
        SaveSlot {
            full: word(tr(ui.ctx(), "status-saving")).max(warning),
            folded: word(ELLIPSIS.to_owned()).max(sign.max(Self::least_folded(ui.ctx()))),
        }
    }

    /// The least width of the save warning folded to its sign: none in Standard, where the
    /// sign's own width is its target; in Touch mode the Toolbar's square,
    /// `toolbar_button`, so it is a target 44 points wide at least (decision 94).
    fn least_folded(ctx: &egui::Context) -> f32 {
        match crate::mode(ctx) {
            crate::Mode::Standard => 0.0,
            crate::Mode::Touch => theme(ctx).sizes.toolbar_button,
        }
    }

    fn width(&self, folded: bool) -> f32 {
        if folded { self.folded } else { self.full }
    }

    /// Draws `state` at the right of `ui`, its word left out where `folded`, Saving… only
    /// where `saving` (a guard shows only a failed write), and keeps the live region in the
    /// tree. Returns the save warning's response, where it shows.
    fn show(
        &self,
        ui: &mut Ui,
        state: SaveState<'_>,
        folded: bool,
        saving: bool,
    ) -> Option<egui::Response> {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let words = translator(&ctx);
        let font = FontId::proportional(t.text.small);
        let because = |why: &str| {
            let mut args = Args::new();
            args.set("error", why);
            words.text_with("status-not-saved-reason", Some(&args))
        };
        let said = announce(ui, state, &because);
        let at = ui.next_widget_position();
        let button = match state {
            SaveState::None | SaveState::Saved => None,
            SaveState::Saving if !saving => None,
            SaveState::Saving => {
                let name = words.text("status-saving");
                let shown = if folded {
                    ELLIPSIS.to_owned()
                } else {
                    name.clone()
                };
                let galley = (ui.painter()).layout_no_wrap(shown, font, t.colors.text_secondary);
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter()
                    .galley(rect.min, galley, t.colors.text_secondary);
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
                response.tip(words.text("status-saving-tip"));
                None
            }
            SaveState::Failed(why) => {
                let name = words.text("status-not-saved");
                let galley = (!folded)
                    .then(|| (ui.painter()).layout_no_wrap(name.clone(), font, t.colors.warning));
                let sign = Icon::Warning.size();
                let word = galley.as_ref().map_or(0.0, |g| t.spacing.xs + g.size().x);
                let mut width = 2.0 * t.spacing.s + sign + word;
                if folded {
                    width = width.max(Self::least_folded(&ctx));
                }
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, t.sizes.toolbar_button), Sense::click());
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    if response.hovered() || response.is_pointer_button_down_on() {
                        painter.rect_filled(rect, t.shape.radius, t.colors.hover);
                    }
                    // Folded, the sign stands in the middle of its target.
                    let left = if folded {
                        rect.center().x - sign / 2.0
                    } else {
                        rect.left() + t.spacing.s
                    };
                    let icon = Rect::from_min_size(
                        pos2(left, rect.center().y - sign / 2.0),
                        Vec2::splat(sign),
                    );
                    Icon::Warning.paint(painter, icon, t.colors.warning);
                    if let Some(galley) = galley {
                        let at = pos2(
                            icon.right() + t.spacing.xs,
                            rect.center().y - galley.size().y / 2.0,
                        );
                        painter.galley(at, galley, t.colors.warning);
                    }
                    if response.has_focus() {
                        focus_ring(painter, rect, &t);
                    }
                }
                // Heard as a button named Not saved, the reason its description; its
                // tooltip says both.
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                ctx.accesskit_node_builder(response.id, |node| node.set_description(why));
                Some(response.tip(because(why)))
            }
        };
        // An assertive live region that takes no room, saying what `announce` keeps.
        let live = ui.interact(
            Rect::from_min_size(at, Vec2::ZERO),
            ui.scope_id().with("save live region"),
            Sense::hover(),
        );
        live.widget_info(|| WidgetInfo::labeled(Role::Status, true, &said));
        ctx.accesskit_node_builder(live.id, |node| node.set_live(Live::Assertive));
        button
    }
}

/// What the save state's live region says now: "Not saved: …" with the reason once a write
/// fails, "Saved" once one succeeds after a failure, kept until the next, so nothing is
/// heard on every save. A photo left with its write failed is the Viewer's to tell.
fn announce(ui: &Ui, state: SaveState<'_>, because: &dyn Fn(&str) -> String) -> String {
    let id = ui.scope_id().with("save heard");
    let mut heard: SaveHeard = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    match state {
        SaveState::Failed(why) => {
            if heard.failed.as_deref() != Some(why) {
                heard.said = because(why);
                heard.failed = Some(why.to_owned());
            }
        }
        SaveState::Saved => {
            if heard.failed.take().is_some() {
                heard.said = tr(ui.ctx(), "status-saved");
            }
        }
        SaveState::Saving => {}
        SaveState::None => heard.failed = None,
    }
    let said = heard.said.clone();
    ui.data_mut(|d| d.insert_temp(id, heard));
    said
}

/// The toolbar menu asked for from the keys on the focused `response`, the entry at `entry`:
/// under it, the focus going back to it as it closes.
fn keyed_menu(entry: Option<usize>, response: &egui::Response) -> ToolbarMenu {
    ToolbarMenu {
        entry,
        at: response.rect.left_bottom(),
        opener: Some(response.id),
    }
}

/// Where a right-click on the panel, `bar`, was let go this frame, as egui's context menus
/// open, or on the Mac a click with Control held (decision 91), and whether it was that
/// click, or where a finger's long press landed in Touch mode: on the panel, under no popup
/// over it, whatever is there.
fn menu_click(ui: &Ui, bar: Rect) -> Option<(Pos2, bool)> {
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let at = ui.input(|i| {
        let pointer = &i.pointer;
        // Control read from the button's coming up, as `context_click` reads it.
        let control = || {
            i.events.iter().any(|event| {
                matches!(event, egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                    ..
                } if modifiers.ctrl)
            })
        };
        let control = mac && pointer.button_clicked(egui::PointerButton::Primary) && control();
        let right = pointer.button_clicked(egui::PointerButton::Secondary);
        let at = (right || control).then(|| pointer.interact_pos()).flatten();
        at.map(|at| (at, control && !right))
    });
    let on_bar = |at: Pos2| bar.contains(at) && ui.ctx().layer_id_at(at) == Some(ui.layer_id());
    if let Some(at) = at {
        return on_bar(at.0).then_some(at);
    }
    // A finger's long press, the secondary press in Touch mode (decision 94), which the
    // caller takes where it opens a menu.
    let at = touch::long_press(ui.ctx()).filter(|at| on_bar(*at))?;
    Some((at, false))
}

/// Where the window's title bar was drawn this pass, in points, for the system's hit
/// testing (`docs/gui.md`, Windows' and Linux's frames; decision 39): the bar, every control
/// in it with egui's margin round it ([`egui::style::Interaction::interact_radius`]),
/// disabled ones included, which are no empty area, and the maximise button where the
/// caption buttons are drawn. The Toolbar keeps its own as it draws while it is the title
/// bar ([`Toolbar::title_bar`]), not while it is customised; another strip drawn as the
/// title bar, as the start window's, keeps its own ([`HitAreas::keep`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HitAreas {
    pub bar: Rect,
    pub controls: Vec<Rect>,
    pub maximise: Option<Rect>,
}

impl HitAreas {
    /// Keeps these as the title bar drawn in this pass.
    pub fn keep(self, ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(hit_areas_id(), (pass, self)));
    }

    /// The title bar drawn in this pass; None where none was.
    pub fn drawn(ctx: &egui::Context) -> Option<HitAreas> {
        let kept = ctx.data(|d| d.get_temp::<(u64, HitAreas)>(hit_areas_id()));
        kept.and_then(|(pass, areas)| (pass == ctx.cumulative_pass_nr()).then_some(areas))
    }
}

fn hit_areas_id() -> Id {
    Id::unique("apertrust-ui title bar hit areas")
}

/// What a press of the menu button asks for.
enum MenuPress {
    Open,
    /// Its menu is open, hung from it.
    Close,
}

fn menu_anchor_id() -> Id {
    Id::unique("apertrust-ui toolbar menu anchor")
}

/// Where each button stands as last drawn, », and the panel's end, for [`Toolbar::anchor`].
#[derive(Clone, Debug)]
struct Anchors {
    buttons: Vec<(&'static str, Rect)>,
    more: Option<Rect>,
    end: Rect,
}

fn anchors_id() -> Id {
    Id::unique("apertrust-ui toolbar anchors")
}

fn jobs_anchor_id() -> Id {
    Id::unique("apertrust-ui toolbar jobs anchor")
}

fn least_width_id() -> Id {
    Id::unique("apertrust-ui toolbar least width")
}

/// The menu button in `style`, with `keys` in its tooltip: a button that opens a menu,
/// drawn on while the menu hangs from it. Pressed, or given ↓ while focused, it asks for
/// the menu to open, or to close where it is open.
fn menu_button(
    ui: &mut Ui,
    style: MenuButtonStyle,
    keys: Option<&str>,
) -> (egui::Response, Option<MenuPress>) {
    let ctx = ui.ctx().clone();
    let t = theme(&ctx);
    // Where the button goes, the next in its row, as the menu was hung from it.
    let room = ui.available_rect_before_wrap();
    let centre = pos2(room.left() + style.width(&t) / 2.0, room.center().y);
    let open = popup::anchor(&ctx, Toolbar::menu_popup()).is_some_and(|a| a.contains(centre));
    let name = tr(&ctx, "toolbar-menu");
    let response = match style {
        MenuButtonStyle::Menu => icon_button(Icon::Menu, &name, keys)
            .size(t.sizes.toolbar_button)
            .open(open)
            .show(ui),
        MenuButtonStyle::Icon => app_icon_button(ui, &name, keys, open),
    };
    ctx.data_mut(|d| d.insert_temp(menu_anchor_id(), response.rect));
    // A button that opens a menu, never a toggle.
    ctx.accesskit_node_builder(response.id, |node| {
        node.clear_toggled();
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(open);
    });
    let down = !open
        && response.has_focus()
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
    if down {
        // egui's focus would move down too.
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    let press = match (response.clicked() || down, open) {
        (false, _) => None,
        (true, false) => Some(MenuPress::Open),
        (true, true) => Some(MenuPress::Close),
    };
    (response, press)
}

/// What the user did to the empty areas of the panel, `bar`, where it is the title bar: a
/// double-click, or a press there that has turned into a drag, reported
/// once a press. A press becomes a drag only once it has moved or been held, so a click
/// stays a click and two make a double-click.
///
/// Read from the pointer, not from a widget under the panel's controls, which would take
/// from each the margin within which egui gives a near press to the closest control: a
/// press within that margin is the control's, never the title bar's.
fn title_bar_gesture(ui: &Ui, bar: Rect, id: egui::Id, controls: &[Rect]) -> Option<ToolbarAction> {
    let margin = ui.style().interaction.interact_radius;
    let layer = ui.layer_id();
    // On the panel, under no popup over it, and off every control, a disabled one too.
    let is_empty = |at: Pos2| {
        bar.contains(at)
            && ui.ctx().layer_id_at(at) == Some(layer)
            && !controls
                .iter()
                .any(|control| control.expand(margin).contains(at))
    };
    let (pressed, down, dragging, double, at, origin) = ui.input(|i| {
        let pointer = &i.pointer;
        let down = pointer.primary_down();
        (
            pointer.primary_pressed(),
            down,
            down && pointer.is_decidedly_dragging(),
            pointer.button_double_clicked(egui::PointerButton::Primary),
            pointer.interact_pos(),
            pointer.press_origin(),
        )
    });
    // A new press may come without the last one's release, which the system's window
    // drag can swallow, so each press may report a move again.
    let reported = id.with("moved");
    if pressed || !down {
        ui.data_mut(|d| d.remove::<bool>(reported));
    }
    // A double-click's clicks are close together, egui counts them so, and each lands
    // where it was pressed.
    if double && at.is_some_and(is_empty) {
        return Some(ToolbarAction::TitleBarDoubleClick);
    }
    // egui lets go of a press's target once it moves, so where it began is asked of the
    // panel.
    if dragging
        && origin.is_some_and(is_empty)
        && !ui.data(|d| d.get_temp::<bool>(reported).unwrap_or(false))
    {
        ui.data_mut(|d| d.insert_temp(reported, true));
        return Some(ToolbarAction::MoveWindow);
    }
    None
}

/// One of the window's caption buttons in `style`, `icon` one of Windows' four glyphs,
/// which Linux's style draws as its own. On Windows, 46 points wide and as tall as `ui`
/// has room for: no corners, `hover` behind it under the pointer, or, for `close`, the
/// close button's red with its own icon colour, and the focus ring inside, since the
/// button meets the window's edges. On Linux, 24 points square, centred where the layout
/// puts it: nothing behind it at rest and its glyph in `text_secondary`, as the Toolbar's
/// icons rest; under the pointer a circle of `caption_plate_hover`, held down one of
/// `caption_plate_pressed`, the glyph on it in `text`; close the same, and the focus ring
/// round the circle. The Toolbar draws minimise, maximise and close with it, and the dialog host and
/// the start window their close where they draw the window's frame, a close alone kept
/// [`CaptionStyle::end_margin`] from the strip's end.
pub fn caption_button(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    close: bool,
    style: CaptionStyle,
    t: &crate::Theme,
) -> egui::Response {
    if style == CaptionStyle::Linux {
        return linux_caption_button(ui, style.glyph(icon), name, t);
    }
    let (rect, response) =
        ui.allocate_exact_size(vec2(CAPTION_BUTTON, ui.available_height()), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let lit = response.hovered() || response.is_pointer_button_down_on();
        // Above the panel's bottom line, which stays.
        let fill = rect.with_max_y(rect.max.y - t.shape.separator_width);
        let colour = if lit && close {
            painter.rect_filled(fill, 0.0, t.colors.close_hover);
            t.colors.text_on_close_hover
        } else {
            if lit {
                painter.rect_filled(fill, 0.0, t.colors.hover);
            }
            t.colors.text
        };
        let size = icon.size();
        icon.paint(
            painter,
            Rect::from_center_size(rect.center(), vec2(size, size)),
            colour,
        );
        if response.has_focus() {
            // The ring lies outside the rectangle it is given: here, inside the button.
            focus_ring(painter, rect.shrink(2.0), t);
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    response.tip(name)
}

/// [`caption_button`] in Linux's style, drawing `glyph`.
fn linux_caption_button(ui: &mut Ui, glyph: Icon, name: &str, t: &crate::Theme) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(t.sizes.caption_button), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (centre, radius) = (rect.center(), t.sizes.caption_button / 2.0);
        // At rest a step quieter, as the Toolbar's own icons rest; on its circle, `text`.
        let mut colour = t.colors.text;
        if response.is_pointer_button_down_on() {
            painter.circle_filled(centre, radius, t.colors.caption_plate_pressed);
        } else if response.hovered() {
            painter.circle_filled(centre, radius, t.colors.caption_plate_hover);
        } else {
            colour = t.colors.text_secondary;
        }
        let size = glyph.size();
        glyph.paint(
            painter,
            Rect::from_center_size(centre, vec2(size, size)),
            colour,
        );
        if response.has_focus() {
            focus_ring_round(painter, centre, radius, t);
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    response.tip(name)
}

/// A button with its word under its icon (decision 92, Labels), as the Tools panel's tab
/// names are set: `toolbar_item` high, more where its word needs it ([`item_height`]), centred in the taller panel, 9 points below its top
/// (in Standard's sizes 11 below the panel's), the icon in `text_secondary` in a 22-point
/// square, as the tabs' icons, so every word stands on one line, 4 points, then the word,
/// centred, at the caption size, Regular, in `text`. Otherwise an
/// icon button (decision 81): no plate, the icon `text_strong` under the pointer and, a
/// toggle, while on, as every Toolbar toggle's, `accent_text` held down, high contrast's
/// `button_edge` round it under the pointer, the focus ring after a key.
struct Labelled<'b> {
    button: &'b ToolbarButton,
    word: std::sync::Arc<egui::Galley>,
    /// As wide as its word or its icon, the wider, with 8 points at each side, and
    /// `toolbar_button` at least.
    width: f32,
}

impl<'b> Labelled<'b> {
    fn of(ui: &Ui, button: &'b ToolbarButton) -> Self {
        let t = theme(ui.ctx());
        let font = FontId::proportional(t.text.caption);
        let text = button.word().to_owned();
        // Its colour given as it is drawn.
        let word = (ui.painter()).layout_no_wrap(text, font, egui::Color32::PLACEHOLDER);
        let width =
            (word.size().x.max(ACTION_ICON) + 2.0 * t.spacing.m).max(t.sizes.toolbar_button);
        // A list's chevron inside its column, at its icon's right, the icon still centred
        // over its word ([`chevron_place`]).
        let width = if button.list.is_some() && chevron_inside(ui.ctx()) {
            width.max(ACTION_ICON + 2.0 * (t.sizes.cursor_chevron + t.spacing.s))
        } else {
            width
        };
        Labelled {
            button,
            word,
            width,
        }
    }

    /// Draws it at the start of `ui`, the panel being `bar`, with `keys` in its tooltip.
    fn show(self, ui: &mut Ui, bar: Rect, keys: Option<&str>) -> egui::Response {
        let t = theme(ui.ctx());
        let button = self.button;
        let enabled = button.enabled && ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let at = ui.available_rect_before_wrap().left();
        let rect = labelled_rect(&t, bar, at + self.width / 2.0, self.width);
        let response = ui.allocate_rect(rect, sense);
        if ui.is_rect_visible(rect) {
            let painter = &undimmed_painter(ui);
            let rest = button.at_rest.then_some(ButtonState::Rest);
            let touch = Touch::of(ui.ctx(), &response, enabled, rest);
            if touch.enabled && (touch.hovered || touch.pressed) && t.colors.button_edge.a() > 0 {
                painter.rect_stroke(
                    rect,
                    t.shape.radius,
                    Stroke::new(t.shape.hairline, t.colors.button_edge),
                    StrokeKind::Inside,
                );
            }
            let square = label_square(&t, bar, rect.center().x);
            let icon =
                Rect::from_center_size(square.center(), Vec2::splat(action_icon(button.icon)));
            // On, a toggle that is on: its filled icon, where it has one, in `text_strong`, as
            // every Toolbar toggle.
            let on = button.toggled == Some(true);
            let shape = if on {
                button.icon.filled()
            } else {
                button.icon
            };
            let lit = if on { On::Neutral } else { On::Off };
            shape.paint_stroked(painter, icon, colour(&t, touch, lit), ACTION_STROKE);
            if button.dot.is_some() {
                paint_dot(painter, icon.right_top(), &t);
            }
            let word = pos2(
                rect.center().x - self.word.size().x / 2.0,
                square.bottom() + LABEL_GAP,
            );
            let text = if enabled {
                t.colors.text
            } else {
                t.colors.text_disabled
            };
            painter.galley(word, self.word, text);
            paint_focus(painter, rect, t.shape.radius, touch, &t);
        }
        let (name, toggled) = (button.name.as_str(), button.toggled);
        response.widget_info(|| match toggled {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, name),
            None => WidgetInfo::labeled(Role::Button, enabled, name),
        });
        let head = button.reason_and_name();
        let head = head.as_deref().unwrap_or(name);
        let mut tip = match keys {
            Some(keys) => {
                report_shortcut(ui, response.id, keys);
                format!("{head} ({keys})")
            }
            None => head.to_owned(),
        };
        if let Some(lines) = button.tip_lines() {
            tip = format!("{tip}\n{lines}");
        }
        response.tip(tip)
    }
}

/// Whether a labelled button's list's chevron stands inside its column, at its icon's
/// right: in Standard mode. Touch mode's, 44 points wide, stands after the column.
fn chevron_inside(ctx: &egui::Context) -> bool {
    crate::mode(ctx) == crate::Mode::Standard
}

/// Where a button's list's chevron stands beside its face, `face`, in the panel `bar`,
/// `labelled` or not, and its icon's middle: `cursor_chevron` wide, right against the face
/// and as high; labelled in Standard mode, inside the face's column at its icon's right and
/// as high as the icon's row, the face keeping the rest of its column ([`chevron_inside`]).
fn chevron_place(ui: &Ui, bar: Rect, face: Rect, labelled: bool) -> (Rect, f32) {
    let t = theme(ui.ctx());
    let after = Rect::from_min_size(
        face.right_top(),
        vec2(t.sizes.cursor_chevron, face.height()),
    );
    if !labelled {
        return (after, face.center().y);
    }
    let square = label_square(&t, bar, face.center().x);
    let rect = if chevron_inside(ui.ctx()) {
        Rect::from_min_size(
            square.right_top(),
            vec2(t.sizes.cursor_chevron, square.height()),
        )
    } else {
        after
    };
    (rect, square.center().y)
}

/// `button`'s list's chevron (decision 92; [`ToolbarButton::list`]) in `rect`, beside its
/// face, `face` ([`chevron_place`]), its icon's middle at `middle` high, drawn as a cursor
/// group's: no plate, `text_strong` under the pointer and while its list is open, disabled
/// and at rest as the face. Registered after the face, so it takes the pointer where it
/// stands inside the face. Opens `list` as its pull-down, hung under the face's bottom so
/// it covers no word, a list left open as it is disabled or at rest closing; returns its
/// response and the id of the item chosen this frame, one of the list's.
fn list_chevron(
    ui: &Ui,
    button: &ToolbarButton,
    list: &OwnList,
    face: &egui::Response,
    rect: Rect,
    middle: f32,
) -> (egui::Response, Option<&'static str>) {
    let ctx = ui.ctx();
    let t = theme(ctx);
    let enabled = (button.enabled || button.list_always) && ui.is_enabled();
    let sense = if enabled && !button.at_rest {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, face.id.with("list"), sense);
    if !enabled || button.at_rest {
        popup::close(ctx, popup::button_menu(response.id));
    }
    // The face's word under the chevron is inside the list's anchor, where the popup keeps
    // itself open: any press on the face beside the chevron closes it, as a press
    // elsewhere on the face does, leaving the focus where it is.
    let press = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
    if let Some(Some(at)) = press
        && face.rect.contains(at)
        && !rect.contains(at)
    {
        popup::dismiss(ctx, popup::button_menu(response.id));
    }
    // Hung from the chevron's column down to the face's bottom.
    let mut anchor = response.clone();
    anchor.rect = rect.with_max_y(rect.bottom().max(face.rect.bottom()));
    let chosen = pull_down(ui, &anchor, &list.name, || list.entries.clone());
    let open = popup::is_open(ctx, popup::button_menu(response.id));
    let rest = button.at_rest.then_some(ButtonState::Rest);
    let touch = Touch::of(ctx, &response, enabled, rest);
    if ui.is_rect_visible(rect) {
        paint_chevron(&undimmed_painter(ui), rect, middle, touch, open, &t);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &list.name));
    let tip = match button.reason().filter(|_| !button.list_always) {
        Some(why) => format!("{why}\n{}", list.name),
        None => list.name.clone(),
    };
    let response = response.tip(&tip).disabled_tip(&tip);
    let chosen = chosen.and_then(|chosen| list.ids.iter().copied().find(|id| *id == chosen));
    (response, chosen)
}

/// The menu button drawn as the app's icon, then the caret, named `name`, with `keys` in
/// its tooltip, as the Toolbar's icon buttons are drawn (decision 81): no plate,
/// `text_secondary` at rest, `text_strong` under the pointer and while its menu is `open`,
/// and high contrast's `button_edge` round it under the pointer.
fn app_icon_button(ui: &mut Ui, name: &str, keys: Option<&str>, open: bool) -> egui::Response {
    let t = theme(ui.ctx());
    let width = MenuButtonStyle::Icon.width(&t);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, t.sizes.toolbar_button), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = &undimmed_painter(ui);
        let touch = Touch::of(ui.ctx(), &response, true, None);
        // No plate, as the icon buttons; high contrast outlines it under the pointer.
        if (touch.hovered || touch.pressed) && t.colors.button_edge.a() > 0 {
            painter.rect_stroke(
                rect,
                t.shape.radius,
                Stroke::new(t.shape.hairline, t.colors.button_edge),
                StrokeKind::Inside,
            );
        }
        let colour = colour(&t, touch, if open { On::Neutral } else { On::Off });
        // Centred in a button wider than they are.
        let mut x = rect.left() + (rect.width() - app_icon_width()) / 2.0 + ICON_PADDING;
        for (icon, gap) in [(Icon::AppIcon, CARET_GAP), (Icon::Caret, 0.0)] {
            let size = icon.size();
            let at = pos2(x, rect.center().y - size / 2.0);
            icon.paint(painter, Rect::from_min_size(at, vec2(size, size)), colour);
            x += size + gap;
        }
        paint_focus(painter, rect, t.shape.radius, touch, &t);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let tip = match keys {
        Some(keys) => {
            report_shortcut(ui, response.id, keys);
            format!("{name} ({keys})")
        }
        None => name.to_owned(),
    };
    response.tip(tip)
}

/// An icon button, with `keys` in its tooltip when it has any.
fn icon_button<'a>(icon: Icon, name: &'a str, keys: Option<&'a str>) -> IconButton<'a> {
    let button = IconButton::new(icon, name);
    match keys {
        Some(keys) => button.shortcut(keys),
        None => button,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caption_area_is_as_wide_as_its_style() {
        let t = crate::Theme::default();
        assert_eq!(CaptionStyle::Windows.width(&t), 138.0);
        // Three 24-point buttons, 13 points apart, the last 12 from the end.
        assert_eq!(CaptionStyle::Linux.width(&t), 110.0);
        for style in [CaptionStyle::Windows, CaptionStyle::Linux] {
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 44.0));
            let [minimise, _, close] = style.buttons(bar, &t);
            assert_eq!(bar.right() - minimise.left(), style.width(&t), "{style:?}");
            assert_eq!(bar.right() - close.right(), style.end_margin(), "{style:?}");
        }
    }

    #[test]
    fn linux_s_buttons_are_24_points_and_centred_at_both_heights() {
        let t = crate::Theme::default();
        // The Toolbar with labels and without.
        for height in [62.0, 44.0] {
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, height));
            let buttons = CaptionStyle::Linux.buttons(bar, &t);
            for button in buttons {
                assert_eq!(button.size(), vec2(24.0, 24.0), "{height}");
                assert_eq!(button.center().y, height / 2.0, "{height}");
            }
            assert_eq!(buttons[1].left() - buttons[0].right(), 13.0);
            assert_eq!(buttons[2].left() - buttons[1].right(), 13.0);
            assert_eq!(bar.right() - buttons[2].right(), 12.0);
            // Windows' fill the panel's height and meet one another.
            let windows = CaptionStyle::Windows.buttons(bar, &t);
            for button in windows {
                assert_eq!(button.size(), vec2(46.0, height), "{height}");
            }
            assert_eq!(windows[1].left(), windows[0].right());
            assert_eq!(windows[2].right(), bar.right());
        }
    }

    /// Touch mode's caption controls are 44 × 44 points at least (decision 94): Linux's
    /// circles 44 across, Windows' cells 46 wide and the 64-point panel high.
    #[test]
    fn touch_mode_s_caption_buttons_are_44_points_at_least() {
        let t = crate::Theme::default().in_mode(crate::Mode::Touch);
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, t.sizes.toolbar_labelled));
        for button in CaptionStyle::Linux.buttons(bar, &t) {
            assert_eq!(button.size(), vec2(44.0, 44.0));
            assert_eq!(button.center().y, bar.center().y);
        }
        for button in CaptionStyle::Windows.buttons(bar, &t) {
            assert_eq!(button.size(), vec2(46.0, 64.0));
        }
        assert_eq!(
            CaptionStyle::Linux.width(&t),
            3.0 * 44.0 + 2.0 * 13.0 + 12.0
        );
    }
}
