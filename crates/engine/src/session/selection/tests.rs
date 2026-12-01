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

use super::super::library::Photo;
use super::*;

/// The folder the tests list, which no test reads.
fn folder() -> PathBuf {
    key(Path::new("selection-tests"))
}

fn at(name: &str) -> PathBuf {
    folder().join(name)
}

fn photo(name: &str, edit: EditState) -> Photo {
    Photo {
        name: name.to_owned(),
        size: 0,
        modified: None,
        edit,
        rating: Default::default(),
        fields: Default::default(),
    }
}

fn listed(open: u64, photos: &[(&str, EditState)], done: bool) -> LibraryEvent {
    LibraryEvent::Listed {
        open,
        photos: (photos.iter())
            .map(|(name, edit)| photo(name, edit.clone()))
            .collect(),
        done,
    }
}

/// A state with the folder open as the library command numbered 1, its photos A to D
/// listed in two chunks, C edited.
fn listed_abcd() -> State {
    let mut state = State::default();
    state.folder_opened(1, &folder());
    let none = EditState::None;
    let first = [("A.ARW", none.clone()), ("B.ARW", none.clone())];
    state.listing(&listed(1, &first, false));
    let second = [("C.ARW", EditState::Edited), ("D.ARW", none)];
    state.listing(&listed(1, &second, true));
    state
}

