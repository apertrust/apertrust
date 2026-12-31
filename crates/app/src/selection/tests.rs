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

use super::*;
use crate::testing::mirror::mirror;
use crate::testing::paths::rooted;
use apertrust_engine::session::library::Photo;
use apertrust_engine::session::{Event, LibraryEvent, Selection, SessionError};
use apertrust_ui::components::{Sort, SortKey};

/// The folder `/photos` with photos `a` to `e`, in that order, as the Browser shows it,
/// the mirror, and every command sent, numbered from 1 as the session numbers them.
struct Folder {
    m: Mirror,
    order: Vec<PathBuf>,
    sent: Vec<Command>,
    /// The command whose new selection's first photo is to open ([`edit`]).
    waiting: Option<Waiting>,
}

impl Folder {
    /// With `active` opened, the first command.
    fn new(active: &str) -> Self {
        let order = ["a", "b", "c", "d", "e"].map(at).to_vec();
        let mut folder = Folder {
            m: mirror(),
            order,
            sent: Vec::new(),
            waiting: None,
        };
        open_listed(at(active), &mut folder.m, &mut sender(&mut folder.sent));
        folder
    }

    /// What `action` sends in a folder.
    fn browse(&mut self, action: BrowserAction) -> Vec<Command> {
        self.browse_in(action, false)
    }

    /// What `action` sends, in a folder or among photos opened alone.
    fn browse_in(&mut self, action: BrowserAction, alone: bool) -> Vec<Command> {
        let from = self.sent.len();
        browse(
            action,
            &self.order,
            alone,
            &mut self.waiting,
            &mut self.m,
            &mut sender(&mut self.sent),
        );
        self.sent[from..].to_vec()
    }

    /// The folder listed in the mirror, as the Browser shows it, sorted by file name
    /// with `descending` order: the photos `edited` have an edit, the rest none.
    fn listed(&mut self, edited: &[&str], descending: bool) {
        self.listed_by(100, edited, descending);
    }

    /// The folder listed as [`Folder::listed`] does, by the open numbered `open`.
    fn listed_by(&mut self, open: u64, edited: &[&str], descending: bool) {
        let folder = photos();
        self.m.folder.opening(folder.clone(), open);
        let name = "photos".to_owned();
        let opened = LibraryEvent::Opened {
            open,
            name,
            folder,
            card: None,
        };
        self.m.apply(Event::Library(opened));
        let photos = ["a", "b", "c", "d", "e"]
            .map(|name| Photo {
                name: format!("{name}.ARW"),
                size: 1,
                modified: None,
                edit: if edited.contains(&name) {
                    EditState::Edited
                } else {
                    EditState::None
                },
                rating: Default::default(),
                fields: Default::default(),
            })
            .to_vec();
        let listed = LibraryEvent::Listed {
            open,
            photos,
            done: true,
        };
        self.m.apply(Event::Library(listed));
        let key = SortKey::FileName;
        self.m.folder.sort(Sort { key, descending });
    }

    /// The photos `names` opened alone in the mirror, in that order, the Browser's.
    fn alone(&mut self, names: &[&str]) {
        let paths = names.iter().map(|name| at(name)).collect();
        self.m.folder.alone(50, paths);
    }

    /// What Edit's item sends for `command`.
    fn edit(&mut self, command: SelectionCommand) -> Vec<Command> {
        let from = self.sent.len();
        edit(
            command,
            &mut self.waiting,
            &mut self.m,
            &mut sender(&mut self.sent),
        );
        self.sent[from..].to_vec()
    }

    /// What Next Photo (`next`) or Previous Photo sends.
    fn step(&mut self, next: bool) -> Vec<Command> {
        let from = self.sent.len();
        step(next, &mut self.m, &mut sender(&mut self.sent));
        self.sent[from..].to_vec()
    }

    /// What waiting for the new selection's first photo sends, as after each event.
    fn open_first(&mut self) -> Vec<Command> {
        let from = self.sent.len();
        open_first(&mut self.waiting, &mut self.m, &mut sender(&mut self.sent));
        self.sent[from..].to_vec()
    }

    /// Sends `command`, as the app does, returning its number.
    fn select(&mut self, command: SelectionCommand) -> u64 {
        self.sent.push(Command::Selection(command.clone()));
        let number = self.sent.len() as u64;
        self.m.selecting(&command, number);
        number
    }

    /// The session tells `photos` selected, `active` active, through command `through`.
    fn fact(&mut self, photos: &[&str], active: Option<&str>, through: u64) {
        self.fact_keeping(photos, active, through, false);
    }

    /// [`Folder::fact`], with `previous` whether the session keeps an earlier selection.
    fn fact_keeping(
        &mut self,
        photos: &[&str],
        active: Option<&str>,
        through: u64,
        previous: bool,
    ) {
        self.m.apply(Event::Selection(Selection {
            photos: photos.iter().map(|name| at(name)).collect(),
            active: active.map(at),
            previous,
            through,
        }));
    }

    /// The session tells `photos` selected, `active` active, an earlier selection kept,
    /// through every command sent.
    fn told_keeping(&mut self, photos: &[&str], active: Option<&str>) {
        let through = self.sent.len() as u64;
        self.fact_keeping(photos, active, through, true);
    }

    /// The session tells `photos` selected, `active` active, through every command sent.
    fn told(&mut self, photos: &[&str], active: Option<&str>) {
        let through = self.sent.len() as u64;
        self.fact(photos, active, through);
    }

    /// The session refuses command `command`.
    fn refused(&mut self, command: u64, error: SessionError) {
        let error = Box::new(error);
        (self.m).apply(Event::Failed(SessionError::Refused { command, error }));
    }
}

/// The folder of the photos, absolute on every system, as the session names photos: a
/// photo opened alone is looked up by its absolute path (`folder::same`), and on Windows
/// `/photos` has no drive, so is not absolute.
fn photos() -> PathBuf {
    rooted("/photos")
}

fn at(name: &str) -> PathBuf {
    photos().join(format!("{name}.ARW"))
}

/// The photo `a` as the session opens it, numbered `open`, at [`at`]'s path.
fn photo(open: u64) -> apertrust_engine::session::Photo {
    apertrust_engine::session::Photo {
        path: at("a"),
        ..crate::testing::mirror::photo(open)
    }
}

fn sender(sent: &mut Vec<Command>) -> impl FnMut(Command) -> u64 + '_ {
    |command| {
        sent.push(command);
        sent.len() as u64
    }
}

fn selection(command: SelectionCommand) -> Command {
    Command::Selection(command)
}

fn not_listed(name: &str) -> SessionError {
    SessionError::NotInCollection { photo: at(name) }
}

