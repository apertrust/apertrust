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

//! The Browser: the open folder's photos as `GridCell`s along the bottom of the window,
//! or in a column at its left or right, with the browser bar (`docs/gui.md`, The Browser,
//! The browser bar): at the bottom a narrow column at the panel's left end, its buttons
//! stacked, and at a side a row across the panel's top. In the order the caller gives;
//! only the visible cells are drawn, so a folder of thousands costs what a screenful does.
//!
//! Each cell draws its thumbnail where the caller gives one, and the panel reports which
//! photos it drew ([`BrowserOutput::shown`]), so the caller asks for the thumbnails of
//! those on screen as it scrolls.
//!
//! A click on a photo's picture opens it; Shift-click selects a range, Ctrl or Cmd-click
//! adds or removes one, as Ctrl+Space does the cell focused (Cmd+Space or Control+Space
//! on the Mac). Each cell is marked as the caller says it is selected, and the list tells
//! screen readers that several can be, where the caller says so ([`Browser::several`]). A
//! plain click on the panel's empty space selects nothing
//! ([`BrowserAction::ClearSelection`]): between the cells, after the last, round a fitted
//! picture or on a caption outside its first line and its name; with Ctrl, Cmd or Shift
//! it does nothing. A right-click on a cell's picture, its first line or its name, a
//! Control-click there on the Mac, or the menu key, Shift+F10 or AccessKit's
//! ShowContextMenu on the cell focused, asks for its photo's menu, which the caller builds
//! ([`BrowserOutput::menu`]). On the panel's empty space, a cell's own included, or from
//! the keys on the browser bar's buttons or a screen reader on the list, they ask for the
//! Browser's own menu, which the caller builds too ([`BrowserOutput::space_menu`]). With a cell focused, ← and → move the
//! focus to the next or previous photo, Home and End to the first and last, and Enter or
//! Space opens the one focused; the panel scrolls to keep it in sight. The active photo's
//! cell is scrolled into view when it changes. With no photos it is drawn empty and, where
//! the app gives one, says why: a struck-through photo over the message, and a hint under
//! it where the app gives one too.
//!
//! The browser bar holds Sort at its start and Zoom at its end, each opening its menu
//! through the popup service, the one in use checked, and between them how many photos are
//! selected of those shown, where the caller says ([`Browser::count`]); its options menu,
//! on a right-click, shows or hides the cells' captions. In Touch mode it holds two
//! buttons, so one column or row of Small cells fits beside them: Select mode's toggle at
//! its start, where the caller offers it, and ⋯ at its end, whose menu holds Sort By ▸ and
//! Thumbnail Size ▸, the entries of Sort's and Zoom's menus, then the options. The panel
//! reports what was chosen ([`BrowserBarAction`]) and knows no photos, so the caller sorts
//! them, sizes the cells and counts them. A cell's height counts its caption while labels show, and so do the
//! panel's rows; what the user did on a caption's first line is reported with its photo
//! ([`BrowserOutput::cell`]).
//!
//! **Grid** ([`Browser::grid`]; `docs/gui.md`, Grid): the panel covers the Viewer, the
//! browser bar a row across its top wherever its place is, and its cells as many columns
//! as fit at the thumbnails' size, stretched to fill its width with the strip's edges and
//! gaps, each picture fitted into its slot ([`GridCell::width`]); rows keep the size's
//! height. It scrolls up and down, apart from the strip's scroll, which comes back as it
//! was. A click on a photo's picture selects it alone, opening nothing
//! ([`BrowserAction::Select`]); a double-click or Enter on a cell opens it and says so
//! ([`BrowserOutput::entered`]), for the caller to show the photo.
//!
//! In Touch mode, where the caller offers it ([`Browser::select_mode`]), the browser bar
//! holds Select mode's toggle at its start, where Sort is in Standard (decision 94). While
//! Select mode is on, a tap on a photo's picture adds it to the selection or takes it out,
//! a slide from one photo across others selects the run ([`BrowserAction::Slide`]), and a
//! tap on the empty space selects nothing less; a slide that starts between the cells
//! scrolls them, as ever.

use std::ops::Range;

use apertrust_base::settings::Choice;
use egui::accesskit::{HasPopup, Live};
use egui::{
    Align, EventFilter, FontId, Galley, Id, Key, Layout, Modifiers, PointerButton, Rect, Response,
    Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::tools_panel::{restore, scroll_area};
use super::{
    CellAction, CellPicture, CellRating, CellStatus, GridCell, IconButton, ViewerBar,
    context_click, keep_keys, menu_asked, pull_down,
};
use crate::Tip as _;
use crate::i18n::Args;
use crate::popup::{self, Answer, Entry, Item, Request, Submenu};
use crate::touch::{self, Secondary};
use crate::{Icon, Mode, mode, theme, tr, translator};

/// One photo in the panel.
#[derive(Clone, Copy, Debug)]
pub struct Thumb<'a> {
    /// The file name, with its extension.
    pub name: &'a str,
    pub edited: bool,
    /// What its status mark says, if it has one.
    pub status: Option<CellStatus<'a>>,
    pub selected: bool,
    /// Its thumbnail, once it has come.
    pub picture: Option<CellPicture>,
    /// Whether its thumbnail came with no picture: No preview yet, while `picture` is none
    /// ([`GridCell::no_preview`]).
    pub no_preview: bool,
    /// Its rating, reject and colour labels, where the library has them.
    pub rating: Option<CellRating>,
}

/// What the Browser's photos are sorted by (`docs/gui.md`, The browser bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortKey {
    /// The camera's time of the shot.
    CaptureTime,
    /// The file name, as the file browser orders it.
    FileName,
    /// Photos without an edit first, then those with one.
    Edited,
    /// Rejected photos first, then no stars, then 1 to 5.
    Rating,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [
        SortKey::CaptureTime,
        SortKey::FileName,
        SortKey::Edited,
        SortKey::Rating,
    ];
}

/// The sort as settings keep it (decision 43).
impl Choice for SortKey {
    const OPTIONS: &'static [(SortKey, &'static str)] = &[
        (SortKey::CaptureTime, "capture-time"),
        (SortKey::FileName, "file-name"),
        (SortKey::Edited, "edited"),
        (SortKey::Rating, "rating"),
    ];
}

/// The Browser's sort: its key and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sort {
    pub key: SortKey,
    /// Whether the key runs from its end; ties keep their order either way.
    pub descending: bool,
}

/// The thumbnails' size: the side of a cell's square.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThumbnailSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

impl ThumbnailSize {
    pub const ALL: [ThumbnailSize; 4] = [
        ThumbnailSize::Small,
        ThumbnailSize::Medium,
        ThumbnailSize::Large,
        ThumbnailSize::ExtraLarge,
    ];

    /// The side of a cell's square, in points.
    pub fn side(self) -> f32 {
        match self {
            ThumbnailSize::Small => 84.0,
            ThumbnailSize::Medium => GridCell::MEDIUM,
            ThumbnailSize::Large => 176.0,
            ThumbnailSize::ExtraLarge => 256.0,
        }
    }

    /// A cell's size: its square, and its caption under it while `labels` show.
    pub fn cell(self, labels: bool) -> egui::Vec2 {
        let side = self.side();
        vec2(side, side + GridCell::caption_height(side, labels))
    }
}

/// The size as settings keep it, by name, so its points can be retuned.
impl Choice for ThumbnailSize {
    const OPTIONS: &'static [(ThumbnailSize, &'static str)] = &[
        (ThumbnailSize::Small, "small"),
        (ThumbnailSize::Medium, "medium"),
        (ThumbnailSize::Large, "large"),
        (ThumbnailSize::ExtraLarge, "extra-large"),
    ];
}

/// How a thumbnail sits in its cell's square, `browser.thumbnail_shape` (`docs/gui.md`,
/// The cell).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThumbnailShape {
    /// Whole, its shape kept, at the square's bottom centre.
    #[default]
    FitInSquare,
    /// Filling the square, cut at its longer sides.
    FillSquare,
}

