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

//! The popup service (`docs/gui.md`, Popups; decision 40): a caller opens a [`Request`], a
//! plain list of entries hung from an anchor, under an id of its choosing, and reads the
//! [`Answer`] on the frame it arrives, a later one, as it would a click. A caller never
//! draws a list itself, and the service knows nothing of actions or the app: an entry is
//! words, an icon where it has one, and a string id.
//!
//! The app draws the open popups once a frame with [`show`], before it reads their
//! answers; their keys are theirs before the frame begins, whatever has the focus.
//!
//! Every popup in the app goes through it: the Toolbar's menu button and » and the Tools
//! panel's » and ⋮ are pull-downs, as are the context menus
//! (`components::context_menu`), and `Choice`'s list is a dropdown. Two drawn kinds hold
//! content of their own: the slider popup ([`slider`]), a control inside it, and the grid
//! ([`grid`]), a choice of icons in rows.
//!
//! The pull-down is drawn from the theme's tokens, which the Toolbar's menu button opens
//! on Windows and Linux (decision 39), and the dropdown, `Choice`'s list, with darktable's
//! type-to-filter (decision 42). A [`Service`] the app installs
//! shows the requests it takes itself, on the Mac AppKit's menus, and answers them through
//! [`answered`]; the drawn popups show the rest, and every request where none is installed:
//! on Windows and Linux, in the gallery and in the tests.

mod drawn;
mod filter;
pub mod grid;
pub mod slider;

use std::sync::Arc;

use egui::{Context, Id, Rect};

use crate::Icon;
use crate::access_key::words;

/// One line of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Item(Item),
    /// A line between groups.
    Separator,
    Submenu(Submenu),
    /// Words over the items under it, translated, as darktable's combobox section is: a
    /// choice's name over its options. Never chosen, and skipped by the keys and the
    /// pointer; on the Mac a disabled line.
    Heading(String),
    /// A group's title over the items indented under it, drawn as a tool's group titles are
    /// (small capitals in `text_secondary`) and read as a heading: a preset's group in a tool's
    /// presets. Never chosen and skipped by the keys and the pointer, as a heading; the
    /// drawn popup reads each item under it with the group, "Group, Item"; on the Mac a
    /// disabled line, the items under it indented.
    Group(String),
}

/// An item that answers with its id when chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    /// Its translated words, shown as given: an `&` is an ampersand.
    pub text: String,
    /// An icon before its words, in their colour, as the cursors' well's lists show each
    /// cursor's: drawn `sizes.icon_large` square, the words of every item of its level
    /// starting after it, and on the Mac the native item's image, tinted by AppKit as its
    /// words are. None for an item with none; a level where no item has one is drawn with
    /// no room for it.
    pub icon: Option<Icon>,
    /// The keys that run it, in the platform's spelling (`Ctrl+O`), shown at its end; the
    /// app's keymap handles them, never the menu.
    pub shortcut: Option<String>,
    /// For an item that turns something on or is the chosen one of a set: whether it is,
    /// shown by a check mark. None for a command.
    pub checked: Option<bool>,
    /// Whether it is one of a set of which one is chosen, a radio item to screen readers,
    /// rather than one that turns something on; only for an item that can be checked.
    pub radio: bool,
    /// A second line under its words, translated, in the small text in `text_secondary`:
    /// what the item stands for, as a pattern's choice shows its pattern. Drawn on every
    /// platform: AppKit's menus have no such line, so a request holding one is never the
    /// installed [`Service`]'s.
    pub detail: Option<String>,
    /// What screen readers call it, translated, in place of its words, where they alone
    /// would not say what choosing it does, as the Import tool's folder open now, which
    /// empties Subfolder too. None reads its words. Only the drawn popups have it, so a
    /// request holding one is never the installed [`Service`]'s.
    pub accessible_name: Option<String>,
    /// A disabled item is drawn so, reached by the keys and read as unavailable, and
    /// cannot be chosen.
    pub enabled: bool,
    /// What a pointer resting on the item says, translated: why a disabled one cannot be
    /// chosen.
    pub tip: Option<String>,
    /// The item shown and chosen in its place while Option (Alt on Windows and Linux) is
    /// held, as macOS's alternate menu items are: its own id, words, state and tip. None
    /// for an item with none.
    pub alternate: Option<Box<Item>>,
    /// How many levels its words are indented, under the line above it that it belongs to
    /// (`NSMenuItem.indentationLevel` on the Mac): 0 for a line at the menu's edge.
    pub indent: u8,
}