/// A click opens the photo: one outside the selection is selected alone by its open,
/// one of several selected keeps the selection, and the active photo's own cell sends
/// nothing.
#[test]
fn a_click_opens_the_photo_keeping_a_selection_that_holds_it() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    // c, not selected, is selected alone by its open.
    assert_eq!(f.browse(BrowserAction::Open(2)), [Command::Open(at("c"))]);
    assert_eq!(f.m.photo.asked(), Some(at("c").as_path()));
    assert!(f.m.selected_alone(&at("c")));
    // d, one of three selected: active, the three staying.
    f.told(&["b", "c", "d"], Some("c"));
    assert_eq!(f.browse(BrowserAction::Open(3)), [Command::Open(at("d"))]);
    f.told(&["b", "c", "d"], Some("d"));
    assert_eq!(f.m.selected_count(), 3);
    // The active photo's own cell: nothing, however many are selected.
    assert!(f.browse(BrowserAction::Open(3)).is_empty());
    assert_eq!(f.m.selected_count(), 3);
}

/// A click on a photo shown outside the selection selects it alone though Select All,
/// sent before it and not yet told, would select it first and the open keep them all.
#[test]
fn a_click_outside_the_selection_before_select_all_is_told_selects_the_photo_alone() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    f.edit(SelectionCommand::All);
    let all = f.sent.len() as u64;
    let alone = selection(SelectionCommand::Set(vec![at("c")]));
    let sent = f.browse(BrowserAction::Open(2));
    assert_eq!(sent, [Command::Open(at("c")), alone]);
    assert!(f.m.selected_alone(&at("c")));
    // Select All told, the click not yet: still c alone, as the session will make it.
    f.fact(&["a", "b", "c", "d", "e"], Some("a"), all);
    assert!(f.m.selected_alone(&at("c")));
    // With nothing pending, a click outside the selection sends the open alone.
    f.told(&["c"], Some("c"));
    assert_eq!(f.browse(BrowserAction::Open(3)), [Command::Open(at("d"))]);
}

/// A cell's menu opens its photo first, as a click does: one in the selection keeps it;
/// one outside it is selected alone; the active one opens nothing.
#[test]
fn a_cell_s_menu_opens_its_photo_keeping_the_selection_that_holds_it() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["b", "c", "d"], Some("c"));
    let menu = |f: &mut Folder, i: usize| {
        let from = f.sent.len();
        open_for_menu(i, &f.order, false, &mut f.m, &mut sender(&mut f.sent));
        f.sent[from..].to_vec()
    };
    assert_eq!(menu(&mut f, 3), [Command::Open(at("d"))]);
    f.told(&["b", "c", "d"], Some("d"));
    assert!(menu(&mut f, 3).is_empty());
    // Outside the selection, the open selects it alone, as the session does.
    assert_eq!(menu(&mut f, 0), [Command::Open(at("a"))]);
    assert!(f.m.selected_alone(&at("a")));
}

/// Ctrl-click adds a photo to the selection, the active photo staying as it is; on a
/// selected photo not active it removes it, the active photo staying too.
#[test]
fn ctrl_click_adds_or_removes_the_photo_the_active_one_staying() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    let add = selection(SelectionCommand::Add(at("c")));
    assert_eq!(f.browse(BrowserAction::ToggleSelected(2)), [add]);
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
    f.told(&["a", "c"], Some("a"));
    let remove = selection(SelectionCommand::Remove(at("c")));
    assert_eq!(f.browse(BrowserAction::ToggleSelected(2)), [remove]);
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
}

/// Ctrl-click on the active photo takes it out, closing it as File › Close does, and
/// opens the nearest selected photo in the Browser's order, the later of two as near;
/// with none left selected, no photo is active.
#[test]
fn ctrl_click_on_the_active_photo_makes_the_nearest_selected_one_active() {
    let remove = selection(SelectionCommand::Remove(at("c")));
    let mut f = Folder::new("c");
    f.told(&["a", "b", "c", "e"], Some("c"));
    let sent = f.browse(BrowserAction::ToggleSelected(2));
    assert_eq!(sent, [remove.clone(), Command::Open(at("b"))]);
    assert_eq!(f.m.photo.asked(), Some(at("b").as_path()));
    // b and d as near: the later.
    let mut f = Folder::new("c");
    f.told(&["b", "c", "d"], Some("c"));
    let sent = f.browse(BrowserAction::ToggleSelected(2));
    assert_eq!(sent[1], Command::Open(at("d")));
    // The only one selected: closed, none active.
    let mut f = Folder::new("c");
    f.told(&["c"], Some("c"));
    assert_eq!(f.browse(BrowserAction::ToggleSelected(2)), [remove]);
    assert!(matches!(f.m.photo, PhotoState::None));
}

/// Gestures before the session tells the selection read what the last ones did: a
/// click on a photo a Ctrl-click has just added opens it, the two staying selected.
#[test]
fn a_click_after_a_ctrl_click_not_yet_told_keeps_both_selected() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    f.browse(BrowserAction::ToggleSelected(1));
    assert_eq!(f.m.selected_count(), 2);
    assert_eq!(f.browse(BrowserAction::Open(1)), [Command::Open(at("b"))]);
    assert_eq!(f.m.selected_count(), 2);
}

/// Ctrl-click twice on a selected photo before the session tells either: the first
/// takes it out, the second adds it back.
#[test]
fn ctrl_click_twice_before_the_selection_is_told_removes_then_adds() {
    let mut f = Folder::new("a");
    f.told(&["a", "b"], Some("a"));
    let remove = selection(SelectionCommand::Remove(at("b")));
    assert_eq!(f.browse(BrowserAction::ToggleSelected(1)), [remove]);
    assert!(!f.m.is_selected(&at("b")));
    let add = selection(SelectionCommand::Add(at("b")));
    assert_eq!(f.browse(BrowserAction::ToggleSelected(1)), [add]);
    assert_eq!(f.m.selected_count(), 2);
}

/// The nearest selected photo passes over one whose removal the session has not told.
#[test]
fn the_nearest_selected_photo_skips_a_removal_not_yet_told() {
    let mut f = Folder::new("c");
    f.told(&["a", "b", "c", "d"], Some("c"));
    f.browse(BrowserAction::ToggleSelected(3));
    let remove = selection(SelectionCommand::Remove(at("c")));
    let sent = f.browse(BrowserAction::ToggleSelected(2));
    assert_eq!(sent, [remove, Command::Open(at("b"))]);
}