impl Choice for ThumbnailShape {
    const OPTIONS: &'static [(ThumbnailShape, &'static str)] = &[
        (ThumbnailShape::FitInSquare, "fit_in_square"),
        (ThumbnailShape::FillSquare, "fill_square"),
    ];
}

/// Where the Browser is in the window (`docs/gui.md`, Its position).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrowserPosition {
    /// Along the bottom, under the Viewer: rows of cells, scrolling sideways.
    Bottom,
    /// A column at the window's left, or between the Tools panel and the Viewer where the
    /// panel is at the left too: columns of cells, scrolling up and down.
    Left,
    /// A column at the window's right, or between the Viewer and the Tools panel where the
    /// panel is at the right too.
    Right,
}

impl BrowserPosition {
    pub const ALL: [BrowserPosition; 3] = [
        BrowserPosition::Left,
        BrowserPosition::Right,
        BrowserPosition::Bottom,
    ];

    /// Whether the panel is a column, its strip running up and down.
    pub fn is_column(self) -> bool {
        self != BrowserPosition::Bottom
    }
}

/// The position as settings keep it.
impl Choice for BrowserPosition {
    const OPTIONS: &'static [(BrowserPosition, &'static str)] = &[
        (BrowserPosition::Bottom, "bottom"),
        (BrowserPosition::Left, "left"),
        (BrowserPosition::Right, "right"),
    ];
}

/// What the panel did this frame.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BrowserOutput {
    /// What the user did to the photos, if anything.
    pub action: Option<BrowserAction>,
    /// What was chosen in the browser bar's menus, if anything.
    pub bar: Option<BrowserBarAction>,
    /// The photos whose cells were drawn, in sight or partly: those whose thumbnails are
    /// wanted now. Empty with no photos.
    pub shown: Range<usize>,
    /// What the user did on a photo's caption, and the photo.
    pub cell: Option<(usize, CellAction)>,
    /// A photo's cell asked for its menu this frame (decision 91).
    pub menu: Option<CellMenu>,
    /// The Browser's own menu asked for this frame, on its empty space or from the keys
    /// with no cell focused (decision 91).
    pub space_menu: Option<SpaceMenu>,
    /// Select mode asked on or off this frame by its toggle on the browser bar (decision 94).
    pub select_mode: Option<bool>,
    /// Help chosen in the browser bar's options: the caller opens the Apertrust Guide's page
    /// of the Browser (decision 97).
    pub help: bool,
    /// A double-click or Enter with no modifier on a cell's photo this frame, besides the
    /// action that opens it: in Grid, the caller shows the photo in the Viewer
    /// (`docs/gui.md`, Grid).
    pub entered: bool,
    /// Whether a cell has the focus as the panel is drawn: in Grid, Esc there is the
    /// caller's, to show the photo again.
    pub focused: bool,
}

/// A photo's menu asked for on its cell: by a right-click or the Mac's Control-click, at
/// the pointer, or by the menu key, Shift+F10 or AccessKit's ShowContextMenu, under it. The caller builds the menu and opens it
/// through the popup service, the focus going back to the cell as it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellMenu {
    pub photo: usize,
    /// Where it hangs from, in points.
    pub at: egui::Pos2,
    /// The cell's id, the menu's opener (`popup::Request::opened_by`).
    pub cell: Id,
}

/// The Browser's own menu asked for (decision 91): by a right-click or the Mac's
/// Control-click on its empty space, at the pointer; by the menu key, Shift+F10 or
/// AccessKit's ShowContextMenu on the browser bar's Sort, Zoom or ⋯, the Browser focused with
/// no cell focused, under the button; or by AccessKit's ShowContextMenu on the list, in
/// the middle of the panel. The caller builds the menu and opens it through the popup
/// service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceMenu {
    /// Where it hangs from, in points.
    pub at: egui::Pos2,
    /// The button the focus goes back to as it closes, asked for on Sort, Zoom or ⋯; none
    /// from the pointer or the list, the focus going back to what had it.
    pub opener: Option<Id>,
}

/// What the user did to the Browser this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserAction {
    /// Open the photo and select only it.
    Open(usize),
    /// Select only the photo, opening nothing: a plain click on a cell in Grid, where a
    /// double-click or Enter opens it ([`Browser::grid`]).
    Select(usize),
    /// Select the range from the active photo to this one.
    SelectRange(usize),
    /// Add the photo to the selection, or take it out: Ctrl or Cmd-click on its picture, or
    /// Ctrl+Space on its cell focused.
    ToggleSelected(usize),
    /// Select nothing, no photo active: a click with no modifier on the panel's empty space.
    ClearSelection,
    /// Add the photos from `from` to `to`, either way round, to the selection: a slide in
    /// Select mode from `from`'s picture, the finger now over `to`, another photo's
    /// (decision 94). Sent each frame of the slide, so those selected already are passed
    /// over.
    Slide { from: usize, to: usize },
}

/// What was chosen in the browser bar's menus. Each is an action of the app's registry,
/// which the View menu's items run too: its id is the action's ([`BrowserBarAction::id`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserBarAction {
    Sort(SortKey),
    /// Descending, or ascending.
    Descending(bool),
    Size(ThumbnailSize),
    /// From the options menu, a right-click on the browser bar, as Show Labels below.
    Position(BrowserPosition),
    /// Show Labels, in the options menu: show the cells' captions, or hide them.
    Labels,
}

/// An entry of the browser bar's options menu: a choice, or a submenu of choices under
/// `title`, a message id that is its id too, or Help, a line before it, the app's action
/// `help` (decision 97).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarOption {
    Choice(BrowserBarAction),
    Submenu {
        title: &'static str,
        choices: &'static [BrowserBarAction],
    },
    Help,
}

/// Help's id in the browser bar's options, its action's, and its words' `action-help`.
const HELP: &str = "help";

impl BrowserBarAction {
    /// The browser bar's options menu, in its order: Show Labels, then Position ▸ Left,
    /// Right, Bottom, then Help, a line before it. The app's menu on the Browser's empty
    /// space lists the same, after Select All and Select None (decision 91), so the two
    /// hold the same items.
    pub const OPTIONS: [BarOption; 3] = [
        BarOption::Choice(BrowserBarAction::Labels),
        BarOption::Submenu {
            title: "browser-position",
            choices: &[
                BrowserBarAction::Position(BrowserPosition::Left),
                BrowserBarAction::Position(BrowserPosition::Right),
                BrowserBarAction::Position(BrowserPosition::Bottom),
            ],
        },
        BarOption::Help,
    ];

    /// Every choice, in the menus' order.
    pub const ALL: [BrowserBarAction; 14] = [
        BrowserBarAction::Sort(SortKey::CaptureTime),
        BrowserBarAction::Sort(SortKey::FileName),
        BrowserBarAction::Sort(SortKey::Edited),
        BrowserBarAction::Sort(SortKey::Rating),
        BrowserBarAction::Descending(false),
        BrowserBarAction::Descending(true),
        BrowserBarAction::Size(ThumbnailSize::Small),
        BrowserBarAction::Size(ThumbnailSize::Medium),
        BrowserBarAction::Size(ThumbnailSize::Large),
        BrowserBarAction::Size(ThumbnailSize::ExtraLarge),
        BrowserBarAction::Position(BrowserPosition::Left),
        BrowserBarAction::Position(BrowserPosition::Right),
        BrowserBarAction::Position(BrowserPosition::Bottom),
        BrowserBarAction::Labels,
    ];