/// The selection told, after its change, by name.
fn told(state: &mut State, active: Option<&Path>) -> Vec<String> {
    let selection = state.fact(active, 0).expect("the selection changed");
    assert_eq!(selection.active.as_deref(), active);
    (selection.photos.iter())
        .map(|photo| photo.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// Whether `command`, taken, closes the active photo.
fn run(state: &mut State, command: SelectionCommand, active: Option<&Path>) -> bool {
    state.command(command, active).expect("taken") == Active::Closes
}

#[test]
fn each_command_sets_the_selection_in_the_listing_s_order() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    assert_eq!(told(&mut state, active), ["A.ARW"]);
    // Added and removed, the active photo staying.
    assert!(!run(&mut state, SelectionCommand::Add(at("D.ARW")), active));
    assert!(!run(&mut state, SelectionCommand::Add(at("C.ARW")), active));
    assert_eq!(told(&mut state, active), ["A.ARW", "C.ARW", "D.ARW"]);
    assert!(!run(
        &mut state,
        SelectionCommand::Remove(at("C.ARW")),
        active
    ));
    assert_eq!(told(&mut state, active), ["A.ARW", "D.ARW"]);
    // Set, with the active photo among them.
    let set = SelectionCommand::Set(vec![at("B.ARW"), a.clone()]);
    assert!(!run(&mut state, set, active));
    assert_eq!(told(&mut state, active), ["A.ARW", "B.ARW"]);
    // Every photo, then the same again: no fact.
    assert!(!run(&mut state, SelectionCommand::All, active));
    assert_eq!(
        told(&mut state, active),
        ["A.ARW", "B.ARW", "C.ARW", "D.ARW"]
    );
    assert!(!run(&mut state, SelectionCommand::All, active));
    assert_eq!(state.fact(active, 0), None);
}

/// Previous puts back the selection before the last change and swaps with it; the
/// earlier active photo gone, the nearest of those put back is active, the later of two
/// as near; one opened alone outside the collection comes back as it was.
#[test]
fn previous_puts_back_the_earlier_selection_and_swaps_with_it() {
    let mut state = listed_abcd();
    let (a, c) = (at("A.ARW"), at("C.ARW"));
    let refused = state.command(SelectionCommand::Previous, None);
    assert!(matches!(refused, Err(SessionError::NoPreviousSelection)));
    // The first photo opened, from no photo: nothing to go back to.
    state.opening(&c, None);
    assert!(!state.fact(Some(&c), 0).expect("told").previous);
    let set = SelectionCommand::Set(["B.ARW", "C.ARW", "D.ARW"].map(at).to_vec());
    run(&mut state, set, Some(&c));
    state.opening(&a, Some(&c));
    assert!(state.fact(Some(&a), 0).expect("told").previous);
    // B, C and D with C active, which opens again; then A alone again.
    let back = state.command(SelectionCommand::Previous, Some(&a));
    assert_eq!(back.ok(), Some(Active::Opens(c.clone())));
    assert_eq!(told(&mut state, Some(&c)), ["B.ARW", "C.ARW", "D.ARW"]);
    let forward = state.command(SelectionCommand::Previous, Some(&c));
    assert_eq!(forward.ok(), Some(Active::Opens(a.clone())));
    assert_eq!(told(&mut state, Some(&a)), ["A.ARW"]);
    // C gone from the folder listed again: B and D as near, D, the later, is active.
    state.folder_opened(2, &folder());
    let none = EditState::None;
    let photos = ["A.ARW", "B.ARW", "D.ARW"].map(|name| (name, none.clone()));
    state.listing(&listed(2, &photos, true));
    let back = state.command(SelectionCommand::Previous, Some(&a));
    assert_eq!(back.ok(), Some(Active::Opens(at("D.ARW"))));
    assert_eq!(told(&mut state, Some(&at("D.ARW"))), ["B.ARW", "D.ARW"]);
    // A photo opened alone, outside the collection, comes back as it was.
    let alone = key(Path::new("elsewhere")).join("E.ARW");
    state.opening(&alone, Some(&at("D.ARW")));
    state.opening(&a, Some(&alone));
    let back = state.command(SelectionCommand::Previous, Some(&a));
    assert_eq!(back.ok(), Some(Active::Opens(alone.clone())));
    assert_eq!(told(&mut state, Some(&alone)), ["E.ARW"]);
}

/// The earlier active photo gone, its nearest is measured in the whole listing then, not
/// among the selected photos alone: of A, B and D with B active, A is one place from B
/// and D two, so A, though both are next to B among the three.
#[test]
fn previous_measures_the_nearest_in_the_whole_listing() {
    let mut state = listed_abcd();
    let b = at("B.ARW");
    state.opening(&b, None);
    run(&mut state, SelectionCommand::Add(at("A.ARW")), Some(&b));
    run(&mut state, SelectionCommand::Add(at("D.ARW")), Some(&b));
    assert_eq!(told(&mut state, Some(&b)), ["A.ARW", "B.ARW", "D.ARW"]);
    assert!(run(&mut state, SelectionCommand::Clear, Some(&b)));
    assert_eq!(told(&mut state, None), Vec::<String>::new());
    // B gone from the folder listed again.
    state.folder_opened(2, &folder());
    let photos = ["A.ARW", "C.ARW", "D.ARW"].map(|name| (name, EditState::None));
    state.listing(&listed(2, &photos, true));
    let back = state.command(SelectionCommand::Previous, None);
    assert_eq!(back.ok(), Some(Active::Opens(at("A.ARW"))));
    assert_eq!(told(&mut state, Some(&at("A.ARW"))), ["A.ARW", "D.ARW"]);
}

/// A Previous that puts back the selection as it stands, the other photos of the
/// earlier one gone since, is told all the same, so a client waiting for its answer
/// gets one.
#[test]
fn previous_putting_back_the_selection_as_it_stands_is_told() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    state.opening(&a, None);
    run(&mut state, SelectionCommand::Add(at("B.ARW")), Some(&a));
    assert_eq!(told(&mut state, Some(&a)), ["A.ARW", "B.ARW"]);
    // B gone from the folder listed again: A alone, and A alone before.
    state.folder_opened(2, &folder());
    let photos = ["A.ARW", "C.ARW", "D.ARW"].map(|name| (name, EditState::None));
    state.listing(&listed(2, &photos, true));
    assert_eq!(told(&mut state, Some(&a)), ["A.ARW"]);
    assert!(!run(&mut state, SelectionCommand::Previous, Some(&a)));
    let fact = state
        .fact(Some(&a), 7)
        .expect("told though nothing changed");
    assert_eq!((fact.through, fact.previous), (7, true));
    // Once: the next turn that changes nothing tells nothing.
    assert_eq!(state.fact(Some(&a), 8), None);
}