/// The mirror lays the commands sent over each fact until one includes them; a refused
/// command, a selection's, is taken back, another's leaves them, and one that leaves
/// the selection as shown still waits for its own fact.
#[test]
fn the_selection_sent_shows_until_a_fact_includes_it() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    // The Add, 2.
    f.browse(BrowserAction::ToggleSelected(1));
    assert_eq!(f.m.selected_count(), 2);
    // A fact through the open only, before the Add: still shown.
    f.fact(&["a"], Some("a"), 1);
    assert_eq!(f.m.selected_count(), 2);
    // Through the Add: the session's from now on, whatever it says.
    f.fact(&["a"], Some("a"), 2);
    assert!(f.m.selected_alone(&at("a")));
    // A Range refused: back to what the session told.
    let order = f.order.clone();
    let range = f.select(SelectionCommand::Range { to: at("e"), order });
    assert_eq!(f.m.selected_count(), 5);
    f.refused(range, not_listed("e"));
    assert!(f.m.selected_alone(&at("a")));
    // A command not of the selection refused leaves it.
    f.sent.push(Command::Close);
    let other = f.sent.len() as u64;
    f.select(SelectionCommand::Add(at("c")));
    f.refused(other, SessionError::NotLive);
    assert_eq!(f.m.selected_count(), 2);
    // Add(c) again, which changes nothing shown, waits for its own fact all the same.
    let again = f.select(SelectionCommand::Add(at("c")));
    f.fact(&["a"], Some("a"), again - 1);
    assert_eq!(f.m.selected_count(), 2);
    f.told(&["a", "c"], Some("a"));
    assert_eq!(f.m.selected_count(), 2);
}

/// A refused selection command takes back its own change alone: a later one sent before
/// the session answered stays shown, laid over what the session told.
#[test]
fn a_refusal_takes_back_its_own_command_alone() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    let order = f.order.clone();
    let range = f.select(SelectionCommand::Range { to: at("d"), order });
    let remove = f.select(SelectionCommand::Remove(at("b")));
    assert_eq!(f.m.selected_count(), 3);
    f.refused(range, not_listed("d"));
    // [a] told, the Remove of b laid over it.
    assert!(f.m.selected_alone(&at("a")));
    f.select(SelectionCommand::Set(vec![at("c")]));
    f.refused(remove, not_listed("b"));
    assert!(f.m.selected_alone(&at("c")));
}

/// An open that fails selects nothing: what it would have selected goes.
#[test]
fn a_failed_open_selects_nothing() {
    let mut f = Folder::new("a");
    f.told(&["a", "b"], Some("a"));
    open_listed(at("e"), &mut f.m, &mut sender(&mut f.sent));
    assert!(f.m.selected_alone(&at("e")));
    let open = f.sent.len() as u64;
    let error = Box::new(SessionError::Gpu("unreadable".to_owned()));
    f.m.apply(Event::Failed(SessionError::Open { open, error }));
    assert_eq!(f.m.selected_count(), 2);
    assert!(!f.m.is_selected(&at("e")));
}

/// Shift-click sends the range with the Browser's order, the active photo staying.
#[test]
fn shift_click_selects_the_range_in_the_browser_s_order() {
    let mut f = Folder::new("b");
    f.told(&["b"], Some("b"));
    let range = SelectionCommand::Range {
        to: at("d"),
        order: f.order.clone(),
    };
    assert_eq!(f.browse(BrowserAction::SelectRange(3)), [selection(range)]);
    assert_eq!(f.m.photo.asked(), Some(at("b").as_path()));
    assert_eq!(f.m.selected_count(), 3);
}

/// Among photos opened alone a click opens one, and Ctrl and Shift-click send nothing
/// yet.
#[test]
fn photos_opened_alone_take_no_selection_gesture() {
    let mut f = Folder::new("a");
    for action in [
        BrowserAction::ToggleSelected(1),
        BrowserAction::ToggleSelected(0),
        BrowserAction::SelectRange(2),
    ] {
        assert!(f.browse_in(action, true).is_empty());
    }
    let open = BrowserAction::Open(1);
    assert_eq!(f.browse_in(open, true), [Command::Open(at("b"))]);
}

/// A click on the Browser's empty space selects nothing as Select None does, closing the
/// active photo and opening none: with several selected, and with the active photo alone
/// selected too, which Select None leaves to File › Close. With nothing selected and no
/// photo open it sends nothing.
#[test]
fn a_click_on_empty_space_clears_the_selection_and_closes_the_photo() {
    let clear = [selection(SelectionCommand::Clear)];
    for photos in [&["a", "b", "c"][..], &["a"]] {
        let mut f = Folder::new("a");
        f.listed(&[], false);
        f.told(photos, Some("a"));
        assert_eq!(f.browse(BrowserAction::ClearSelection), clear, "{photos:?}");
        assert!(matches!(f.m.photo, PhotoState::None), "{photos:?}");
        assert_eq!(f.m.selected_count(), 0);
        f.told(&[], None);
        assert!(f.open_first().is_empty());
        assert!(matches!(f.m.photo, PhotoState::None));
        // Nothing selected and no photo open: nothing to clear.
        assert!(f.browse(BrowserAction::ClearSelection).is_empty());
    }
    // Selected with none open, as a Ctrl-click on the active photo leaves one.
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.m.closing();
    f.told(&["b"], None);
    assert_eq!(f.browse(BrowserAction::ClearSelection), clear);
    // Nothing shown selected while Select All waits to be told: it clears what All
    // will select.
    f.told(&[], None);
    f.edit(SelectionCommand::All);
    assert_eq!(f.m.selected_count(), 0);
    assert_eq!(f.browse(BrowserAction::ClearSelection), clear);
    f.told(&[], None);
    assert_eq!(f.m.selected_count(), 0);
}

/// A click on empty space ends the wait for the first photo of Invert's selection, so a
/// Ctrl-click after it only adds its photo, opening none once Invert is told.
#[test]
fn a_click_on_empty_space_ends_the_wait_for_the_first_photo() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["c"], Some("c"));
    f.edit(SelectionCommand::Invert);
    let invert = f.sent.len() as u64;
    f.browse(BrowserAction::ClearSelection);
    assert_eq!(f.waiting, None);
    f.browse(BrowserAction::ToggleSelected(1));
    f.fact(&["a", "b", "d", "e"], None, invert);
    assert!(f.open_first().is_empty());
    assert!(matches!(f.m.photo, PhotoState::None));
}

/// Among photos opened alone, the session's collection, a click on empty space selects
/// nothing as in a folder, closing the active photo and opening none, with it alone
/// selected too; with nothing selected and no photo open, nothing.
#[test]
fn a_click_on_empty_space_among_photos_opened_alone_clears_their_selection() {
    let clear = [selection(SelectionCommand::Clear)];
    let click = BrowserAction::ClearSelection;
    for photos in [&["c", "a"][..], &["a"]] {
        let mut f = Folder::new("a");
        f.alone(&["c", "a", "b"]);
        f.told(photos, Some("a"));
        assert_eq!(f.browse_in(click, true), clear, "{photos:?}");
        assert!(matches!(f.m.photo, PhotoState::None), "{photos:?}");
        assert_eq!(f.m.selected_count(), 0);
        f.told(&[], None);
        assert!(f.open_first().is_empty());
        assert!(f.browse_in(click, true).is_empty());
    }
}