    /// The id of the app's action that does the same, which is its menu item's id, and
    /// `action-<id>` its words.
    pub fn id(self) -> &'static str {
        match self {
            BrowserBarAction::Sort(SortKey::CaptureTime) => "sort-capture-time",
            BrowserBarAction::Sort(SortKey::FileName) => "sort-file-name",
            BrowserBarAction::Sort(SortKey::Edited) => "sort-edited",
            BrowserBarAction::Sort(SortKey::Rating) => "sort-rating",
            BrowserBarAction::Descending(false) => "sort-ascending",
            BrowserBarAction::Descending(true) => "sort-descending",
            BrowserBarAction::Size(ThumbnailSize::Small) => "thumbnails-small",
            BrowserBarAction::Size(ThumbnailSize::Medium) => "thumbnails-medium",
            BrowserBarAction::Size(ThumbnailSize::Large) => "thumbnails-large",
            BrowserBarAction::Size(ThumbnailSize::ExtraLarge) => "thumbnails-extra-large",
            BrowserBarAction::Position(BrowserPosition::Left) => "browser-position-left",
            BrowserBarAction::Position(BrowserPosition::Right) => "browser-position-right",
            BrowserBarAction::Position(BrowserPosition::Bottom) => "browser-position-bottom",
            BrowserBarAction::Labels => "show-labels",
        }
    }

    /// The choice whose id is `id`.
    pub fn from_id(id: &str) -> Option<BrowserBarAction> {
        BrowserBarAction::ALL
            .into_iter()
            .find(|action| action.id() == id)
    }

    /// Its menu item: its action's words, checked while it is what the panel holds.
    fn item<'a, F: Fn(usize) -> Thumb<'a>>(self, ui: &Ui, panel: &Browser<'a, F>) -> Entry {
        let on = match self {
            BrowserBarAction::Sort(key) => panel.sort.key == key,
            BrowserBarAction::Descending(descending) => panel.sort.descending == descending,
            BrowserBarAction::Size(chosen) => panel.size == chosen,
            BrowserBarAction::Position(chosen) => panel.kept.unwrap_or(panel.position) == chosen,
            BrowserBarAction::Labels => panel.labels,
        };
        let words = translator(ui.ctx()).menu_text(&format!("action-{}", self.id()));
        Item::new(self.id(), words).checked(on).into()
    }
}

/// The panel along the bottom, or a column at a side, for `count` photos; `thumb(i)` gives
/// the i-th, asked for only the visible ones.
pub struct Browser<'a, F: Fn(usize) -> Thumb<'a>> {
    count: usize,
    thumb: F,
    active: Option<usize>,
    empty: Option<&'a str>,
    hint: Option<&'a str>,
    sort: Sort,
    size: ThumbnailSize,
    lines: usize,
    position: BrowserPosition,
    /// Where its place is kept, where that is not where it lies.
    kept: Option<BrowserPosition>,
    labels: bool,
    square: bool,
    several: bool,
    /// Why Help in the options menu cannot run, where it cannot.
    help_why_not: Option<&'a str>,
    /// The photos selected and those shown, which the browser bar counts.
    tally: Option<(usize, usize)>,
    /// Whether Select mode is on, where its toggle is offered.
    select: Option<bool>,
    /// Whether it covers the Viewer, as Grid.
    grid: bool,
}

/// The space round the cells inside the strip, for their outlines and focus rings: before
/// the first line of cells and after the last, and at the strip's two ends.
pub(super) const TOP: f32 = 8.0;
/// Between cells: room for the active one's ring and a selected neighbour's, with the panel
/// showing between them. A row's cells are this far apart both ways, a column's side by side.
pub(super) const GAP: f32 = 12.0;
/// Between cells one above another in a column, so each caption reads as its own picture's.
const COLUMN_GAP: f32 = 16.0;
/// The scroll bar's lane at the strip's far edge, after the space round the cells: the bar
/// alone, with no room round it.
pub(super) const SCROLL_BAR: f32 = 8.0;