impl Item {
    /// An enabled command; `text` is translated.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Item {
            id: id.into(),
            text: text.into(),
            icon: None,
            shortcut: None,
            checked: None,
            radio: false,
            enabled: true,
            tip: None,
            alternate: None,
            detail: None,
            accessible_name: None,
            indent: 0,
        }
    }

    /// Shows `icon` before its words.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// Makes it an item that can be checked, checked while `on`.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Makes it the item of a set whose one chosen is checked, chosen while `on`: a radio
    /// item to screen readers.
    pub fn radio(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self.radio = true;
        self
    }

    /// A second line under its words, translated, in the small text: what the item stands
    /// for.
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// What screen readers call it in place of its words, translated.
    pub fn accessible_name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = Some(name.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// What a pointer resting on it says, translated.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// Indents its words `levels` levels, under the line above.
    pub fn indented(mut self, levels: u8) -> Self {
        self.indent = levels;
        self
    }

    /// Shows `item` in its place while Option (Alt) is held; its own alternate is never
    /// shown.
    pub fn alternate(mut self, item: Item) -> Self {
        self.alternate = Some(Box::new(item));
        self
    }

    /// The item shown and chosen with Option (Alt) held or not, `held`: its alternate where
    /// it has one and the key is held, else itself.
    pub fn held(&self, held: bool) -> &Item {
        match &self.alternate {
            Some(alternate) if held => alternate,
            _ => self,
        }
    }
}

/// A submenu, opening to the side of its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submenu {
    /// Unique in its request, for [`Request::expanded`].
    pub id: String,
    /// Its translated words. At a menu's top, an `&` marks its access key, the letter
    /// after it (`&File`), and `&&` is an ampersand; the `&` is never shown. Below the
    /// top, the words are shown as given.
    pub text: String,
    pub entries: Vec<Entry>,
    /// How many levels its words are indented, as [`Item::indent`].
    pub indent: u8,
}

impl Submenu {
    pub fn new(id: impl Into<String>, text: impl Into<String>, entries: Vec<Entry>) -> Self {
        Submenu {
            id: id.into(),
            text: text.into(),
            entries,
            indent: 0,
        }
    }

    /// Indents its words `levels` levels, under the line above.
    pub fn indented(mut self, levels: u8) -> Self {
        self.indent = levels;
        self
    }

    /// Its access key, the letter after its `&`, if it has one.
    pub fn access_key(&self) -> Option<char> {
        words(&self.text).1.map(|(_, key)| key)
    }

    /// Its words as shown at a menu's top, without the `&` that marks its access key.
    pub fn shown(&self) -> String {
        words(&self.text).0
    }
}

impl From<Item> for Entry {
    fn from(item: Item) -> Self {
        Entry::Item(item)
    }
}

impl From<Submenu> for Entry {
    fn from(submenu: Submenu) -> Self {
        Entry::Submenu(submenu)
    }
}

/// What kind of popup a request is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A menu from a button, opening under it: the Toolbar's menu button.
    PullDown,
    /// A list of options for a value, opening under its control with its end edge on the
    /// control's and at least as wide: `Choice`'s. Its entries are items, the chosen one
    /// checked, which the highlight starts on; typed text filters it as darktable's combo
    /// boxes do (decision 42): the options it matches anywhere, whatever the case, show it
    /// in SemiBold and the others at half strength, and a character that matches none is
    /// dropped. Backspace takes the last back; Enter chooses the only match that can be,
    /// and the highlighted option when nothing is typed; ↑ and ↓ move among the options
    /// that can be chosen and match. On the Mac it is AppKit's pop-up menu, the chosen
    /// option over the control, with AppKit's type-select in place of the filter.
    Dropdown,
    /// darktable's fine control for a slider (decision 42): a square over the slider's row
    /// with the fan, the value following the pointer, drawn on every platform since it holds
    /// a control. Its answers are [`Answer::Live`] as the value moves, then [`Answer::Set`]
    /// as it closes keeping it or [`Answer::Cancelled`] as it closes putting back the value
    /// it opened with; one that never moved closes with [`Answer::Dismissed`].
    Slider,
    /// A choice of icons in rows, opening under its control with its end edge on the
    /// control's: the Customise Workspace window's tab icon picker. Its entries are items,
    /// the chosen one checked, each with its icon in [`Request::grid`]; the highlight starts
    /// on the chosen one, ← → ↑ ↓ move it a cell or a row, Enter or Space choose, and the
    /// pointer chooses the cell under it. Always drawn: it is no menu of text.
    Grid,
}