/// Each of the Select menu's items sends its command; Select All keeps the active photo.
#[test]
fn edit_s_selection_items_send_their_commands() {
    for command in [
        SelectionCommand::All,
        SelectionCommand::Clear,
        SelectionCommand::Invert,
        SelectionCommand::Unedited,
    ] {
        let mut f = Folder::new("a");
        f.listed(&[], false);
        f.told(&["a"], Some("a"));
        assert_eq!(f.edit(command.clone()), [selection(command)]);
    }
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    f.edit(SelectionCommand::All);
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
    assert_eq!(f.waiting, None);
}

/// Select None closes the active photo, as the session does, and opens none.
#[test]
fn select_none_closes_the_active_photo_and_opens_none() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a", "b"], Some("a"));
    f.edit(SelectionCommand::Clear);
    assert!(matches!(f.m.photo, PhotoState::None));
    assert_eq!(f.m.selected_count(), 0);
    f.told(&[], None);
    assert!(f.open_first().is_empty());
}

/// Invert Selection closes the active photo, which it leaves out, and once the session
/// tells the new selection opens its first photo in the Browser's order; a fact before
/// the command's opens nothing, and an empty selection none.
#[test]
fn invert_dropping_the_active_photo_opens_the_first_of_the_new_selection() {
    let mut f = Folder::new("c");
    // e, d, c, b, a.
    f.listed(&[], true);
    f.told(&["a", "c"], Some("c"));
    let invert = f.sent.len() as u64 + 1;
    assert_eq!(
        f.edit(SelectionCommand::Invert),
        [selection(SelectionCommand::Invert)]
    );
    assert!(matches!(f.m.photo, PhotoState::None));
    assert!(f.open_first().is_empty());
    f.fact(&["a", "c"], Some("c"), invert - 1);
    assert!(f.open_first().is_empty());
    f.told(&["b", "d", "e"], None);
    assert_eq!(f.open_first(), [Command::Open(at("e"))]);
    assert_eq!(f.waiting, None);
    // Every photo selected: none left to open.
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a", "b", "c", "d", "e"], Some("a"));
    f.edit(SelectionCommand::Invert);
    f.told(&[], None);
    assert!(f.open_first().is_empty());
}

/// Select Unedited keeps the active photo where it has no edit; where it has one, it
/// closes it and opens the first of the new selection once the session tells it.
#[test]
fn select_unedited_closes_the_active_photo_only_where_it_has_an_edit() {
    let mut f = Folder::new("a");
    f.listed(&["b", "d"], false);
    f.told(&["a"], Some("a"));
    f.edit(SelectionCommand::Unedited);
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
    assert_eq!(f.waiting, None);
    let mut f = Folder::new("b");
    f.listed(&["b", "d"], false);
    f.told(&["b"], Some("b"));
    f.edit(SelectionCommand::Unedited);
    assert!(matches!(f.m.photo, PhotoState::None));
    f.told(&["a", "c", "e"], None);
    assert_eq!(f.open_first(), [Command::Open(at("a"))]);
}

/// A wait follows the newest of Edit's commands, so what opens is in the selection the
/// session ends with; a photo opened meanwhile ends it.
#[test]
fn the_first_photo_waits_for_the_newest_command_and_a_photo_opened_ends_it() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["c"], Some("c"));
    f.edit(SelectionCommand::Invert);
    let invert = f.sent.len() as u64;
    f.edit(SelectionCommand::Clear);
    f.fact(&["a", "b", "d", "e"], None, invert);
    assert!(f.open_first().is_empty());
    f.told(&[], None);
    assert!(f.open_first().is_empty());
    assert_eq!(f.waiting, None);
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["c"], Some("c"));
    f.edit(SelectionCommand::Invert);
    f.browse(BrowserAction::Open(1));
    f.told(&["b"], Some("b"));
    assert!(f.open_first().is_empty());
    assert_eq!(f.waiting, None);
}

/// The wait ends with its folder: a close, or the folder opened anew, before the
/// session tells the selection opens nothing, there or after Select All in the next.
#[test]
fn the_first_photo_waits_only_while_its_folder_stays_open() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["c"], Some("c"));
    f.edit(SelectionCommand::Invert);
    f.m.folder.closing(200);
    f.told(&["a", "b", "d", "e"], None);
    assert!(f.open_first().is_empty());
    assert_eq!(f.waiting, None);
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["c"], Some("c"));
    f.edit(SelectionCommand::Invert);
    f.listed_by(300, &[], false);
    f.edit(SelectionCommand::All);
    f.told(&["a", "b", "c", "d", "e"], None);
    assert!(f.open_first().is_empty());
    assert_eq!(f.waiting, None);
}

/// Each item is disabled where it would change nothing: Select All with every photo
/// selected, Select None with none or the active photo alone, Invert Selection and
/// Select Unedited with no collection, Select Unedited with every photo edited.
#[test]
fn edit_s_selection_items_rest_where_they_would_change_nothing() {
    let mut f = Folder::new("a");
    f.told(&["a"], Some("a"));
    // No folder open and no photos alone: no collection.
    assert_eq!(selectable(&f.m), Selectable::default());
    f.listed(&[], false);
    let listed = Selectable {
        all: true,
        none: false,
        invert: true,
        unedited: true,
        previous: false,
    };
    assert_eq!(selectable(&f.m), listed);
    f.told(&["a", "b", "c", "d", "e"], Some("a"));
    let every = Selectable {
        all: false,
        none: true,
        ..listed
    };
    assert_eq!(selectable(&f.m), every);
    // None active, one selected: Select None takes it out.
    f.m.closing();
    f.told(&["b"], None);
    assert!(selectable(&f.m).none);
    f.told(&[], None);
    assert!(!selectable(&f.m).none);
    let mut f = Folder::new("a");
    f.listed(&["a", "b", "c", "d", "e"], false);
    assert!(!selectable(&f.m).unedited);
}

/// Previous Selection is enabled while the session keeps an earlier selection of the
/// collection open, and rests while one sent waits to be told, which shows nothing at
/// once and holds the keys that read the selection.
#[test]
fn previous_selection_runs_while_the_session_keeps_an_earlier_selection() {
    let mut f = Folder::new("a");
    f.told_keeping(&["a"], Some("a"));
    // No folder open and no photos alone: no collection.
    assert!(!selectable(&f.m).previous);
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    assert!(!selectable(&f.m).previous);
    f.told_keeping(&["a"], Some("a"));
    assert!(selectable(&f.m).previous);
    let previous = selection(SelectionCommand::Previous);
    assert_eq!(f.edit(SelectionCommand::Previous), [previous]);
    assert!(f.m.selection_pending() && !selectable(&f.m).previous);
    assert!(f.m.selected_alone(&at("a")));
    assert_eq!(stepped(true, &f.m), None);
    f.told_keeping(&["a", "b", "c"], Some("a"));
    assert!(selectable(&f.m).previous);
    assert_eq!(f.m.selected_count(), 3);
    // Among photos opened alone too.
    f.alone(&["c", "a"]);
    assert!(selectable(&f.m).previous);
}