impl<'a, F: Fn(usize) -> Thumb<'a>> Browser<'a, F> {
    /// `active` is the photo being edited, if it is in the panel.
    pub fn new(count: usize, active: Option<usize>, thumb: F) -> Self {
        Browser {
            count,
            thumb,
            active,
            empty: None,
            hint: None,
            sort: Sort {
                key: SortKey::CaptureTime,
                descending: false,
            },
            size: ThumbnailSize::Medium,
            lines: 1,
            position: BrowserPosition::Bottom,
            kept: None,
            labels: true,
            square: false,
            several: true,
            tally: None,
            select: None,
            help_why_not: None,
            grid: false,
        }
    }

    /// What the panel says while it has no photos, translated; nothing by default.
    pub fn empty(mut self, message: &'a str) -> Self {
        self.empty = Some(message);
        self
    }

    /// What to do about it, translated, under the message while it has no photos; nothing
    /// by default.
    pub fn empty_hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// The sort the browser bar's Sort shows checked; the caller gives the photos in it.
    pub fn sort(mut self, sort: Sort) -> Self {
        self.sort = sort;
        self
    }

    /// The thumbnails' size, which Zoom shows checked; Medium by default.
    pub fn size(mut self, size: ThumbnailSize) -> Self {
        self.size = size;
        self
    }

    /// How many lines of cells it shows, at least one; one by default: rows at the bottom,
    /// each column filled from the top before the next, and columns at a side, each row
    /// filled from the left before the next, so the photos read along the strip.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// Where it is in the window, which the options menu shows checked but for
    /// [`Browser::kept`]; the bottom by default. At a side it fills the room it is given, as
    /// a column.
    pub fn position(mut self, position: BrowserPosition) -> Self {
        self.position = position;
        self
    }

    /// Where its place is kept, which the options menu shows checked, where it lies
    /// elsewhere, as along the bottom over a bottom sheet; its position by default.
    pub fn kept(mut self, kept: BrowserPosition) -> Self {
        self.kept = Some(kept);
        self
    }

    /// Whether it covers the Viewer, as Grid does (`docs/gui.md`, Grid): it fills the room
    /// it is given, with no separator of its own, the browser bar a row across its top
    /// wherever its place is, and as many columns as fit at its size, stretched to its
    /// width, its lines unused. Off by default.
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// Whether the cells show their captions, which Labels shows on; on by default.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Whether each picture fills its square, cut at its longer sides; off by default.
    pub fn square(mut self, square: bool) -> Self {
        self.square = square;
        self
    }

    /// Whether several photos can be selected, which the list tells screen readers; on by
    /// default.
    pub fn several(mut self, several: bool) -> Self {
        self.several = several;
        self
    }

    /// How many photos are selected of the `total` it shows, which the browser bar shows
    /// between the bar's two ends: "3/120", or "120" alone with none selected, and nothing with
    /// none shown; to screen readers and in its tooltip in words, "3 of 120 photos
    /// selected" (`docs/gui.md`, The browser bar). Not shown by default.
    pub fn count(mut self, selected: usize, total: usize) -> Self {
        self.tally = Some((selected, total));
        self
    }

    /// Offers Select mode's toggle on the browser bar, at its start, `on` while Select mode is
    /// on (decision 94; `docs/gui.md`, Touch mode's layout): drawn, and Select mode's taps
    /// and slides taken, in Touch mode alone. Not offered by default.
    pub fn select_mode(mut self, on: bool) -> Self {
        self.select = Some(on);
        self
    }

    /// Why Help, last in the options menu, cannot run, translated, where it cannot: drawn
    /// disabled, saying so. It runs by default.
    pub fn help_unavailable(mut self, why: Option<&'a str>) -> Self {
        self.help_why_not = why;
        self
    }

    /// Whether Select mode is on in this mode: offered, on, and in Touch mode.
    fn selecting(&self, ctx: &egui::Context) -> bool {
        self.select == Some(true) && mode(ctx) == Mode::Touch
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the Browser's drawing and its input, in the order egui needs them"
    )]
    pub fn show(self, ui: &mut Ui) -> BrowserOutput {
        let t = theme(ui.ctx());
        // In Grid it runs up and down, as a column does.
        let column = self.position.is_column() || self.grid;
        let selecting = self.selecting(ui.ctx());
        let height = if column {
            ui.available_height()
        } else {
            browser_height(ui.ctx(), self.size, self.labels, self.lines)
        };
        let (strip, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        ui.painter().rect_filled(strip, 0.0, t.colors.surface);
        // The separator on the side towards the Viewer, and what lies inside it.
        let line = Stroke::new(t.shape.separator_width, t.colors.separator);
        let half = t.shape.separator_width / 2.0;
        let mut inner = strip;
        match self.position {
            // Covering the Viewer, it parts from nothing of its own: the Tools panel's edge
            // draws its line.
            _ if self.grid => {}
            BrowserPosition::Bottom => {
                ui.painter()
                    .hline(strip.x_range(), strip.top() + half, line);
                inner.min.y += t.shape.separator_width;
            }
            BrowserPosition::Left => {
                ui.painter()
                    .vline(strip.right() - half, strip.y_range(), line);
                inner.max.x -= t.shape.separator_width;
            }
            BrowserPosition::Right => {
                ui.painter()
                    .vline(strip.left() + half, strip.y_range(), line);
                inner.min.x += t.shape.separator_width;
            }
        }
        // The browser bar: a row across a column's top, a column at a row's left end.
        let header = if column {
            Rect::from_min_size(inner.min, vec2(inner.width(), ViewerBar::height(ui.ctx())))
        } else {
            Rect::from_min_size(inner.min, vec2(t.sizes.bar, inner.height()))
        };
        let bar_id = response.id.with("bar");

        let name = tr(ui.ctx(), "browser");
        response.widget_info(|| WidgetInfo::labeled(Role::List, true, &name));
        // The node exists before its cells, so they hang under it (egui parents a node to the
        // nearest ancestor that has one when it is made). Several of them can be selected,
        // where the caller says so.
        ui.ctx().accesskit_node_builder(response.id, |node| {
            if self.several {
                node.set_multiselectable();
            }
        });
        let list = response.id;
        // A row runs from the browser bar to the panel's end, inset at both; a column from
        // the browser bar to the bottom.
        let area = if column {
            Rect::from_min_max(pos2(inner.left(), header.bottom()), inner.max)
        } else {
            Rect::from_min_max(
                pos2(header.right() + t.spacing.l, inner.top()),
                pos2(inner.right() - t.spacing.l, inner.bottom()),
            )
        };
        // The panel's empty space, under the cells, outside the browser bar, all of it with
        // no photos: a plain click there selects nothing, but in Select mode, and a
        // right-click asks for the Browser's own menu. Inside the strip too, over the drag
        // that scrolls it on a touch screen.
        let background = list.with("background");
        let around = if column {
            area
        } else {
            Rect::from_min_max(pos2(header.right(), inner.top()), inner.max)
        };
        let (cleared, at) = space(ui, around, background);
        let mut action = (cleared && !selecting).then_some(BrowserAction::ClearSelection);
        // A screen reader's ShowContextMenu on the list asks for it too.
        let read = menu_asked(ui.ctx(), &response).then_some(around.center());
        let mut space_menu = at.or(read).map(|at| SpaceMenu { at, opener: None });
        if self.count == 0 {
            if let Some(message) = self.empty {
                empty(ui, area, message, self.hint);
            }
            let (bar, keyed, select_mode, help) = self.bar(ui, header, bar_id);
            return BrowserOutput {
                action,
                bar,
                space_menu: space_menu.or(keyed),
                select_mode,
                help,
                ..BrowserOutput::default()
            };
        }

        let cells = if self.grid {
            Cells::grid(self.count, self.size.cell(self.labels), area.width())
        } else {
            Cells {
                count: self.count,
                lines: self.lines,
                cell: self.size.cell(self.labels),
                column,
            }
        };
        let cell_id = |i: usize| list.with(i);
        // The focus a key asked for is given when the cell is drawn; the active photo is
        // scrolled to once it changes, or once the cells' size or lines do.
        let pending_id = list.with("goto");
        let seen_id = list.with("active");
        let goto: Option<usize> = ui.data(|d| d.get_temp(pending_id));
        let now = (
            self.active,
            self.size,
            cells.lines,
            self.position,
            self.labels,
            self.grid,
        );
        type Seen = (
            Option<usize>,
            ThumbnailSize,
            usize,
            BrowserPosition,
            bool,
            bool,
        );
        let seen: Option<Seen> = ui.data(|d| d.get_temp(seen_id));
        let changed = seen != Some(now);
        ui.data_mut(|d| d.insert_temp(seen_id, now));

        let mut cell_action = None;
        let mut entered = false;
        let mut menu = None;
        let mut moved = None;
        let mut focused = false;
        // The photo a slide in Select mode started on, while it goes on.
        let mut sliding = None;
        let mut shown = 0..0;
        // The cells are the list's children for screen readers, not the window's.
        let build = egui::UiBuilder::new()
            .max_rect(area)
            .accessibility_parent(list);
        let mut child = ui.new_child(build);
        // A plain wheel scrolls a row of cells sideways, as it does a column up and down.
        child.style_mut().always_scroll_the_only_direction = true;
        // The scroll bar in its own lane at the far edge, so the space round the cells is the
        // same on its side as on the other.
        let bar = &mut child.spacing_mut().scroll;
        bar.bar_width = SCROLL_BAR;
        bar.bar_inner_margin = 0.0;
        bar.bar_outer_margin = 0.0;
        // The Tools panel's quiet scroll bar, along the strip's far edge while the cells
        // overflow the panel.
        scroll_area(&mut child, &t, |ui| {
            // Grid's scroll its own, so the strip's comes back as it was.
            ScrollArea::new([!column, column])
                .id_salt(("browser", column, self.grid))
                .auto_shrink([false, !column])
                .show_viewport(ui, |ui, viewport| {
                    restore(ui, |ui| {
                        let (all, _) = ui.allocate_exact_size(cells.size(), Sense::hover());
                        let origin = all.min;
                        // The part of the strip in sight, where its clip may reach past it.
                        let seen = viewport.translate(origin.to_vec2());
                        let (cleared, at) = space(ui, seen, background.with("strip"));
                        if cleared && !selecting {
                            action = Some(BrowserAction::ClearSelection);
                        }
                        if let Some(at) = at {
                            space_menu = Some(SpaceMenu { at, opener: None });
                        }
                        // Room round a cell scrolled to, for its rings: the strip's own at
                        // either end, so the first and last are never cut.
                        let room = if column {
                            vec2(0.0, TOP)
                        } else {
                            vec2(TOP, 0.0)
                        };
                        if changed && let Some(active) = self.active.filter(|a| *a < self.count) {
                            ui.scroll_to_rect(cells.rect(origin, active).expand2(room), None);
                        }
                        let visible = cells.visible(viewport);
                        shown = visible.clone();
                        for i in visible.clone() {
                            let thumb = (self.thumb)(i);
                            let rect = cells.rect(origin, i);
                            let id = cell_id(i);
                            if goto == Some(i) {
                                ui.memory_mut(|m| m.request_focus(id));
                                ui.data_mut(|d| d.remove::<usize>(pending_id));
                            }
                            // Before the cell takes its Space as a click.
                            if ui.is_enabled() && ui.memory(|m| m.has_focus(id)) && toggled(ui) {
                                action = Some(BrowserAction::ToggleSelected(i));
                            }
                            // In Select mode a slide from the cell selects, under the cell so
                            // that a tap is still the cell's click, and over the strip's
                            // drag, which still scrolls from between the cells.
                            if selecting
                                && ui.interact(rect, id.with("slide"), Sense::drag()).dragged()
                            {
                                sliding = Some(i);
                            }
                            let cell = GridCell::new(thumb.name)
                                .side(self.size.side())
                                .width(cells.cell.x)
                                .labels(self.labels)
                                .square(self.square)
                                .rating(thumb.rating)
                                .picture(thumb.picture)
                                .no_preview(thumb.no_preview)
                                .edited(thumb.edited)
                                .status(thumb.status)
                                .selected(thumb.selected)
                                .active(self.active == Some(i))
                                .show_at(ui, rect, id);
                            if let Some(done) = cell.action {
                                cell_action = Some((i, done));
                            }
                            let (response, picked) = (cell.response, cell.clicked);
                            if response.has_focus() {
                                focused = true;
                                moved = moved.or(keyed(ui, id, i, &cells, Modifiers::NONE));
                            }
                            let keys = menu_asked(ui.ctx(), &response);
                            let clicked = context_click(ui.ctx(), &response);
                            // The pointer's on the cell's empty space asks for the Browser's own
                            // menu, as between the cells; the keys always for the photo's.
                            if clicked && !keys && cell.empty {
                                let at = response.interact_pointer_pos();
                                let at = at.unwrap_or(response.rect.left_bottom());
                                space_menu = Some(SpaceMenu { at, opener: None });
                            } else if clicked || keys {
                                let pointer = response.interact_pointer_pos().filter(|_| !keys);
                                let at = pointer.unwrap_or(response.rect.left_bottom());
                                menu = Some(CellMenu {
                                    photo: i,
                                    at,
                                    cell: id,
                                });
                            }
                            if cell.empty && !clicked && plain(ui) && !selecting {
                                action = Some(BrowserAction::ClearSelection);
                            }
                            if picked && !clicked {
                                // A double-click, or Enter rather than Space or a screen
                                // reader's click.
                                let pointer = response.clicked_by(PointerButton::Primary);
                                let enter = !pointer && ui.input(|i| i.key_pressed(Key::Enter));
                                let opening = response.double_clicked() || enter;
                                let modifiers = ui.input(|input| input.modifiers);
                                let chosen = if selecting {
                                    BrowserAction::ToggleSelected(i)
                                } else if modifiers.shift {
                                    BrowserAction::SelectRange(i)
                                } else if modifiers.command {
                                    BrowserAction::ToggleSelected(i)
                                } else if self.grid && !opening {
                                    // Grid opens nothing behind it on a click.
                                    BrowserAction::Select(i)
                                } else {
                                    BrowserAction::Open(i)
                                };
                                // Only an open shows the photo; Shift or Ctrl selects.
                                let opens = matches!(chosen, BrowserAction::Open(_));
                                entered |= opens && opening;
                                action = Some(chosen);
                            }
                        }
                        // A key moved the focus: to a cell in sight now, else after scrolling to it.
                        if let Some(target) = moved {
                            let rect = cells.rect(origin, target);
                            if visible.contains(&target) {
                                ui.memory_mut(|m| m.request_focus(cell_id(target)));
                            } else {
                                ui.data_mut(|d| d.insert_temp(pending_id, target));
                            }
                            ui.scroll_to_rect(rect.expand2(room), Some(Align::Center));
                            ui.ctx().request_repaint();
                        }
                        // A slide reaches the photo under the finger, none between the cells.
                        let under = ui.input(|input| input.pointer.interact_pos());
                        let reached = under.and_then(|at| {
                            visible
                                .clone()
                                .find(|&j| cells.rect(origin, j).contains(at))
                        });
                        // Only once the finger is over another photo, so a tap stays a tap:
                        // a drag-only target's drag starts as it is pressed.
                        if let (Some(from), Some(to)) = (sliding, reached)
                            && from != to
                        {
                            action = Some(BrowserAction::Slide { from, to });
                        }
                    })
                });
        });
        // After the cells, so Tab reaches them first, then the browser bar's buttons.
        let (bar, keyed, select_mode, help) = self.bar(ui, header, bar_id);
        BrowserOutput {
            action,
            bar,
            shown,
            cell: cell_action,
            menu,
            space_menu: space_menu.or(keyed),
            select_mode,
            help,
            entered,
            focused,
        }
    }

    /// The browser bar in `header`, its toolbar's id `id`: Sort and Zoom, drawn disabled
    /// with no photos, the count between them where the caller gives it, and its options
    /// menu, Show Labels and Position, on a right-click anywhere on it. In Touch mode it
    /// holds Select mode's toggle in Sort's place, where the caller offers it, and ⋯ in
    /// Zoom's, whose menu holds Sort By ▸, Thumbnail Size ▸ and the options. At a side it is
    /// a row across the panel's top, the viewer bar's separator under it, so the two bars'
    /// lines meet, Sort at its left end and Zoom at its right; at the bottom a column at the
    /// panel's left end, the same separator between it and the cells, Sort at its top and
    /// Zoom at its bottom. Returns what was chosen in their menus, the Browser's own menu
    /// where a button's menu keys asked for it, none having a context menu of its own,
    /// Select mode asked on or off by its toggle, and whether Help was chosen in a menu.
    fn bar(
        &self,
        ui: &mut Ui,
        header: Rect,
        id: Id,
    ) -> (
        Option<BrowserBarAction>,
        Option<SpaceMenu>,
        Option<bool>,
        bool,
    ) {
        let t = theme(ui.ctx());
        let ctx = ui.ctx().clone();
        let stacked = !self.position.is_column() && !self.grid;
        let line = Stroke::new(t.shape.separator_width, t.colors.separator);
        let half = t.shape.separator_width / 2.0;
        if stacked {
            ui.painter()
                .vline(header.right() - half, header.y_range(), line);
        } else {
            ui.painter()
                .hline(header.x_range(), header.bottom() - half, line);
        }
        // Clicks, for the options menu, but no Tab stop of its own.
        let toolbar = ui.interact(header, id, Sense::CLICK);
        let name = tr(&ctx, "browser-bar");
        toolbar.widget_info(|| WidgetInfo::labeled(Role::Toolbar, true, &name));
        ctx.accesskit_node_builder(toolbar.id, |_| {});
        let (options, help) = self.options(ui, &toolbar);
        let enabled = self.count > 0;
        let (sort, size) = (self.sort, self.size);
        let words = translator(&ctx);
        let mut args = Args::new();
        args.set("key", sort.key.id());
        args.set("descending", if sort.descending { "yes" } else { "no" });
        args.set("size", size.id());
        let text = |id: &str| words.text_with(id, Some(&args));
        let (inner, layout) = if stacked {
            let inner = header.shrink2(vec2(0.0, t.spacing.xs));
            (inner, Layout::top_down(Align::Center))
        } else {
            let inner = header.shrink2(vec2(t.spacing.m, 0.0));
            (inner, Layout::left_to_right(Align::Center))
        };
        // A child that allocates nothing in the panel, which has its size already.
        let build = UiBuilder::new()
            .max_rect(inner)
            .layout(layout)
            .accessibility_parent(toolbar.id);
        let ui = &mut ui.new_child(build);
        {
            ui.spacing_mut().item_spacing = vec2(t.spacing.xxs, t.spacing.xs);
            // A button that opens the menu `entries` builds, reporting the id chosen, and the
            // Browser's own menu where its menu keys asked for it, under it.
            let menu = |ui: &mut Ui,
                        icon,
                        name: &str,
                        tip: &str,
                        value: Option<&str>,
                        enabled: bool,
                        entries: fn(&Self, &Ui) -> Vec<Entry>| {
                let button = IconButton::new(icon, name)
                    .tip(tip)
                    .enabled(enabled)
                    .size(t.sizes.bar_button)
                    .show(ui);
                ctx.accesskit_node_builder(button.id, |node| {
                    if let Some(value) = value {
                        node.set_value(value);
                    }
                    node.set_has_popup(HasPopup::Menu);
                });
                let asked = menu_asked(&ctx, &button).then(|| SpaceMenu {
                    at: button.rect.left_bottom(),
                    opener: Some(button.id),
                });
                let picked = pull_down(ui, &button, name, || entries(self, ui));
                (picked, asked)
            };
            let touch = mode(&ctx) == Mode::Touch;
            // Sort at the bar's start, but in Touch mode Select mode's toggle, where the
            // caller offers it: the one people use most there.
            let mut sorted = (None, None);
            let mut select_mode = None;
            if touch {
                select_mode = self.select.and_then(|on| select_toggle(ui, on, enabled));
            } else {
                let sort_icon = if sort.descending {
                    Icon::SortDescending
                } else {
                    Icon::SortAscending
                };
                let sort_name = tr(&ctx, "grid-sort");
                sorted = menu(
                    ui,
                    sort_icon,
                    &sort_name,
                    &text("grid-sort-tip"),
                    Some(&text("grid-sort-value")),
                    enabled,
                    Self::sort_entries,
                );
            }
            // Zoom, or in Touch mode ⋯, at the bar's far end: the column's bottom, the row's
            // right.
            let room = if stacked {
                ui.available_height()
            } else {
                ui.available_width()
            };
            // The count in the room between the two, the column's width or the row's height.
            if let Some((selected, total)) = self.tally.filter(|(_, total)| *total > 0) {
                let after = ui.min_rect();
                let between = if stacked {
                    let across = header.x_range();
                    let right = across.max - t.shape.separator_width;
                    Rect::from_x_y_ranges(
                        across.min..=right,
                        after.bottom() + t.spacing.xs
                            ..=inner.bottom() - t.sizes.bar_button - t.spacing.xs,
                    )
                } else {
                    Rect::from_x_y_ranges(
                        after.right() + t.spacing.xs
                            ..=inner.right() - t.sizes.bar_button - t.spacing.xs,
                        inner.y_range(),
                    )
                };
                count(ui, between, id.with("count"), selected, total, stacked);
            }
            ui.add_space((room - t.sizes.bar_button).max(0.0));
            let (last, asked) = if touch {
                let more_name = tr(&ctx, "browser-bar-more");
                menu(
                    ui,
                    Icon::Options,
                    &more_name,
                    &tr(&ctx, "browser-bar-more-tip"),
                    None,
                    // Its options work with no photos, as the right-click menu's do.
                    true,
                    Self::more_entries,
                )
            } else {
                let zoom_name = tr(&ctx, "grid-thumbnail-size");
                menu(
                    ui,
                    Icon::ZoomIn,
                    &zoom_name,
                    &text("grid-thumbnail-size-tip"),
                    Some(&text("grid-thumbnail-size-value")),
                    enabled,
                    Self::size_entries,
                )
            };
            let (chosen, help_chosen) = resolve(sorted.0.or(last));
            let help = help || help_chosen;
            (chosen.or(options), sorted.1.or(asked), select_mode, help)
        }
    }

    /// Sort's menu: the keys, one checked, a line, then Ascending and Descending, one
    /// checked. The View menu's Sort By holds the same.
    fn sort_entries(&self, ui: &Ui) -> Vec<Entry> {
        let mut entries: Vec<Entry> = BrowserBarAction::ALL[..4]
            .iter()
            .map(|action| action.item(ui, self))
            .collect();
        entries.push(Entry::Separator);
        entries.extend(
            BrowserBarAction::ALL[4..6]
                .iter()
                .map(|action| action.item(ui, self)),
        );
        entries
    }

    /// Zoom's menu: the thumbnails' sizes, one checked. The View menu's Thumbnail Size holds
    /// the same.
    fn size_entries(&self, ui: &Ui) -> Vec<Entry> {
        BrowserBarAction::ALL[6..10]
            .iter()
            .map(|action| action.item(ui, self))
            .collect()
    }

    /// The options menu's entries, [`BrowserBarAction::OPTIONS`]: Show Labels, checked while
    /// the captions show, Position ▸ Left, Right, Bottom, the one in use checked, then Help,
    /// a line before it, drawn disabled where it cannot run, saying why.
    fn option_entries(&self, ui: &Ui) -> Vec<Entry> {
        let ctx = ui.ctx();
        let mut entries = Vec::new();
        for option in BrowserBarAction::OPTIONS {
            match option {
                BarOption::Choice(action) => entries.push(action.item(ui, self)),
                BarOption::Submenu { title, choices } => {
                    let items = choices.iter().map(|action| action.item(ui, self));
                    entries.push(Submenu::new(title, tr(ctx, title), items.collect()).into());
                }
                BarOption::Help => {
                    let words = translator(ctx).menu_text(&format!("action-{HELP}"));
                    let mut help = Item::new(HELP, words).enabled(self.help_why_not.is_none());
                    if let Some(why) = self.help_why_not {
                        help = help.tip(why);
                    }
                    entries.push(Entry::Separator);
                    entries.push(help.into());
                }
            }
        }
        entries
    }

    /// ⋯'s menu in Touch mode, in place of Sort's and Zoom's: Sort By ▸ and Thumbnail
    /// Size ▸, holding those menus' entries, drawn disabled with no photos as Sort and
    /// Zoom are, a line, then the options menu's entries.
    fn more_entries(&self, ui: &Ui) -> Vec<Entry> {
        let ctx = ui.ctx();
        let held = |mut entries: Vec<Entry>| {
            for entry in &mut entries {
                if let Entry::Item(item) = entry {
                    item.enabled &= self.count > 0;
                }
            }
            entries
        };
        let sort = Submenu::new(
            "menu-sort-by",
            tr(ctx, "menu-sort-by"),
            held(self.sort_entries(ui)),
        );
        let size = Submenu::new(
            "menu-thumbnail-size",
            tr(ctx, "menu-thumbnail-size"),
            held(self.size_entries(ui)),
        );
        let mut entries = vec![sort.into(), size.into(), Entry::Separator];
        entries.extend(self.option_entries(ui));
        entries
    }

    /// The browser bar's options menu, hung from the pointer where `toolbar` was
    /// right-clicked: [`BrowserBarAction::OPTIONS`], Show Labels, checked while the captions
    /// show, then Position › Left, Right, Bottom, the one in use checked, then Help, a line
    /// before it, drawn disabled where it cannot run, saying why. Returns what was chosen,
    /// and whether it was Help.
    fn options(&self, ui: &Ui, toolbar: &Response) -> (Option<BrowserBarAction>, bool) {
        let ctx = ui.ctx();
        let id = toolbar.id.with("options");
        if touch::secondary_clicked(toolbar, Secondary::Menu)
            && let Some(at) = toolbar.interact_pointer_pos()
        {
            let entries = self.option_entries(ui);
            let anchor = Rect::from_min_size(at, vec2(0.0, 0.0));
            let request = Request::pull_down(anchor, tr(ctx, "browser-bar-options"), entries);
            popup::open(ctx, id, request);
        }
        if popup::is_open(ctx, id) {
            popup::show(ctx);
        }
        match popup::answer(ctx, id) {
            Some(Answer::Chosen(chosen)) if chosen == HELP => (None, true),
            Some(Answer::Chosen(chosen)) => (BrowserBarAction::from_id(&chosen), false),
            _ => (None, false),
        }
    }
}