/// The words of a searchable dropdown ([`Request::searchable`]), translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    /// What its filter line says while nothing is typed.
    pub hint: String,
    /// What it says in place of the matches while the text typed matches nothing.
    pub none: String,
}

/// A popup to show: its entries, where it hangs from and its name for screen readers.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub kind: Kind,
    /// The control it hangs from, in points.
    pub anchor: Rect,
    /// Where a press is not outside the popup: the anchor, or more of the control it hangs
    /// from, such as a dropdown's whole row, so that a press there reaches the control
    /// and does not dismiss the popup before the control's own click can close it.
    pub inside: Rect,
    /// What screen readers call it, translated.
    pub name: String,
    pub entries: Vec<Entry>,
    /// The submenu at its top shown open as it opens, its first line chosen, by id: Alt
    /// with a menu's access key opens the menu button's menu at that menu. None opens it at
    /// its top.
    pub expanded: Option<String>,
    /// The control that opened it, which the focus goes back to as it closes. None gives
    /// it back to what had the focus as it opened, which a press leaves with nothing.
    pub opener: Option<Id>,
    /// A dropdown that takes typed text, as darktable's editable combobox
    /// (`dt_bauhaus_combobox_set_editable`): every character typed but a space before any
    /// is kept, shown on a line of its own over the options, which it still filters, and
    /// Enter chooses an enabled option whose words the text is, whatever the case, as
    /// darktable's does, and answers any other text ([`Answer::Typed`]).
    /// Always drawn: AppKit's list has no field to type in.
    pub typed: bool,
    /// A dropdown whose entries hold submenus and that its typed text searches
    /// ([`Request::searchable`]); `None` for every other.
    pub search: Option<Search>,
    /// What a [`Kind::Slider`] popup draws, plain data: the row's rectangles, the value,
    /// the span and the track's look. None for every other kind.
    pub slider: Option<Box<slider::Spec>>,
    /// What a [`Kind::Grid`] popup draws: each item's icon and the cells to a row. None for
    /// every other kind.
    pub grid: Option<Box<grid::Spec>>,
}

impl Request {
    /// A menu opening under `anchor`, at its top.
    pub fn pull_down(anchor: Rect, name: impl Into<String>, entries: Vec<Entry>) -> Self {
        Request {
            kind: Kind::PullDown,
            anchor,
            inside: anchor,
            name: name.into(),
            entries,
            expanded: None,
            opener: None,
            typed: false,
            search: None,
            slider: None,
            grid: None,
        }
    }

    /// A list of `items` for the value of the control at `anchor`, the chosen one checked.
    /// Choosing one answers with its id.
    pub fn dropdown(anchor: Rect, name: impl Into<String>, items: Vec<Item>) -> Self {
        Request {
            kind: Kind::Dropdown,
            anchor,
            inside: anchor,
            name: name.into(),
            entries: items.into_iter().map(Entry::Item).collect(),
            expanded: None,
            opener: None,
            typed: false,
            search: None,
            slider: None,
            grid: None,
        }
    }

    /// A dropdown of `entries` for the value of the control at `anchor`, with a filter line
    /// over them, which `search` words: the lens list's, whose entries are a heading, items,
    /// a separator and a submenu of items for each maker. Choosing an item answers with its
    /// id.
    ///
    /// Typed text, every character but a space before any, is kept and replaces the
    /// entries with one flat list of the items of every submenu and of the top that it
    /// matches, anywhere in their words, whatever the case, each shown as the submenu's
    /// words, a comma and the item's ("Fujifilm, XF16mmF1.4 R WR") and found by that; the
    /// matches are in SemiBold, the first is highlighted and Enter chooses the highlighted
    /// one. Backspace takes a character back, and with none left the entries return. With
    /// nothing typed the arrows, → and ← move through the entries and their submenus as a
    /// menu's do. A level taller than the window scrolls. Always drawn: AppKit's list has
    /// no field to type in.
    pub fn searchable(
        anchor: Rect,
        name: impl Into<String>,
        entries: Vec<Entry>,
        search: Search,
    ) -> Self {
        Request {
            kind: Kind::Dropdown,
            anchor,
            inside: anchor,
            name: name.into(),
            entries,
            expanded: None,
            opener: None,
            typed: false,
            search: Some(search),
            slider: None,
            grid: None,
        }
    }