/// The earlier selection with no active photo, as a Ctrl-click on the active one leaves
/// it, closes the photo open; after Select None it toggles with the empty selection; a
/// change from no photo records nothing; photos opened alone, or the folder closed,
/// leave none.
#[test]
fn previous_with_no_earlier_active_photo_closes_the_one_open() {
    let mut state = listed_abcd();
    let b = at("B.ARW");
    state.opening(&b, None);
    run(&mut state, SelectionCommand::Add(at("D.ARW")), Some(&b));
    assert!(run(
        &mut state,
        SelectionCommand::Remove(b.clone()),
        Some(&b)
    ));
    state.opening(&at("A.ARW"), None);
    let back = state.command(SelectionCommand::Previous, Some(&at("A.ARW")));
    assert_eq!(back.ok(), Some(Active::Closes));
    assert_eq!(told(&mut state, None), ["D.ARW"]);
    // Select None, then Previous: D back; again, none, the toggle going through the
    // empty selection Previous replaced.
    assert!(!run(&mut state, SelectionCommand::Clear, None));
    assert_eq!(told(&mut state, None), Vec::<String>::new());
    assert!(!run(&mut state, SelectionCommand::Previous, None));
    assert_eq!(told(&mut state, None), ["D.ARW"]);
    assert!(!run(&mut state, SelectionCommand::Previous, None));
    assert_eq!(told(&mut state, None), Vec::<String>::new());
    assert!(!run(&mut state, SelectionCommand::Previous, None));
    assert_eq!(told(&mut state, None), ["D.ARW"]);
    // Photos opened alone: none; from no photo, Select All records nothing either.
    state.photos_alone(2, &[at("A.ARW"), at("B.ARW")]);
    assert!(!state.fact(None, 0).expect("told").previous);
    run(&mut state, SelectionCommand::All, None);
    assert!(!state.fact(None, 0).expect("told").previous);
    run(&mut state, SelectionCommand::Remove(at("B.ARW")), None);
    assert!(state.fact(None, 0).expect("told").previous);
    state.folder_closed();
    let refused = state.command(SelectionCommand::Previous, None);
    assert!(matches!(refused, Err(SessionError::NoPreviousSelection)));
}

/// A range runs from the active photo to the one named in the client's order, which
/// need not be the listing's, the active photo staying; with no active photo, the one
/// named alone.
#[test]
fn a_range_runs_from_the_active_photo_in_the_client_s_order() {
    let mut state = listed_abcd();
    let c = at("C.ARW");
    state.opening(&c, None);
    let active = Some(c.as_path());
    // The client's sort: D, C, B, A, and a photo it shows that is not the folder's.
    let order = ["D.ARW", "C.ARW", "elsewhere.ARW", "B.ARW", "A.ARW"].map(at);
    let range = |to: &str| SelectionCommand::Range {
        to: at(to),
        order: order.to_vec(),
    };
    assert!(!run(&mut state, range("A.ARW"), active));
    assert_eq!(told(&mut state, active), ["A.ARW", "B.ARW", "C.ARW"]);
    // In place of the selection: back the other way.
    assert!(!run(&mut state, range("D.ARW"), active));
    assert_eq!(told(&mut state, active), ["C.ARW", "D.ARW"]);
    // No active photo: the one named alone.
    assert!(!run(&mut state, range("B.ARW"), None));
    assert_eq!(told(&mut state, None), ["B.ARW"]);
}

/// Whatever leaves the active photo out says so, for the session to close it: Select
/// None, Invert, a Set without it, its Remove and Unedited on an edited one.
#[test]
fn a_command_leaving_the_active_photo_out_closes_it() {
    let mut state = listed_abcd();
    let b = at("B.ARW");
    let active = Some(b.as_path());
    state.opening(&b, None);
    assert!(!run(&mut state, SelectionCommand::Add(at("D.ARW")), active));
    // Inverted: the photos not selected, B not among them.
    assert!(run(&mut state, SelectionCommand::Invert, active));
    assert_eq!(told(&mut state, None), ["A.ARW", "C.ARW"]);
    state.opening(&b, None);
    assert_eq!(told(&mut state, active), ["B.ARW"]);
    assert!(run(&mut state, SelectionCommand::Clear, active));
    assert_eq!(told(&mut state, None), Vec::<String>::new());
    state.opening(&b, None);
    let set = SelectionCommand::Set(vec![at("A.ARW")]);
    assert!(run(&mut state, set, active));
    state.opening(&b, None);
    assert!(run(&mut state, SelectionCommand::Remove(b.clone()), active));
    // The active photo, edited now, as its values say, is not among the unedited.
    state.opening(&b, None);
    state.edited(&b, true);
    assert!(run(&mut state, SelectionCommand::Unedited, active));
    assert_eq!(told(&mut state, None), ["A.ARW", "D.ARW"]);
}