/// Select mode's toggle on the browser bar, `on` while it is, drawn disabled where not
/// `enabled`: `Some(the state asked)` as it is clicked.
fn select_toggle(ui: &mut Ui, on: bool, enabled: bool) -> Option<bool> {
    let t = theme(ui.ctx());
    let name = tr(ui.ctx(), "browser-select");
    let button = IconButton::new(Icon::Check, &name)
        .toggled(on)
        .enabled(enabled)
        .size(t.sizes.bar_button)
        .icon_size(t.sizes.icon_large)
        .show(ui);
    button.clicked().then_some(!on)
}

/// What a bar menu's choice `picked` is: an action, or whether it was Help.
fn resolve(picked: Option<String>) -> (Option<BrowserBarAction>, bool) {
    match picked {
        Some(chosen) if chosen == HELP => (None, true),
        Some(chosen) => (BrowserBarAction::from_id(&chosen), false),
        None => (None, false),
    }
}

/// The browser bar's count, `selected` of the `total` photos shown, centred in `room`, in
/// `text_secondary`: in a row "3/120" on one line, in the column a stacked fraction, 3 over
/// a thin rule over 120, each number shrinking to fit the column's width, down to the
/// smallest text size, with no digit grouping, and over 99,999 in thousands ("123k"); "120"
/// alone with none selected. To screen readers a label, `id`, named in words and polite as
/// it changes, whose words are its tooltip too. Not drawn where it does not fit.
fn count(ui: &Ui, room: Rect, id: Id, selected: usize, total: usize, stacked: bool) {
    let t = theme(ui.ctx());
    let words = translator(ui.ctx());
    let mut args = Args::new();
    args.set("selected", selected);
    args.set("total", total);
    let said = if selected > 0 {
        words.text_with("browser-selected-count", Some(&args))
    } else {
        words.text_with("browser-photo-count", Some(&args))
    };
    let colour = t.colors.text_secondary;
    let (largest, smallest) = (t.text.small, t.text.caption);
    // `text` at the largest size that fits `width`, in quarter points, never under the
    // smallest; none where even that is too wide.
    let fit = |text: String, width: f32| -> Option<std::sync::Arc<Galley>> {
        let painter = ui.painter();
        let at = |size| painter.layout_no_wrap(text.clone(), FontId::proportional(size), colour);
        let mut size = largest;
        loop {
            let galley = at(size);
            if galley.size().x <= width {
                return Some(galley);
            }
            if size <= smallest {
                return None;
            }
            size = (size - 0.25).max(smallest);
        }
    };
    let drawn = if stacked {
        // A number as the column writes it: no grouping, and in thousands past 99,999.
        let number = |n: usize| {
            let digits = |n: usize| words.format_number(n as f64, 0, false);
            if n > 99_999 {
                let mut args = Args::new();
                args.set("thousands", digits(n / 1000));
                words.text_with("browser-count-thousands", Some(&args))
            } else {
                digits(n)
            }
        };
        // The column's whole width, short of its separator: 99,999 needs it.
        let width = room.width();
        let lines: Option<Vec<_>> = if selected > 0 {
            [selected, total]
                .into_iter()
                .map(|n| fit(number(n), width))
                .collect()
        } else {
            fit(number(total), width).map(|galley| vec![galley])
        };
        lines.and_then(|lines| fraction(ui, room, lines, colour))
    } else {
        let shown = words.text_with("browser-count", Some(&args));
        fit(shown, room.width()).map(|galley| {
            let rect = Rect::from_center_size(room.center(), galley.size());
            ui.painter().galley(rect.min, galley, colour);
            rect
        })
    };
    // A label whose words screen readers hear, wherever it is drawn or would be.
    let response = ui.interact(drawn.unwrap_or(room), id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
    // The words are the tooltip too, so a count too wide to draw can still be read.
    response.tip(said);
}

/// `lines`, one number or two, centred in `room` one over another, a thin rule between
/// two as a fraction's; where they lie, or nothing where they are taller than `room`.
fn fraction(
    ui: &Ui,
    room: Rect,
    lines: Vec<std::sync::Arc<Galley>>,
    colour: egui::Color32,
) -> Option<Rect> {
    let t = theme(ui.ctx());
    let gap = t.spacing.xxs;
    let rule = t.shape.hairline;
    let wide = lines.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let between = gap + rule + gap;
    let height = lines.iter().map(|g| g.size().y).sum::<f32>()
        + between * (lines.len().saturating_sub(1)) as f32;
    if height > room.height() {
        return None;
    }
    let rect = Rect::from_center_size(room.center(), vec2(wide, height));
    let mut y = rect.top();
    for (i, galley) in lines.into_iter().enumerate() {
        if i > 0 {
            let at = y + gap + rule / 2.0;
            let line = Stroke::new(rule, colour);
            ui.painter().hline(rect.x_range(), at, line);
            y += between;
        }
        let x = room.center().x - galley.size().x / 2.0;
        let below = galley.size().y;
        ui.painter().galley(pos2(x, y), galley, colour);
        y += below;
    }
    Some(rect)
}

/// The panel's empty state, centred in `area`: a struck-through photo, `message` under it
/// and `hint`, smaller, under that, all muted, each line wrapped to the area's width so a
/// column at a side holds them too.
fn empty(ui: &Ui, area: Rect, message: &str, hint: Option<&str>) {
    let t = theme(ui.ctx());
    let painter = ui.painter_at(area);
    let colour = t.colors.text_secondary;
    let width = (area.width() - 2.0 * t.spacing.m).max(0.0);
    let centred = |text: &str, size: f32| {
        let mut job = egui::text::LayoutJob::simple(
            text.to_owned(),
            egui::FontId::proportional(size),
            colour,
            width,
        );
        job.halign = Align::Center;
        painter.layout_job(job)
    };
    let message = centred(message, t.text.body);
    let hint = hint.map(|hint| centred(hint, t.text.small));
    let icon = Icon::PhotoOff.size();
    let mut height = icon + t.spacing.s + message.size().y;
    if let Some(hint) = &hint {
        height += t.spacing.xxs + hint.size().y;
    }
    let mut y = area.center().y - height / 2.0;
    let x = area.center().x;
    Icon::PhotoOff.paint(
        &painter,
        Rect::from_min_size(pos2(x - icon / 2.0, y), vec2(icon, icon)),
        colour,
    );
    y += icon + t.spacing.s;
    let below = message.size().y;
    painter.galley(pos2(x, y), message, colour);
    if let Some(hint) = hint {
        painter.galley(pos2(x, y + below + t.spacing.xxs), hint, colour);
    }
}

/// The Browser's height with `lines` rows of thumbnails of `size`, their captions counted
/// while `labels` show: the separator, the cells with the same room for their rings above
/// and below, and the scroll bar's lane; at least the browser bar's column at its left end
/// (`bar_column`), which fits beside the cells of one Small row, in Touch mode too.
pub fn browser_height(ctx: &egui::Context, size: ThumbnailSize, labels: bool, lines: usize) -> f32 {
    let t = theme(ctx);
    let cells =
        t.shape.separator_width + lines_across(size.cell(labels).y, lines.max(1)) + SCROLL_BAR;
    cells.max(bar_column(ctx))
}

/// The height the browser bar needs as a column at the Browser's left end: the separator,
/// and its two buttons stacked with the room round them, Sort and Zoom, in Touch mode
/// Select mode's toggle and ⋯ (decision 94).
fn bar_column(ctx: &egui::Context) -> f32 {
    let t = theme(ctx);
    t.shape.separator_width + 2.0 * t.sizes.bar_button + t.spacing.xs + 2.0 * t.spacing.xs
}

/// The Browser's width at a side with `lines` columns of thumbnails of `size`: the
/// separator, the cells with the same room for their rings either side, and the scroll
/// bar's lane; at least the browser bar's row across its top (`bar_row`), which fits one
/// column of Small cells, in Touch mode too.
pub fn browser_width(ctx: &egui::Context, size: ThumbnailSize, lines: usize) -> f32 {
    let cells =
        theme(ctx).shape.separator_width + lines_across(size.side(), lines.max(1)) + SCROLL_BAR;
    cells.max(bar_row(ctx))
}

/// The width the browser bar needs as a row across the Browser's top: the separator, and
/// its two buttons side by side with the room either end, Sort and Zoom, in Touch mode
/// Select mode's toggle and ⋯ (decision 94).
fn bar_row(ctx: &egui::Context) -> f32 {
    let t = theme(ctx);
    t.shape.separator_width + 2.0 * t.sizes.bar_button + t.spacing.xxs + 2.0 * t.spacing.m
}

/// How thick the Browser is at `position` with `lines` lines of thumbnails of `size`,
/// their captions counted while `labels` show: its height at the bottom, its width at a
/// side.
pub fn browser_thickness(
    ctx: &egui::Context,
    position: BrowserPosition,
    size: ThumbnailSize,
    labels: bool,
    lines: usize,
) -> f32 {
    if position.is_column() {
        browser_width(ctx, size, lines)
    } else {
        browser_height(ctx, size, labels, lines)
    }
}

/// The most lines of thumbnails of `size`, their captions counted while `labels` show, the
/// Browser at `position` can show in `room` points of its thickness, at least one
/// (`docs/gui.md`, Its size: at most half the window).
pub fn browser_lines(
    ctx: &egui::Context,
    position: BrowserPosition,
    size: ThumbnailSize,
    labels: bool,
    room: f32,
) -> usize {
    let mut lines = 1;
    while browser_thickness(ctx, position, size, labels, lines + 1) <= room {
        lines += 1;
    }
    lines
}

/// The photo a key sends the focus to from cell `i`, taking the keys it uses: along the
/// strip (← and → in a row, ↑ and ↓ in a column), to the same place in the next or previous
/// line across, the last photo where the last line is short; across it, to the cell beside
/// it in its own line, and nothing at the line's end; Home and End to the first and last;
/// each with `modifiers` held exactly, none for the Browser, Shift for a sheet's range.
pub(super) fn keyed(
    ui: &Ui,
    id: Id,
    i: usize,
    cells: &Cells,
    modifiers: Modifiers,
) -> Option<usize> {
    keep_keys(
        ui.ctx(),
        id,
        EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        },
    );
    let (count, lines) = (cells.count, cells.lines);
    let last = count - 1;
    let line = i % lines;
    let (next, previous, beside, before) = if cells.column {
        (
            Key::ArrowDown,
            Key::ArrowUp,
            Key::ArrowRight,
            Key::ArrowLeft,
        )
    } else {
        (
            Key::ArrowRight,
            Key::ArrowLeft,
            Key::ArrowDown,
            Key::ArrowUp,
        )
    };
    ui.input_mut(|input| {
        let mut key = |key| input.consume_key(modifiers, key);
        if key(next) {
            // The next line across, where there is one.
            (i / lines < last / lines).then(|| (i + lines).min(last))
        } else if key(previous) {
            i.checked_sub(lines)
        } else if key(beside) {
            (line + 1 < lines && i < last).then_some(i + 1)
        } else if key(before) {
            (line > 0).then(|| i - 1)
        } else if key(Key::Home) {
            Some(0)
        } else if key(Key::End) {
            Some(last)
        } else {
            None
        }
    })
    .filter(|target| *target != i)
}