    /// The slider popup of the row at `anchor`, drawn from `spec`.
    pub fn slider(anchor: Rect, name: impl Into<String>, spec: slider::Spec) -> Self {
        Request {
            kind: Kind::Slider,
            anchor,
            inside: anchor,
            name: name.into(),
            entries: Vec::new(),
            expanded: None,
            opener: None,
            typed: false,
            search: None,
            slider: Some(Box::new(spec)),
            grid: None,
        }
    }

    /// A grid of `cells` for the value of the control at `anchor`, each an item and its
    /// icon, `columns` to a row, the chosen one checked. Choosing one answers with its id.
    pub fn grid(
        anchor: Rect,
        name: impl Into<String>,
        cells: Vec<(Item, Icon)>,
        columns: usize,
    ) -> Self {
        let (items, icons): (Vec<Item>, Vec<Icon>) = cells.into_iter().unzip();
        Request {
            kind: Kind::Grid,
            anchor,
            inside: anchor,
            name: name.into(),
            entries: items.into_iter().map(Entry::Item).collect(),
            expanded: None,
            opener: None,
            typed: false,
            search: None,
            slider: None,
            grid: Some(Box::new(grid::Spec { icons, columns })),
        }
    }

    /// A dropdown that takes typed text ([`Request::typed`]).
    pub fn typed(mut self) -> Self {
        self.typed = true;
        self
    }

    /// A press anywhere in `control`, which holds the anchor, is not outside the popup.
    pub fn inside(mut self, control: Rect) -> Self {
        self.inside = control;
        self
    }

    /// Opens it with the submenu `id`, one at its top, already open.
    pub fn expanded(mut self, id: impl Into<String>) -> Self {
        self.expanded = Some(id.into());
        self
    }

    /// The focus goes back to `control`, the one that opened it, as it closes: a control
    /// pressed with the pointer has no focus to give back otherwise.
    pub fn opened_by(mut self, control: Id) -> Self {
        self.opener = Some(control);
        self
    }

    /// Whether an item of it, at any level, has a second line ([`Item::detail()`]), which
    /// only the drawn popups show.
    pub fn has_details(&self) -> bool {
        fn any(entries: &[Entry]) -> bool {
            entries.iter().any(|entry| match entry {
                Entry::Item(item) => item.detail.is_some(),
                Entry::Submenu(submenu) => any(&submenu.entries),
                Entry::Separator | Entry::Heading(_) | Entry::Group(_) => false,
            })
        }
        any(&self.entries)
    }

    /// Whether an item of it, at any level, has an accessible name of its own
    /// ([`Item::accessible_name()`]), which only the drawn popups give it.
    pub fn has_accessible_names(&self) -> bool {
        fn any(entries: &[Entry]) -> bool {
            entries.iter().any(|entry| match entry {
                Entry::Item(item) => item.accessible_name.is_some(),
                Entry::Submenu(submenu) => any(&submenu.entries),
                Entry::Separator | Entry::Heading(_) | Entry::Group(_) => false,
            })
        }
        any(&self.entries)
    }

    /// The index of its checked item at its top: a dropdown's chosen option.
    pub fn checked(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| matches!(entry, Entry::Item(item) if item.checked == Some(true)))
    }

    /// The submenu at its top whose access key is `letter`, whatever its case: what Alt
    /// with that letter opens.
    pub fn access_key(&self, letter: char) -> Option<&str> {
        let wanted = lowercase(letter);
        self.entries.iter().find_map(|entry| match entry {
            Entry::Submenu(submenu) if submenu.access_key().map(lowercase) == Some(wanted) => {
                Some(submenu.id.as_str())
            }
            _ => None,
        })
    }
}