/// Unedited reads each photo's edit as the listing found it, the open photo's as its
/// values last said; one whose sidecar cannot be read counts as edited until values,
/// once it is repaired, say it has none.
#[test]
fn unedited_selects_the_photos_with_no_edit() {
    let mut state = State::default();
    state.folder_opened(1, &folder());
    let unreadable = EditState::Unreadable("not an .apxmp".to_owned());
    let photos = [
        ("A.ARW", EditState::None),
        ("B.ARW", EditState::Edited),
        ("C.ARW", unreadable),
        ("D.ARW", EditState::None),
    ];
    state.listing(&listed(1, &photos, true));
    let d = at("D.ARW");
    state.opening(&d, None);
    let active = Some(d.as_path());
    assert!(!run(&mut state, SelectionCommand::Unedited, active));
    assert_eq!(told(&mut state, active), ["A.ARW", "D.ARW"]);
    // B's edit reset, and C's sidecar repaired, as Discard History repairs one, its
    // values saying it has none.
    state.classified(1, &at("B.ARW"), EditState::None);
    state.classified(1, &at("C.ARW"), EditState::None);
    assert!(!run(&mut state, SelectionCommand::Unedited, active));
    assert_eq!(
        told(&mut state, active),
        ["A.ARW", "B.ARW", "C.ARW", "D.ARW"]
    );
}

/// Opening a photo outside the selection selects it alone; a selected one keeps the
/// selection. One from outside the collection is selected alone too, and dropped once
/// another opens.
#[test]
fn opening_a_photo_outside_the_selection_selects_it_alone() {
    let mut state = listed_abcd();
    let (a, c) = (at("A.ARW"), at("C.ARW"));
    state.opening(&a, None);
    run(&mut state, SelectionCommand::All, Some(&a));
    assert_eq!(told(&mut state, Some(&a)).len(), 4);
    // A selected photo made active: the selection stays.
    state.opening(&c, None);
    assert_eq!(told(&mut state, Some(&c)).len(), 4);
    // One from elsewhere: alone.
    let alone = key(Path::new("elsewhere")).join("E.ARW");
    state.opening(&alone, None);
    assert_eq!(told(&mut state, Some(&alone)), ["E.ARW"]);
    // A photo of the collection added: it comes first, the active one after.
    assert!(!run(
        &mut state,
        SelectionCommand::Add(c.clone()),
        Some(&alone)
    ));
    assert_eq!(told(&mut state, Some(&alone)), ["C.ARW", "E.ARW"]);
    // Selected, C keeps the selection as it opens, but for the photo from elsewhere.
    state.opening(&c, None);
    assert_eq!(told(&mut state, Some(&c)), ["C.ARW"]);
}

/// A photo neither the collection's nor active refuses the command whole.
#[test]
fn a_photo_outside_the_collection_is_refused() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    state.opening(&a, None);
    told(&mut state, Some(&a));
    let elsewhere = key(Path::new("elsewhere")).join("A.ARW");
    for command in [
        SelectionCommand::Add(elsewhere.clone()),
        SelectionCommand::Set(vec![at("B.ARW"), elsewhere.clone()]),
        SelectionCommand::Range {
            to: elsewhere.clone(),
            order: vec![a.clone(), elsewhere.clone()],
        },
    ] {
        let refused = state.command(command, Some(&a));
        assert!(
            matches!(&refused, Err(SessionError::NotInCollection { photo }) if *photo == elsewhere),
            "{refused:?}"
        );
    }
    assert_eq!(state.fact(Some(&a), 0), None);
}

/// The folder listed again keeps the selection by photo once its listing is done,
/// dropping the photos gone from it; another folder, or none, keeps the active photo
/// alone; an earlier open's chunks are dropped; a folder whose listing fails holds no
/// photo.
#[test]
fn a_folder_listed_again_drops_the_photos_gone_from_it() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    let set = SelectionCommand::Set(["A.ARW", "B.ARW", "D.ARW"].map(at).to_vec());
    run(&mut state, set, active);
    assert_eq!(told(&mut state, active), ["A.ARW", "B.ARW", "D.ARW"]);
    // Listed again, B gone, E new: nothing changes until the listing is done.
    state.folder_opened(2, &folder());
    let none = EditState::None;
    state.listing(&listed(2, &[("A.ARW", none.clone())], false));
    // The first open's late chunk is not this listing's.
    state.listing(&listed(1, &[("Z.ARW", none.clone())], true));
    assert_eq!(state.fact(active, 0), None);
    let rest = [
        ("C.ARW", none.clone()),
        ("D.ARW", none.clone()),
        ("E.ARW", none),
    ];
    state.listing(&listed(2, &rest, true));
    assert_eq!(told(&mut state, active), ["A.ARW", "D.ARW"]);
    // Another folder: the active photo alone, outside it.
    state.folder_opened(3, &key(Path::new("another")));
    assert_eq!(told(&mut state, active), ["A.ARW"]);
    assert!(!run(&mut state, SelectionCommand::All, active));
    assert_eq!(state.fact(active, 0), None);
    // Closed: still the active photo alone.
    state.folder_closed();
    assert_eq!(state.fact(active, 0), None);
    // A folder whose listing fails holds no photo.
    state.folder_opened(4, &folder());
    state.listing(&listed(4, &[("A.ARW", EditState::None)], true));
    run(&mut state, SelectionCommand::All, active);
    state.folder_opened(5, &folder());
    state.listing(&LibraryEvent::Failed {
        open: 5,
        reason: "gone".to_owned(),
    });
    assert_eq!(state.fact(active, 0), None);
    assert!(run(&mut state, SelectionCommand::Invert, active));
    assert_eq!(told(&mut state, None), Vec::<String>::new());
}