/// Previous Selection's active photo is the session's to open or close: once it tells
/// the selection, the app shows the photo it made active, opened under the command's
/// number, or none; the same photo opens nothing; a photo asked for meanwhile ends the
/// wait.
#[test]
fn previous_selection_shows_the_photo_the_session_made_active() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told_keeping(&["a"], Some("a"));
    f.edit(SelectionCommand::Previous);
    let previous = f.sent.len() as u64;
    // Not yet told: the photo stays.
    assert!(f.open_first().is_empty());
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
    f.told_keeping(&["b", "c", "d"], Some("c"));
    assert!(f.open_first().is_empty(), "the session opened it");
    assert!(matches!(&f.m.photo,
        PhotoState::Opening { path, open } if *path == at("c") && *open == previous));
    assert_eq!(f.waiting, None);
    assert_eq!(f.m.selected_count(), 3);
    // Back, with no active photo: closed.
    f.edit(SelectionCommand::Previous);
    f.told_keeping(&["a", "e"], None);
    f.open_first();
    assert!(matches!(f.m.photo, PhotoState::None));
    // The same photo active: nothing.
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told_keeping(&["a"], Some("a"));
    let open = f.m.photo.open();
    f.edit(SelectionCommand::Previous);
    f.told_keeping(&["a", "b"], Some("a"));
    f.open_first();
    assert_eq!(f.m.photo.open(), open);
    // A photo clicked before the session tells it: that one stays.
    f.edit(SelectionCommand::Previous);
    f.browse(BrowserAction::Open(4));
    let previous = f.sent.len() as u64 - 1;
    f.fact_keeping(&["a"], Some("a"), previous, true);
    f.open_first();
    assert_eq!(f.waiting, None);
    assert_eq!(f.m.photo.asked(), Some(at("e").as_path()));
}

/// Select None, then Previous Selection putting every photo back with a active, then
/// Select All before the session tells it: All changes nothing and tells nothing, yet
/// a shows once the fact includes Previous Selection, and its open's events are taken.
#[test]
fn previous_selection_then_a_command_that_tells_nothing_still_shows_its_photo() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    let every = ["a", "b", "c", "d", "e"];
    f.told_keeping(&every, Some("a"));
    f.edit(SelectionCommand::Clear);
    f.told_keeping(&[], None);
    f.edit(SelectionCommand::Previous);
    let previous = f.sent.len() as u64;
    f.edit(SelectionCommand::All);
    f.fact_keeping(&every, Some("a"), previous, true);
    f.open_first();
    assert!(matches!(&f.m.photo,
        PhotoState::Opening { path, open } if *path == at("a") && *open == previous));
    let opened = apertrust_engine::session::Photo {
        path: at("a"),
        ..crate::testing::mirror::photo(previous)
    };
    f.m.apply(Event::Opened(opened));
    assert!(matches!(&f.m.photo, PhotoState::Open(photo) if photo.open == previous));
}

/// A click on the Browser's empty space with no photo shown, a Previous Selection
/// waiting, ends the wait: the photo Previous would have shown is not opened once its
/// fact comes, since Select None was sent after it.
#[test]
fn an_empty_space_click_with_no_photo_ends_a_previous_selection_s_wait() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    let every = ["a", "b", "c", "d", "e"];
    f.told_keeping(&every, Some("a"));
    f.edit(SelectionCommand::Clear);
    f.told_keeping(&[], None);
    f.edit(SelectionCommand::Previous);
    let previous = f.sent.len() as u64;
    f.browse(BrowserAction::ClearSelection);
    assert_eq!(
        f.sent.last(),
        Some(&Command::Selection(SelectionCommand::Clear))
    );
    f.fact_keeping(&every, Some("a"), previous, true);
    f.open_first();
    assert!(matches!(f.m.photo, PhotoState::None));
}

/// With several selected, Next Photo and Previous Photo move the active photo through
/// them in the Browser's order, the selection staying; at either end they stop.
#[test]
fn next_and_previous_move_through_the_selection_which_stays() {
    let mut f = Folder::new("b");
    f.listed(&[], false);
    f.told(&["b", "d", "e"], Some("b"));
    assert_eq!(f.step(true), [Command::Open(at("d"))]);
    assert_eq!(f.step(true), [Command::Open(at("e"))]);
    assert_eq!(f.m.selected_count(), 3);
    // The last selected: nothing further, the item disabled.
    assert_eq!(stepped(true, &f.m), None);
    assert!(f.step(true).is_empty());
    assert_eq!(f.step(false), [Command::Open(at("d"))]);
    assert_eq!(f.step(false), [Command::Open(at("b"))]);
    assert!(f.step(false).is_empty());
    assert_eq!(f.m.selected_count(), 3);
    assert_eq!(f.m.photo.asked(), Some(at("b").as_path()));
}

/// With one selected, they go to the next or previous photo of the folder, selected
/// alone; at the folder's ends they stop.
#[test]
fn with_one_selected_next_and_previous_go_through_the_folder() {
    let mut f = Folder::new("b");
    f.listed(&[], false);
    f.told(&["b"], Some("b"));
    assert_eq!(f.step(true), [Command::Open(at("c"))]);
    assert!(f.m.selected_alone(&at("c")));
    assert_eq!(f.step(false), [Command::Open(at("b"))]);
    assert_eq!(f.step(false), [Command::Open(at("a"))]);
    assert!(f.step(false).is_empty());
    let mut f = Folder::new("e");
    f.listed(&[], false);
    f.told(&["e"], Some("e"));
    assert!(f.step(true).is_empty());
    assert_eq!(f.step(false), [Command::Open(at("d"))]);
}

/// They follow the Browser's sort: in descending file names, → from c is a among the
/// selected and b in the folder.
#[test]
fn next_and_previous_follow_the_browser_s_sort() {
    let mut f = Folder::new("c");
    // e, d, c, b, a.
    f.listed(&[], true);
    f.told(&["a", "c", "e"], Some("c"));
    assert_eq!(stepped(true, &f.m), Some(at("a")));
    assert_eq!(stepped(false, &f.m), Some(at("e")));
    f.told(&["c"], Some("c"));
    assert_eq!(f.step(true), [Command::Open(at("b"))]);
    assert_eq!(f.step(false), [Command::Open(at("c"))]);
    assert_eq!(f.step(false), [Command::Open(at("d"))]);
}

/// With no active photo, Next Photo opens the first selected and Previous Photo the
/// last; with no folder open, neither has a photo to go to.
#[test]
fn with_no_active_photo_next_and_previous_open_the_first_and_the_last() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.m.closing();
    f.told(&["b", "d"], None);
    assert_eq!(stepped(true, &f.m), Some(at("b")));
    assert_eq!(stepped(false, &f.m), Some(at("d")));
    let mut f = Folder::new("c");
    f.told(&["c"], Some("c"));
    assert_eq!((stepped(true, &f.m), stepped(false, &f.m)), (None, None));
}