/// How a popup closed.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// An item was chosen, by its id.
    Chosen(String),
    /// It closed with nothing chosen: Escape, Tab, a press outside it, or [`close`].
    Dismissed,
    /// A dropdown that takes typed text ([`Request::typed`]) closed on Enter with this
    /// text, the words of no enabled option it lists, for the control to read.
    Typed(String),
    /// A slider popup's value moved, still open: the last this frame. It is the one answer
    /// that comes before the popup closes.
    Live(f64),
    /// A slider popup closed keeping this value.
    Set(f64),
    /// A slider popup closed putting back the value it opened with, after it had moved.
    Cancelled,
}

/// A popup service that shows some requests itself (decision 40): on the Mac the app's,
/// which hands plain lists to AppKit. The app installs it with [`install`]; the drawn
/// popups show what it does not take.
pub trait Service: Send + Sync {
    /// Whether it shows `request` itself.
    fn takes(&self, request: &Request) -> bool;
    /// Shows `request` as the popup `id`, later if it must, and calls [`answered`] once it
    /// closes. [`open`] calls it inside a frame, holding nothing of egui's.
    fn open(&self, id: Id, request: Request);
    /// The app closed the popup `id` before it answered: forget it if it is still to show.
    /// An answer that comes all the same is dropped.
    fn close(&self, id: Id) {
        let _ = id;
    }
}

/// Installs `service` in `ctx`, in place of any before it: the requests it takes are its
/// own from then on.
pub fn install(ctx: &Context, service: Arc<dyn Service>) {
    drawn::with(ctx, |popups| popups.service = Some(service));
}

/// The installed service's answer for the popup `id` it showed: [`answer`] gives it on
/// the next frame, which this asks for, and the focus goes back to the popup's opener, or
/// what had the focus as it opened, chosen or not, as the window kept the focus while the
/// menu was open. Called between frames, as AppKit's menu answers once its own loop has
/// returned. Nothing for a popup no longer open.
pub fn answered(ctx: &Context, id: Id, answer: Answer) {
    drawn::with(ctx, |popups| popups.answered(id, answer));
    ctx.request_repaint();
}

/// Whether the installed [`Service`] takes `request`, showing it natively, not drawn here.
pub fn is_native(ctx: &Context, request: &Request) -> bool {
    let service = drawn::with(ctx, |popups| popups.service.clone());
    service.is_some_and(|service| service.takes(request))
}

/// Opens `request` as the popup `id`, in place of any open under that id. A request the
/// installed [`Service`] takes is the service's until it answers. Any other is drawn: it
/// shows from [`show`] on, takes the keyboard focus, and gives it back to its opener, or
/// to what had it, when it closes by the keys or a choice; opened in place of itself, to
/// what had it first. A frame that does not [`show`] a drawn one closes it, so it never
/// holds the keys unseen.
pub fn open(ctx: &Context, id: Id, request: Request) {
    ctx.add_plugin(drawn::Drawn);
    let restore = request.opener.or_else(|| ctx.memory(|m| m.focused()));
    let service = drawn::with(ctx, |popups| popups.service.clone());
    if let Some(service) = service.filter(|service| service.takes(&request)) {
        drawn::with(ctx, |popups| {
            popups.open_native(id, request.anchor, restore)
        });
        service.open(id, request);
        return;
    }
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let pass = ctx.cumulative_pass_nr();
    let state = (request.slider.as_deref()).map(|spec| slider::State::new(spec.clone(), ctx));
    drawn::with(ctx, |popups| {
        popups.open(id, request, restore, pointer, pass, state)
    });
    ctx.request_repaint();
}

/// Draws the open popups and takes what the pointer does to them: once a frame, before
/// their answers are read. A second call in the same pass does nothing, so a component
/// that opens a popup, as `Choice` does, may call it to have it drawn and answered in
/// the pass it opens in.
pub fn show(ctx: &Context) {
    drawn::show(ctx);
}

/// Puts `entries` in the place of the entries of the open searchable dropdown `id`
/// ([`Request::searchable`]), keeping its anchor, its opener and where it takes presses: a
/// list that was opened with a notice in its place until the names it holds arrived.
/// Nothing typed or chosen in it is kept: it starts again on its first line, as it would
/// opened with them. Does nothing for any other popup, or one that is closed.
pub fn replace(ctx: &Context, id: Id, entries: Vec<Entry>) {
    drawn::with(ctx, |popups| popups.replace(id, entries));
    ctx.request_repaint();
}