/// A folder closed in the same batch as a command, before any fact, leaves the active
/// photo selected: removing a photo not selected keeps it open.
#[test]
fn the_active_photo_stays_selected_before_the_next_fact() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    state.folder_closed();
    assert!(!run(
        &mut state,
        SelectionCommand::Remove(at("B.ARW")),
        active
    ));
    assert_eq!(told(&mut state, active), ["A.ARW"]);
    assert!(run(&mut state, SelectionCommand::Clear, active));
}

/// The open photo's edit as its values said is laid over a listing of its folder
/// again, whose sidecar may not hold it yet; once it closes, the listing's stands.
#[test]
fn the_open_photo_s_edit_outlasts_a_listing_of_its_folder() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    state.edited(&a, true);
    let photos = ["A.ARW", "B.ARW"].map(|name| (name, EditState::None));
    state.folder_opened(2, &folder());
    state.listing(&listed(2, &photos, true));
    assert!(run(&mut state, SelectionCommand::Unedited, active));
    assert_eq!(told(&mut state, None), ["B.ARW"]);
    state.closed();
    state.folder_opened(3, &folder());
    state.listing(&listed(3, &photos, true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW"]);
}

/// A photo opened and edited before its folder opens keeps its edit through the
/// folder's first listing, whose sidecar may not hold it yet.
#[test]
fn the_open_photo_s_edit_outlasts_its_folder_s_first_listing() {
    let mut state = State::default();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    state.edited(&a, true);
    state.folder_opened(1, &folder());
    let photos = ["A.ARW", "B.ARW"].map(|name| (name, EditState::None));
    state.listing(&listed(1, &photos, false));
    assert!(run(&mut state, SelectionCommand::Unedited, active));
    assert_eq!(told(&mut state, None), ["B.ARW"]);
}

/// A photo edited and closed while its folder is listed again keeps its edit through
/// that listing, as the edit writer classified its sidecar after its save; a listing
/// begun after keeps its own reading.
#[test]
fn a_photo_closed_during_a_listing_keeps_its_edit_through_it() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    state.opening(&a, None);
    state.folder_opened(2, &folder());
    state.edited(&a, true);
    state.closed();
    state.classified(2, &a, EditState::Edited);
    let photos = ["A.ARW", "B.ARW"].map(|name| (name, EditState::None));
    state.listing(&listed(2, &photos, true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["B.ARW"]);
    // Listed again after the close: its own reading stands.
    state.folder_opened(3, &folder());
    state.listing(&listed(3, &photos, true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW"]);
}

/// The writer's classification after a close is the later observation: it wins over the
/// row of the listing under way; one asked in an earlier open of the folder is dropped.
#[test]
fn the_writer_s_classification_wins_over_the_listing_under_way() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    state.opening(&a, None);
    state.folder_opened(2, &folder());
    state.closed();
    state.classified(2, &a, EditState::None);
    // A stale one, asked before this open.
    state.classified(1, &at("B.ARW"), EditState::None);
    let photos = [("A.ARW", EditState::Edited), ("B.ARW", EditState::Edited)];
    state.listing(&listed(2, &photos, true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW"]);
}

/// A turn that changed neither the selection, the listing nor the active photo works
/// nothing out, as during a drag; an edit alone changes none of them.
#[test]
fn the_selection_is_worked_out_only_when_it_may_have_changed() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    told(&mut state, active);
    let built = state.built;
    for edited in [true, false, true] {
        state.edited(&a, edited);
        assert_eq!(state.fact(active, 0), None);
    }
    assert_eq!(state.built, built);
    // The active photo closing is worked out, the photo staying selected.
    assert_eq!(told(&mut state, None), ["A.ARW"]);
    assert_eq!(state.built, built + 1);
}

/// The folder opened again under another spelling of its path, relative then absolute,
/// is the same folder: its photos stay selected, told as now spelled at once.
#[test]
fn a_folder_opened_again_under_another_spelling_tells_its_photos_so() {
    let mut state = State::default();
    let relative = Path::new("selection-tests");
    state.folder_opened(1, relative);
    state.listing(&listed(1, &[("A.ARW", EditState::None)], true));
    let a = at("A.ARW");
    state.opening(&a, None);
    let told = state.fact(Some(&a), 0).expect("told");
    assert_eq!(told.photos, [relative.join("A.ARW")]);
    state.folder_opened(2, &folder());
    let told = state.fact(Some(&a), 0).expect("told again");
    assert_eq!(told.photos, std::slice::from_ref(&a));
}

/// While the folder is listed again, the photos the listing has brought can be
/// selected, after those listed before; those listed before stay until it is done.
#[test]
fn a_listing_under_way_brings_its_photos_into_the_collection() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    assert!(!run(&mut state, SelectionCommand::Add(at("C.ARW")), active));
    told(&mut state, active);
    state.folder_opened(2, &folder());
    let none = EditState::None;
    state.listing(&listed(
        2,
        &[("A.ARW", none.clone()), ("E.ARW", none.clone())],
        false,
    ));
    assert!(!run(&mut state, SelectionCommand::Add(at("E.ARW")), active));
    assert_eq!(told(&mut state, active), ["A.ARW", "C.ARW", "E.ARW"]);
    // Done, C gone: E in its listed place.
    state.listing(&listed(2, &[("B.ARW", none)], true));
    assert_eq!(told(&mut state, active), ["A.ARW", "E.ARW"]);
}

/// A photo edited and closed during the folder's first listing, before the listing
/// brings it, is read as edited when it comes.
#[test]
fn a_photo_closed_before_its_first_listing_brings_it_stays_edited() {
    let mut state = State::default();
    state.folder_opened(1, &folder());
    state.listing(&listed(1, &[("B.ARW", EditState::None)], false));
    let a = at("A.ARW");
    state.opening(&a, None);
    assert!(state.reads(&a), "the listing may bring it yet");
    state.edited(&a, true);
    state.closed();
    state.classified(1, &a, EditState::Edited);
    state.listing(&listed(1, &[("A.ARW", EditState::None)], true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["B.ARW"]);
    // Done, the listing reads no photo it lacks.
    assert!(!state.reads(&at("Z.ARW")));
}

/// A photo opened alone is selected only while it is active, whatever a turn holds:
/// opening a folder's photo then the alone one again, in one turn or two, selects it
/// alone; a listing's chunk in between leaves it to the active photo's rule.
#[test]
fn a_photo_opened_alone_is_selected_only_while_active() {
    let mut state = listed_abcd();
    let alone = key(Path::new("elsewhere")).join("E.ARW");
    let b = at("B.ARW");
    state.opening(&alone, None);
    assert!(!run(
        &mut state,
        SelectionCommand::Add(b.clone()),
        Some(&alone)
    ));
    // A chunk of a listing of the folder again keeps the active photo selected.
    state.folder_opened(2, &folder());
    state.listing(&listed(2, &[("B.ARW", EditState::None)], false));
    state.opening(&alone, Some(&alone));
    assert_eq!(told(&mut state, Some(&alone)), ["B.ARW", "E.ARW"]);
    // B, selected, opens and keeps the selection; E again, no longer active, alone.
    state.opening(&b, Some(&alone));
    state.opening(&alone, Some(&b));
    assert_eq!(told(&mut state, Some(&alone)), ["E.ARW"]);
}

/// A photo a listing under way brought and that was selected stays selected as the
/// folder is opened again before it is done, until a listing done without it.
#[test]
fn a_photo_selected_from_a_listing_replaced_stays_until_one_is_done_without_it() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    state.folder_opened(2, &folder());
    let none = EditState::None;
    state.listing(&listed(2, &[("E.ARW", none.clone())], false));
    assert!(!run(&mut state, SelectionCommand::Add(at("E.ARW")), active));
    assert_eq!(told(&mut state, active), ["A.ARW", "E.ARW"]);
    // Opened again: E, not brought yet, stays selected, told once brought again.
    state.folder_opened(3, &folder());
    state.listing(&listed(3, &[("B.ARW", none.clone())], false));
    // Still ["A.ARW", "E.ARW"], E as the listing replaced brought it.
    assert_eq!(state.fact(active, 0), None);
    state.listing(&listed(3, &[("E.ARW", none.clone())], false));
    assert_eq!(state.fact(active, 0), None);
    // Done, in its listing's order; then a listing done without E drops it.
    state.listing(&listed(3, &[("A.ARW", none)], true));
    assert_eq!(told(&mut state, active), ["E.ARW", "A.ARW"]);
    state.folder_opened(4, &folder());
    let photos = [("A.ARW", EditState::None)];
    state.listing(&listed(4, &photos, true));
    assert_eq!(told(&mut state, active), ["A.ARW"]);
}

/// A photo whose edit was dropped unsaved, as after a panic, is read from the listing
/// again, not from what its values said before.
#[test]
fn a_photo_abandoned_unsaved_is_read_as_its_listing_finds_it() {
    let mut state = State::default();
    state.folder_opened(1, &folder());
    state.listing(&listed(1, &[("B.ARW", EditState::None)], false));
    let a = at("A.ARW");
    state.opening(&a, None);
    state.edited(&a, true);
    state.closed();
    state.listing(&listed(1, &[("A.ARW", EditState::None)], true));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["B.ARW", "A.ARW"]);
}

/// What the open photo's values say counts only while it is open: closed unsaved, as
/// after a panic or a write that failed, it reads as its listing found it.
#[test]
fn a_photo_closed_unsaved_reads_as_listed() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    state.opening(&a, None);
    state.edited(&a, true);
    assert!(run(&mut state, SelectionCommand::Unedited, Some(&a)));
    state.opening(&a, None);
    state.edited(&a, true);
    state.closed();
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW", "D.ARW"]);
}