/// A photo that fails to open is still where the keys go on from: Next Photo moves past
/// it, not back to the first.
#[test]
fn next_photo_moves_on_past_a_photo_that_failed_to_open() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    assert_eq!(f.step(true), [Command::Open(at("b"))]);
    let open = f.sent.len() as u64;
    let error = Box::new(SessionError::Gpu("unreadable".to_owned()));
    f.m.apply(Event::Failed(SessionError::Open { open, error }));
    assert_eq!(stepped(true, &f.m), Some(at("c")));
}

/// Next and Previous Photo wait for Invert Selection's answer: before it they would read
/// the selection Invert replaces, and their open would undo it.
#[test]
fn next_and_previous_wait_for_what_invert_selected() {
    let mut f = Folder::new("c");
    f.listed(&[], false);
    f.told(&["a", "c", "e"], Some("c"));
    f.edit(SelectionCommand::Invert);
    assert_eq!((stepped(true, &f.m), stepped(false, &f.m)), (None, None));
    f.told(&["b", "d"], None);
    assert_eq!(stepped(true, &f.m), Some(at("b")));
}

/// The photo open, `view_only` or not, as the session's `Opened` makes it: `a`, which
/// [`Folder::new`] opened as command 1.
fn opened_a(f: &mut Folder, view_only: bool) {
    use apertrust_engine::sidecar::{Problem, Reason, ViewOnly};
    let mut photo = photo(1);
    if view_only {
        photo.view_only = Some(ViewOnly {
            build: None,
            reason: Reason::Unreadable(Problem::End {
                copy: "00000000".to_owned(),
                end: "00000000000000ff".to_owned(),
            }),
        });
    }
    f.m.apply(Event::Opened(photo));
}

/// With one photo selected an export takes the photo open, as before; with none open,
/// or one open for viewing only, nothing, that one left out.
#[test]
fn an_export_of_one_photo_takes_the_photo_open() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    // Still opening: nothing to export yet.
    assert_eq!(exported(&f.m), Exported::default());
    assert!(!exportable(&f.m));
    opened_a(&mut f, false);
    let one = Exported {
        photos: vec![at("a")],
        left_out: 0,
        open_left_out: false,
    };
    assert_eq!(exported(&f.m), one);
    assert!(exportable(&f.m));
    // One selected: a style is the active photo's alone, naming none.
    assert!(batched(&f.m).is_empty());
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    opened_a(&mut f, true);
    let none = Exported {
        photos: Vec::new(),
        left_out: 1,
        open_left_out: true,
    };
    assert_eq!(exported(&f.m), none);
    assert!(!exportable(&f.m));
}

/// A photo on a camera card, open for viewing only, still exports, as its edit reads as
/// any other's (decision 85).
#[test]
fn an_export_takes_a_photo_on_a_camera_card() {
    use apertrust_engine::sidecar::{Reason, ViewOnly};
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a"], Some("a"));
    let mut photo = photo(1);
    photo.view_only = Some(ViewOnly {
        build: None,
        reason: Reason::Card("EOS_DIGITAL".to_owned()),
    });
    f.m.apply(Event::Opened(photo));
    let one = Exported {
        photos: vec![at("a")],
        left_out: 0,
        open_left_out: false,
    };
    assert_eq!(exported(&f.m), one);
    assert!(exportable(&f.m));
}

/// With several selected an export takes every one in the Browser's order, whatever is
/// open, leaving out those open for viewing only, the open one by its own state and the
/// rest by their listed edit; the selection stays as it was.
#[test]
fn an_export_of_several_takes_every_selected_photo_in_the_browser_s_order() {
    let mut f = Folder::new("a");
    // e, d, c, b, a.
    f.listed(&[], true);
    f.told(&["a", "c", "e"], Some("a"));
    let all = Exported {
        photos: vec![at("e"), at("c"), at("a")],
        left_out: 0,
        open_left_out: false,
    };
    assert_eq!(exported(&f.m), all);
    assert!(exportable(&f.m));
    assert_eq!(exported_count(&f.m), 3);
    assert_eq!(f.m.selected_count(), 3);
    // A style names them too, in the same order (decision 109).
    assert_eq!(batched(&f.m), [at("e"), at("c"), at("a")]);
    // c's sidecar unreadable, the open a view-only: e alone.
    let mut f = Folder::new("a");
    let folder = photos();
    f.m.folder.opening(folder.clone(), 100);
    let name = "photos".to_owned();
    f.m.apply(Event::Library(LibraryEvent::Opened {
        open: 100,
        name,
        folder,
        card: None,
    }));
    let newer = EditState::Unreadable("not an .apxmp".to_owned());
    let photos = [
        ("a", EditState::None),
        ("c", newer),
        ("e", EditState::Edited),
    ]
    .map(|(name, edit)| Photo {
        name: format!("{name}.ARW"),
        size: 1,
        modified: None,
        edit,
        rating: Default::default(),
        fields: Default::default(),
    })
    .to_vec();
    f.m.apply(Event::Library(LibraryEvent::Listed {
        open: 100,
        photos,
        done: true,
    }));
    f.told(&["a", "c", "e"], Some("a"));
    opened_a(&mut f, true);
    // A style names the view-only ones too, which the batch skips and names.
    assert_eq!(batched(&f.m), [at("a"), at("c"), at("e")]);
    let e = Exported {
        photos: vec![at("e")],
        left_out: 2,
        open_left_out: true,
    };
    assert_eq!(exported(&f.m), e);
    assert!(exportable(&f.m));
    assert_eq!(exported_count(&f.m), 1);
}

/// With no photo open, the rating's actions act on the folder's selected photos, one
/// among them, from the rating they share, a view-only photo, which the batch skips,
/// never deciding which way a toggle goes (decision 110).
#[test]
fn with_none_open_the_rating_is_the_selection_s_less_its_view_only_photos() {
    use apertrust_engine::session::Rating;
    let mut f = Folder::new("a");
    let folder = photos();
    f.m.folder.opening(folder.clone(), 100);
    let name = "photos".to_owned();
    f.m.apply(Event::Library(LibraryEvent::Opened {
        open: 100,
        name,
        folder,
        card: None,
    }));
    let red = Rating {
        labels: 0b1,
        ..Rating::default()
    };
    let newer = EditState::Unreadable("not an .apxmp".to_owned());
    let photos = [
        ("a", EditState::None, red),
        ("b", EditState::None, red),
        ("c", newer, Rating::default()),
    ]
    .map(|(name, edit, rating)| Photo {
        name: format!("{name}.ARW"),
        size: 1,
        modified: None,
        edit,
        rating,
        fields: Default::default(),
    })
    .to_vec();
    f.m.apply(Event::Library(LibraryEvent::Listed {
        open: 100,
        photos,
        done: true,
    }));
    f.m.closing();
    f.told(&["a", "b", "c"], None);
    assert_eq!(batched(&f.m), [at("a"), at("b"), at("c")]);
    assert_eq!(rateable(&f.m), Some(red));
    f.told(&["b"], None);
    assert_eq!(batched(&f.m), [at("b")]);
    assert_eq!(rateable(&f.m), Some(red));
    // Only a view-only photo: nothing the batch would change.
    f.told(&["c"], None);
    assert_eq!(rateable(&f.m), None);
}