/// What the panel's empty space over `rect`, the widget `id` under the cells, was asked this
/// frame: whether the primary button clicked it with no modifier held, Select None being
/// the keys' way, and where a right-click, or the Mac's Control-click, asked for the
/// Browser's own menu. It takes no focus and has no node of its own.
fn space(ui: &Ui, rect: Rect, id: Id) -> (bool, Option<egui::Pos2>) {
    let response = ui.interact(rect, id, Sense::CLICK);
    let menu = context_click(ui.ctx(), &response)
        .then(|| response.interact_pointer_pos())
        .flatten();
    (response.clicked() && plain(ui), menu)
}

/// Whether the primary button last came up this frame with no modifier held, as the event
/// says: Ctrl or Shift let go in the same frame still counts.
fn plain(ui: &Ui) -> bool {
    ui.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
                ..
            } => Some(modifiers.is_none()),
            _ => None,
        })
    })
    .unwrap_or(false)
}

/// Whether Ctrl+Space was pressed on the cell focused, taking the key, which toggles its
/// photo's selection: with Ctrl, Cmd on the Mac, or the Mac's Control, since Spotlight holds
/// Cmd+Space there. A key held toggles it once.
fn toggled(ui: &Ui) -> bool {
    ui.input_mut(|input| {
        let mut pressed = false;
        input.events.retain(|event| match event {
            egui::Event::Key {
                key: Key::Space,
                pressed: true,
                repeat,
                modifiers,
                ..
            } if (modifiers.command || modifiers.ctrl) && !modifiers.alt && !modifiers.shift => {
                pressed |= !repeat;
                false
            }
            _ => true,
        });
        pressed
    })
}