/// A reading cancelled leaves the folder with no photo, and what it still sends is
/// dropped; the cancel of a reading an open has replaced changes nothing.
#[test]
fn a_reading_cancelled_leaves_no_photo_but_not_its_replacement_s() {
    let mut state = listed_abcd();
    let a = at("A.ARW");
    let active = Some(a.as_path());
    state.opening(&a, None);
    state.folder_opened(2, &folder());
    state.folder_opened(3, &folder());
    state.cancelled(2);
    let none = EditState::None;
    state.listing(&listed(
        3,
        &[("A.ARW", none.clone()), ("B.ARW", none.clone())],
        true,
    ));
    assert!(!run(&mut state, SelectionCommand::All, active));
    assert_eq!(told(&mut state, active), ["A.ARW", "B.ARW"]);
    state.folder_opened(4, &folder());
    state.cancelled(4);
    state.listing(&listed(4, &[("C.ARW", none)], true));
    assert!(!run(&mut state, SelectionCommand::All, active));
    assert_eq!(told(&mut state, active), ["A.ARW"]);
}

/// While the folder is listed again, a photo opened before any listing has brought it,
/// then a listed one added and opened: both stay in the selection told, the first after
/// the photos listed, so opening it again keeps the selection.
#[test]
fn a_photo_no_listing_has_brought_stays_in_the_selection_told() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    let (e, b) = (at("E.ARW"), at("B.ARW"));
    state.opening(&e, None);
    assert_eq!(told(&mut state, Some(&e)), ["E.ARW"]);
    assert!(!run(&mut state, SelectionCommand::Add(b.clone()), Some(&e)));
    state.opening(&b, Some(&e));
    assert_eq!(told(&mut state, Some(&b)), ["B.ARW", "E.ARW"]);
    state.opening(&e, Some(&b));
    assert_eq!(told(&mut state, Some(&e)), ["B.ARW", "E.ARW"]);
}