/// The photos of a camera card are never written (decision 85), so with some selected and
/// none open the rating's actions rest, though a batch still names them.
#[test]
fn the_rating_rests_on_the_photos_of_a_camera_card() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.m.closing();
    f.told(&["a", "b"], None);
    assert!(rateable(&f.m).is_some());
    if let folder::Folder::Open(listing) = &mut f.m.folder.folder {
        listing.card = Some("EOS_DIGITAL".to_owned());
    }
    assert_eq!(rateable(&f.m), None);
    assert_eq!(batched(&f.m), [at("a"), at("b")]);
}

/// A batch on several photos marks each photo it changed edited as its change lands
/// (decision 109), and its end is the app's to say, a reaction.
#[test]
fn a_batch_s_change_marks_the_photo_edited_and_its_end_is_told() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched};
    let mut f = Folder::new("a");
    let folder = photos();
    f.m.folder.opening(folder.clone(), 100);
    let name = "photos".to_owned();
    f.m.apply(Event::Library(LibraryEvent::Opened {
        open: 100,
        name,
        folder,
        card: None,
    }));
    let photos = ["a", "c"]
        .map(|name| Photo {
            name: format!("{name}.ARW"),
            size: 1,
            modified: None,
            edit: EditState::None,
            rating: Default::default(),
            fields: Default::default(),
        })
        .to_vec();
    f.m.apply(Event::Library(LibraryEvent::Listed {
        open: 100,
        photos,
        done: true,
    }));
    let edit_of = |m: &Mirror, name: &str| match &m.folder.folder {
        folder::Folder::Open(listing) => {
            let at = listing.position(&at(name)).expect("listed");
            listing.photos[at].edit.clone()
        }
        _ => unreachable!("the folder is open"),
    };
    assert_eq!(edit_of(&f.m, "c"), EditState::None);
    f.m.apply(Event::Batch(BatchEvent::Changed {
        batch: BatchId(9),
        photo: at("c"),
        edit: EditState::Edited,
    }));
    assert_eq!(edit_of(&f.m, "c"), EditState::Edited);
    assert_eq!(edit_of(&f.m, "a"), EditState::None);
    let ended = BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action: BatchAction::Applied,
        what: Batched::Style("Warm film".to_owned()),
        named: 1,
        changed: vec![at("c")],
        skipped: Vec::new(),
        cancelled: false,
        moved: Vec::new(),
    };
    let reactions = f.m.apply(Event::Batch(ended.clone()));
    assert!(
        matches!(&reactions[..], [crate::mirror::Reaction::Batch(told)] if *told == ended),
        "{reactions:?}"
    );
}

/// While the folder is listed, a photo selected that the listing has not brought yet
/// is passed over, and the count says what the export takes.
#[test]
fn while_the_folder_is_listed_the_count_is_what_the_export_takes() {
    let mut f = Folder::new("a");
    let folder = photos();
    f.m.folder.opening(folder.clone(), 100);
    let name = "photos".to_owned();
    f.m.apply(Event::Library(LibraryEvent::Opened {
        open: 100,
        name,
        folder,
        card: None,
    }));
    let a = Photo {
        name: "a.ARW".to_owned(),
        size: 1,
        modified: None,
        edit: EditState::None,
        rating: Default::default(),
        fields: Default::default(),
    };
    f.m.apply(Event::Library(LibraryEvent::Listed {
        open: 100,
        photos: vec![a],
        done: false,
    }));
    f.told(&["a", "c"], Some("a"));
    assert_eq!(exported(&f.m).photos, [at("a")]);
    assert_eq!(exported_count(&f.m), 1);
}

/// The active photo, kept selected though the listing lacks it, is no photo of the
/// Browser's order: the export passes it over, and the count with it.
#[test]
fn an_active_photo_the_listing_lacks_is_not_counted() {
    let mut f = Folder::new("z");
    f.listed(&[], false);
    f.told(&["a", "b", "z"], Some("z"));
    assert_eq!(exported(&f.m).photos, [at("a"), at("b")]);
    assert_eq!(exported_count(&f.m), 2);
    // A style names it, first (decision 109).
    assert_eq!(batched(&f.m), [at("z"), at("a"), at("b")]);
}

/// A photo selected alone with none open, as a Ctrl-click with none active leaves it,
/// is what an export takes; the count follows what it takes.
#[test]
fn an_export_takes_a_photo_selected_with_none_open() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.m.closing();
    f.told(&["c"], None);
    let c = Exported {
        photos: vec![at("c")],
        left_out: 0,
        open_left_out: false,
    };
    assert_eq!(exported(&f.m), c);
    assert!(exportable(&f.m));
    assert_eq!(exported_count(&f.m), 1);
    // Nothing selected and none open: nothing.
    f.told(&[], None);
    assert_eq!(exported(&f.m), Exported::default());
    assert_eq!(exported_count(&f.m), 0);
}

/// While Select All is not yet told an export takes nothing, as the selection it reads
/// is the one Select All replaces; once told, every photo.
#[test]
fn an_export_waits_for_select_all_to_be_told() {
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a", "c"], Some("a"));
    f.edit(SelectionCommand::All);
    assert_eq!(exported(&f.m), Exported::default());
    assert!(!exportable(&f.m));
    f.told(&["a", "b", "c", "d", "e"], Some("a"));
    assert_eq!(exported(&f.m).photos.len(), 5);
    assert!(exportable(&f.m));
}

/// Export Again exports the photos selected as it runs, as the app makes its command
/// (`App::ask_export`): a selection changed since the last export is the one it takes.
#[test]
fn export_again_takes_the_selection_as_it_is_now() {
    let values = crate::export::Values::default();
    let places = crate::export::places();
    let again = |m: &Mirror| {
        let photos = exported(m).photos;
        crate::export_again::export(photos, &values, &places)
    };
    let command = |names: &[&str]| Command::Export {
        photos: names.iter().map(|name| at(name)).collect(),
        settings: values.settings(),
        places: places.clone(),
    };
    let mut f = Folder::new("a");
    f.listed(&[], false);
    f.told(&["a", "c"], Some("a"));
    assert_eq!(again(&f.m), command(&["a", "c"]));
    f.browse(BrowserAction::ToggleSelected(3));
    assert_eq!(again(&f.m), command(&["a", "c", "d"]));
}