/// Closes the popup `id`, if it is open, with [`Answer::Dismissed`] and the focus given
/// back.
pub fn close(ctx: &Context, id: Id) {
    if let Some(Some(restore)) = shut(ctx, id) {
        ctx.memory_mut(|m| m.request_focus(restore));
    }
}

/// Closes the popup `id`, if it is open, with [`Answer::Dismissed`], leaving the focus
/// where it is: for a popup closing because something else takes the focus, as a dialog
/// an action opened.
pub fn dismiss(ctx: &Context, id: Id) {
    shut(ctx, id);
}

/// Closes every open popup, as [`dismiss`] does: for a shortcut that takes the focus
/// elsewhere, as Find a setting's Ctrl+F (Cmd+F) in Settings, whose letters must not go
/// on to a list left open.
pub fn dismiss_all(ctx: &Context) {
    for id in drawn::with(ctx, |popups| popups.open_ids()) {
        dismiss(ctx, id);
    }
}

/// Closes `id`, drawn or the service's, with [`Answer::Dismissed`], telling the service;
/// where the focus would go back, if it was open.
fn shut(ctx: &Context, id: Id) -> Option<Option<Id>> {
    let (restore, service) = drawn::with(ctx, |popups| {
        let native = popups.is_native(id);
        let restore = popups.close(id, Answer::Dismissed);
        (restore, popups.service.clone().filter(|_| native))
    });
    if let Some(service) = service {
        service.close(id);
    }
    restore
}

/// The id a pull-down hung from the button `button` opens under, so that the button can
/// tell, from its own id, that its menu is open.
pub fn button_menu(button: Id) -> Id {
    button.with("popup")
}

/// Whether any popup is open, drawn or the service's.
pub fn any_open(ctx: &Context) -> bool {
    drawn::with(ctx, |popups| popups.any_open())
}

/// Whether a press outside every popup closed a drawn one in this frame: the press still
/// reaches what lies under it, which a click that only closes a popup must not act on.
/// With [`any_open`], whether the frame's press is a popup's to dismiss.
pub fn closed_by_press(ctx: &Context) -> bool {
    let frame = ctx.cumulative_frame_nr();
    drawn::with(ctx, |popups| popups.pressed_out(frame))
}

/// Whether a popup is open with the pointer off it: what lies under the pointer is not the
/// popup's, so it shows no tooltip (`docs/gui.md`, Popups), as under a native menu.
pub fn pointer_off_open(ctx: &Context) -> bool {
    let at = ctx.input(|i| i.pointer.hover_pos());
    drawn::with(ctx, |popups| {
        popups.any_open() && !at.is_some_and(|at| popups.covers(at))
    })
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    anchor(ctx, id).is_some()
}

/// Whether the popup `id` is open and drawn here, not the installed [`Service`]'s, so a
/// fresh request opened in place of it shows at once.
pub fn is_drawn(ctx: &Context, id: Id) -> bool {
    is_open(ctx, id) && !drawn::with(ctx, |popups| popups.is_native(id))
}

/// Where the open popup `id` hangs from; None while it is closed.
pub fn anchor(ctx: &Context, id: Id) -> Option<Rect> {
    drawn::with(ctx, |popups| popups.anchor(id))
}

/// How the popup `id` closed, on the frame it did, once: read, it is gone.
pub fn answer(ctx: &Context, id: Id) -> Option<Answer> {
    drawn::with(ctx, |popups| popups.answer(id))
}

fn lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_finds_the_menu_at_the_top_with_its_access_key() {
        let request = Request::pull_down(
            Rect::NOTHING,
            "Menu",
            vec![
                Submenu::new("file", "&File", vec![]).into(),
                Item::new("about", "&About").into(),
                Submenu::new("view", "&View", vec![]).into(),
                Submenu::new("help", "Довідк&а", vec![]).into(),
            ],
        );
        assert_eq!(request.access_key('f'), Some("file"));
        assert_eq!(request.access_key('V'), Some("view"));
        assert_eq!(request.access_key('А'), Some("help"));
        // Only submenus carry access keys.
        assert_eq!(request.access_key('a'), None);
    }
}