/// A photo the selection tells is one a command may name: one opened while the folder
/// is listed again, before any listing brought it, is in the collection until a
/// listing is done without it.
#[test]
fn a_photo_told_selected_can_be_named_by_a_command() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    let (e, b) = (at("E.ARW"), at("B.ARW"));
    state.opening(&e, None);
    assert!(!run(&mut state, SelectionCommand::Add(b.clone()), Some(&e)));
    state.opening(&b, Some(&e));
    assert_eq!(told(&mut state, Some(&b)), ["B.ARW", "E.ARW"]);
    let set = SelectionCommand::Set(vec![b.clone(), e.clone()]);
    assert!(!run(&mut state, set, Some(&b)));
    // Done without E: it goes.
    let none = EditState::None;
    state.listing(&listed(2, &[("B.ARW", none)], true));
    assert_eq!(told(&mut state, Some(&b)), ["B.ARW"]);
    let refused = state.command(SelectionCommand::Add(e.clone()), Some(&b));
    assert!(matches!(refused, Err(SessionError::NotInCollection { .. })));
}

/// The latest listing's row stands until a newer listing brings the photo: a refresh
/// replaced before it is done leaves what it found.
#[test]
fn a_refresh_replaced_leaves_the_edit_state_it_found() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    state.listing(&listed(2, &[("B.ARW", EditState::Edited)], false));
    state.folder_opened(3, &folder());
    state.listing(&listed(3, &[("A.ARW", EditState::None)], false));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "D.ARW"]);
}