/// Where the cells lie in the scrolling strip: in a row, columns of `lines` cells, each
/// filled from the top before the next; in a column, rows of `lines`, each filled from the
/// left before the next.
pub(super) struct Cells {
    pub(super) count: usize,
    pub(super) lines: usize,
    /// A cell's size, its caption counted, in points.
    pub(super) cell: egui::Vec2,
    /// Whether the strip runs up and down.
    pub(super) column: bool,
}

impl Cells {
    /// Grid's cells (`docs/gui.md`, Grid): `count` of them in rows down a room `width`
    /// points wide, its scroll bar's lane included, as many to a row as fit at `cell`'s
    /// width with the strip's edges and gaps, each stretched so the row fills the room,
    /// and as high as `cell`.
    fn grid(count: usize, cell: egui::Vec2, width: f32) -> Cells {
        let room = width - SCROLL_BAR - 2.0 * TOP;
        let lines = (((room + GAP) / (cell.x + GAP)).floor() as usize).max(1);
        let stretched = (room - (lines - 1) as f32 * GAP) / lines as f32;
        Cells {
            count,
            lines,
            cell: vec2(stretched.max(cell.x), cell.y),
            column: true,
        }
    }

    /// A cell's extent along the strip and across it.
    fn extents(&self) -> (f32, f32) {
        if self.column {
            (self.cell.y, self.cell.x)
        } else {
            (self.cell.x, self.cell.y)
        }
    }