/// Among photos opened alone, the session's collection, Select's items are enabled as in a
/// folder: Select All while one is not selected, Invert Selection with any, and Select
/// Unedited with any once the active photo is live, whose values say whether it leaves.
#[test]
fn edit_s_selection_items_rest_among_photos_alone_as_in_a_folder() {
    let mut f = Folder::new("a");
    f.alone(&["c", "a", "b"]);
    f.told(&["a"], Some("a"));
    let alone = Selectable {
        all: true,
        none: false,
        invert: true,
        unedited: true,
        previous: false,
    };
    // A still opening.
    let opening = Selectable {
        unedited: false,
        ..alone
    };
    assert_eq!(selectable(&f.m), opening);
    f.m.apply(Event::Opened(photo(1)));
    f.m.apply(Event::Values(crate::testing::mirror::report(0.0, 1)));
    assert_eq!(selectable(&f.m), alone);
    f.told(&["a", "b", "c"], Some("a"));
    let every = Selectable {
        all: false,
        none: true,
        ..alone
    };
    assert_eq!(selectable(&f.m), every);
    f.alone(&[]);
    assert!(!selectable(&f.m).invert && !selectable(&f.m).unedited);
}

/// Among photos opened alone, each item sends its command. Select Unedited leaves the
/// active photo to the session, which knows their edits. Invert Selection closes it and
/// opens the first of the new selection in the Browser's order, the order opened.
#[test]
fn edit_s_selection_items_act_over_photos_alone() {
    for command in [
        SelectionCommand::All,
        SelectionCommand::Clear,
        SelectionCommand::Invert,
        SelectionCommand::Unedited,
    ] {
        let mut f = Folder::new("a");
        f.alone(&["c", "a", "b"]);
        f.told(&["a"], Some("a"));
        assert_eq!(f.edit(command.clone()), [selection(command)]);
    }
    let mut f = Folder::new("a");
    f.alone(&["c", "a", "b"]);
    f.told(&["a"], Some("a"));
    f.edit(SelectionCommand::Unedited);
    assert_eq!(f.m.photo.asked(), Some(at("a").as_path()));
    assert_eq!(f.waiting, None);
    // Open with an edit, the active photo is left out by Unedited: it closes, and the
    // first of the new selection in the order opened opens once the session tells it.
    let mut f = Folder::new("a");
    f.alone(&["c", "a", "b"]);
    f.told(&["a"], Some("a"));
    f.m.apply(Event::Opened(photo(1)));
    let edited = crate::testing::mirror::report(0.5, 1);
    f.m.apply(Event::Values(apertrust_engine::session::Values {
        edited: true,
        ..edited
    }));
    f.edit(SelectionCommand::Unedited);
    assert!(matches!(f.m.photo, PhotoState::None));
    f.told(&["b", "c"], None);
    assert_eq!(f.open_first(), [Command::Open(at("c"))]);
    let mut f = Folder::new("a");
    f.alone(&["c", "a", "b"]);
    f.told(&["a"], Some("a"));
    f.edit(SelectionCommand::Invert);
    assert!(matches!(f.m.photo, PhotoState::None));
    assert!(f.open_first().is_empty());
    f.told(&["b", "c"], None);
    assert_eq!(f.open_first(), [Command::Open(at("c"))]);
    assert_eq!(f.waiting, None);
}

/// Among photos opened alone, Next Photo and Previous Photo move through the selection
/// with several selected, the selection staying, and through the photos alone in the
/// order opened with one, the photo reached selected alone; at either end they stop,
/// and while Invert Selection is not yet told they wait.
#[test]
fn next_and_previous_move_through_photos_opened_alone() {
    let mut f = Folder::new("a");
    f.alone(&["c", "a", "b"]);
    f.told(&["a"], Some("a"));
    assert_eq!(f.step(true), [Command::Open(at("b"))]);
    assert!(f.m.selected_alone(&at("b")));
    // The last opened: nothing further, the item disabled.
    assert_eq!(stepped(true, &f.m), None);
    assert!(f.step(true).is_empty());
    assert_eq!(f.step(false), [Command::Open(at("a"))]);
    assert_eq!(f.step(false), [Command::Open(at("c"))]);
    assert!(f.step(false).is_empty());
    // c and b of three selected: a passed over, the two staying.
    f.told(&["c", "b"], Some("c"));
    assert_eq!(f.step(true), [Command::Open(at("b"))]);
    assert!(f.step(true).is_empty());
    assert_eq!(f.step(false), [Command::Open(at("c"))]);
    assert!(f.step(false).is_empty());
    assert_eq!(f.m.selected_count(), 2);
    f.edit(SelectionCommand::Invert);
    assert_eq!((stepped(true, &f.m), stepped(false, &f.m)), (None, None));
    f.told(&["a", "b"], None);
    assert_eq!(stepped(true, &f.m), Some(at("a")));
}

/// With several of the photos opened alone selected, an export takes every one in the
/// order opened, the selection staying, whatever is open; the open photo, open for
/// viewing only, is left out and counted, the others' edits unknown to the app.
#[test]
fn an_export_of_several_photos_opened_alone_takes_every_selected_one() {
    let mut f = Folder::new("a");
    f.alone(&["c", "d", "a", "b"]);
    f.told(&["a", "b", "c"], Some("a"));
    let all = Exported {
        photos: vec![at("c"), at("a"), at("b")],
        left_out: 0,
        open_left_out: false,
    };
    assert_eq!(exported(&f.m), all);
    assert!(exportable(&f.m));
    assert_eq!(f.m.selected_count(), 3);
    opened_a(&mut f, true);
    let others = Exported {
        photos: vec![at("c"), at("b")],
        left_out: 1,
        open_left_out: true,
    };
    assert_eq!(exported(&f.m), others);
    assert!(exportable(&f.m));
    assert_eq!(f.m.selected_count(), 3);
}

/// The count of an export among photos opened alone is the photos selected, less the
/// open one where it is for viewing only; with one selected, the photo open.
#[test]
fn exported_count_counts_the_photos_opened_alone_selected() {
    let mut f = Folder::new("a");
    f.alone(&["e", "a", "c"]);
    f.told(&["a"], Some("a"));
    // Still opening: nothing to export yet.
    assert_eq!(exported_count(&f.m), 0);
    opened_a(&mut f, false);
    assert_eq!(exported_count(&f.m), 1);
    f.told(&["a", "c", "e"], Some("a"));
    assert_eq!(exported_count(&f.m), 3);
    assert_eq!(exported_count(&f.m), exported(&f.m).photos.len());
    let mut f = Folder::new("a");
    f.alone(&["e", "a", "c"]);
    f.told(&["a", "c", "e"], Some("a"));
    opened_a(&mut f, true);
    assert_eq!(exported_count(&f.m), 2);
    // One selected with none open, as Select None then a Ctrl-click would leave it.
    f.m.closing();
    f.told(&["c"], None);
    assert_eq!(exported_count(&f.m), 1);
    assert_eq!(exported(&f.m).photos, [at("c")]);
}