/// A cancel after the listing is done changes nothing, as the Browser keeps the
/// photos listed.
#[test]
fn a_cancel_after_the_listing_is_done_keeps_the_photos() {
    let mut state = listed_abcd();
    state.cancelled(1);
    assert!(!run(&mut state, SelectionCommand::All, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW", "C.ARW", "D.ARW"]);
}

/// Reopening the active photo keeps the selection, though a listing dropped it from
/// the photos selected: the active photo is selected whatever came before.
#[test]
fn reopening_the_active_photo_keeps_the_selection() {
    let mut state = listed_abcd();
    let (a, e) = (at("A.ARW"), at("E.ARW"));
    state.opening(&a, None);
    assert!(!run(
        &mut state,
        SelectionCommand::Add(at("B.ARW")),
        Some(&a)
    ));
    // E opened alone in the folder, then listed again without it.
    state.opening(&e, Some(&a));
    state.folder_opened(2, &folder());
    let photos = ["A.ARW", "B.ARW"].map(|name| (name, EditState::None));
    state.listing(&listed(2, &photos, true));
    assert!(!run(
        &mut state,
        SelectionCommand::Add(at("B.ARW")),
        Some(&e)
    ));
    state.listing(&listed(2, &[], true));
    state.opening(&e, Some(&e));
    assert_eq!(told(&mut state, Some(&e)), ["B.ARW", "E.ARW"]);
}

/// A photo held as it opened while the folder is listed leaves the collection when its
/// open fails; one a listing brought stays.
#[test]
fn a_photo_whose_open_failed_leaves_the_collection() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    let (e, b) = (at("E.ARW"), at("B.ARW"));
    state.opening(&e, None);
    state.open_failed(&e);
    let refused = state.command(SelectionCommand::Add(e.clone()), None);
    assert!(matches!(refused, Err(SessionError::NotInCollection { .. })));
    state.opening(&b, None);
    state.open_failed(&b);
    assert!(!run(&mut state, SelectionCommand::Add(b), None));
}

/// A photo whose name is not UTF-8 is never one a listing brings: it is not held, and
/// another photo's row is never read for it.
#[cfg(unix)]
#[test]
fn a_name_not_in_utf_8_is_not_held() {
    use std::os::unix::ffi::OsStrExt;
    let mut state = State::default();
    state.folder_opened(1, &folder());
    let lossy = format!("A{}.ARW", char::REPLACEMENT_CHARACTER);
    state.listing(&listed(1, &[(lossy.as_str(), EditState::None)], false));
    let raw = folder().join(std::ffi::OsStr::from_bytes(b"A\xff.ARW"));
    state.opening(&raw, None);
    assert!(!run(&mut state, SelectionCommand::All, Some(&raw)));
    assert_eq!(state.fact(Some(&raw), 0).expect("told").photos.len(), 2);
}

/// A photo held as it opens has no edit state known yet: Unedited leaves it out until
/// its values, a listing or the edit writer say it has no edit.
#[test]
fn a_photo_whose_edit_state_is_not_known_is_not_unedited() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    let e = at("E.ARW");
    state.opening(&e, None);
    assert!(run(&mut state, SelectionCommand::Unedited, Some(&e)));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW", "D.ARW"]);
    state.listing(&listed(2, &[("E.ARW", EditState::None)], false));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "B.ARW", "D.ARW", "E.ARW"]);
}

/// While the folder is listed again, a photo listed before reads as the new listing
/// found it once it brings it, in its place until that listing is done.
#[test]
fn a_listing_under_way_gives_the_photos_it_brought_its_edit_state() {
    let mut state = listed_abcd();
    state.folder_opened(2, &folder());
    let photos = [("B.ARW", EditState::Edited), ("C.ARW", EditState::None)];
    state.listing(&listed(2, &photos, false));
    assert!(!run(&mut state, SelectionCommand::Unedited, None));
    assert_eq!(told(&mut state, None), ["A.ARW", "C.ARW", "D.ARW"]);
}