    /// Between one cell and the next along the strip: wider down a column, so a caption
    /// sits nearer its own picture than the next one.
    fn gap(&self) -> f32 {
        if self.column { COLUMN_GAP } else { GAP }
    }

    /// From one cell's start to the next's, along the strip and across it.
    fn pitch(&self) -> (f32, f32) {
        let (along, across) = self.extents();
        (along + self.gap(), across + GAP)
    }

    /// Before the first line along the strip and after the last, so the first and last
    /// cells' rings stay inside it, as across it.
    fn lead(&self) -> f32 {
        TOP
    }

    /// The strip's content: every line along it and the lines across, each with room
    /// before and after.
    pub(super) fn size(&self) -> egui::Vec2 {
        let majors = self.count.div_ceil(self.lines) as f32;
        let along = self.lead() * 2.0 + majors * self.pitch().0 - self.gap();
        let across = lines_across(self.extents().1, self.lines);
        if self.column {
            vec2(across, along)
        } else {
            vec2(along, across)
        }
    }

    /// Cell `i`'s rectangle, its square and caption, the content starting at `origin`.
    pub(super) fn rect(&self, origin: egui::Pos2, i: usize) -> Rect {
        let (major, line) = (i / self.lines, i % self.lines);
        let (pitch_along, pitch_across) = self.pitch();
        let along = self.lead() + major as f32 * pitch_along;
        let across = TOP + line as f32 * pitch_across;
        let at = if self.column {
            vec2(across, along)
        } else {
            vec2(along, across)
        };
        Rect::from_min_size(origin + at, self.cell)
    }

    /// The cells in sight, or partly, in `viewport`, the content's own coordinates.
    pub(super) fn visible(&self, viewport: Rect) -> Range<usize> {
        let range = if self.column {
            viewport.y_range()
        } else {
            viewport.x_range()
        };
        let pitch = self.pitch().0;
        let (start, end) = (range.min - self.lead(), range.max - self.lead());
        let first = (start / pitch).floor().max(0.0) as usize;
        let last = (end / pitch).ceil().max(0.0) as usize;
        let end = (last * self.lines).min(self.count);
        (first * self.lines).min(end)..end
    }
}

/// How far `lines` lines of cells `extent` points across reach across the strip, with the
/// room before the first and after the last.
fn lines_across(extent: f32, lines: usize) -> f32 {
    TOP + lines as f32 * (extent + GAP) - GAP + TOP
}
