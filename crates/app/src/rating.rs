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

//! The rating's global actions (decision 110; `docs/gui.md`, The caption under the photo):
//! the stars, the reject and the colour labels, owned by no tool, which the keys, the
//! caption, the Browser's cells and the menus all send as one `Command::Rate`.
//!
//! The session takes the value, never a toggle, so the app works out which way a toggle
//! goes from the photo it is clicked on, or for a key or a menu from the active photo
//! (decision 37): Reject and a label turn on unless that photo has them; the photo's
//! current star clears the rating. The active photo's rating is the one the session will
//! have once the changes sent and not yet told land ([`applied`], `Mirror::rateable`), so
//! a key pressed twice within one round trip goes back where it was; with no photo open,
//! where the listing's ratings decide, it sends the same change again. With several
//! selected, or any with no photo open, it is one batch on all of them (decision 109), the
//! active photo deciding which way a toggle goes, or with none open the rating they all
//! share, as darktable decides on a list ([`shared`]); with one, the active photo's alone,
//! and a click on another cell's first line rates that photo as a batch of one, never
//! opening it ([`cell_command`]).

use std::path::PathBuf;

use apertrust_engine::session::{Command, Rating, RatingChange};
use apertrust_ui::Translator;
use apertrust_ui::components::{
    CaptionTips, CellAction, CellRating, ColourLabel, ColourLabels, RatingNotes,
};

use eframe::egui::os::OperatingSystem;

use crate::actions::{ActionId, Keymap};

/// One of the rating's actions, as the registry runs it ([`ActionId::RATING`] and the
/// rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    /// So many stars, 0 clearing the rating.
    Stars(u8),
    Reject,
    /// A label, 0 red to 4 purple.
    Label(u8),
    ClearLabels,
}

impl Rate {
    /// The change it makes on a photo rated `rating`: a toggle on where the photo lacks it,
    /// else off.
    pub fn change(self, rating: Rating) -> RatingChange {
        match self {
            Rate::Stars(stars) => RatingChange::Stars(stars),
            Rate::Reject => RatingChange::Rejected(!rating.rejected),
            Rate::Label(label) => RatingChange::Label {
                label,
                on: rating.labels & (1 << label) == 0,
            },
            Rate::ClearLabels => RatingChange::ClearLabels,
        }
    }

    /// A cell's or the caption's action as a rating action: a click on the photo's current
    /// star clears it.
    pub fn of_cell(action: CellAction, rating: Rating) -> Rate {
        match action {
            CellAction::Rate(stars) if stars == rating.stars => Rate::Stars(0),
            CellAction::Rate(stars) => Rate::Stars(stars),
            CellAction::ToggleReject => Rate::Reject,
            CellAction::ToggleLabel(label) => Rate::Label(index(label)),
            CellAction::ClearLabels => Rate::ClearLabels,
        }
    }

    /// Whether its menu item shows checked for a photo rated `rating`: the rating's stars,
    /// the reject while set, a label while on.
    pub fn checked(self, rating: Rating) -> Option<bool> {
        match self {
            Rate::Stars(stars) => Some(stars == rating.stars),
            Rate::Reject => Some(rating.rejected),
            Rate::Label(label) => Some(rating.labels & (1 << label) != 0),
            Rate::ClearLabels => None,
        }
    }
}

/// `change` on `photos`, as the session takes it: none for the active photo alone, else
/// the selection's, one batch (`selection::batched`).
pub fn command(change: RatingChange, photos: Vec<PathBuf>) -> Command {
    Command::Rate { photos, change }
}

/// `rating` as `change` leaves it, as the session sets it: stars taking back the reject,
/// a label past purple changing nothing.
pub fn applied(change: RatingChange, mut rating: Rating) -> Rating {
    match change {
        RatingChange::Stars(stars) => {
            rating.stars = stars.min(5);
            rating.rejected = false;
        }
        RatingChange::Rejected(on) => rating.rejected = on,
        RatingChange::Label { label, on } if label < 5 => {
            let bit = 1 << label;
            rating.labels = if on {
                rating.labels | bit
            } else {
                rating.labels & !bit
            };
        }
        RatingChange::Label { .. } => {}
        RatingChange::ClearLabels => rating.labels = 0,
    }
    rating
}

/// The stars of [`shared`] where the photos' differ: past 5, so no star's item shows
/// checked. [`Rate::change`] never reads a rating's stars.
pub const MIXED_STARS: u8 = u8::MAX;

/// The rating several photos share, which the rating's actions act from with no photo open
/// (decision 110), as darktable's do on a list (`_ratings_apply` in `src/common/ratings.c`,
/// `_colorlabels_execute` in `src/common/colorlabels.c`): rejected only where every one is
/// and a label on only where every one has it, so Reject and a label turn on on all of them
/// unless every one has it, and off on all where every one does; their stars where every
/// one has the same, else [`MIXED_STARS`]. None for no photos.
pub fn shared(ratings: impl IntoIterator<Item = Rating>) -> Option<Rating> {
    ratings.into_iter().reduce(|shared, rating| Rating {
        stars: if shared.stars == rating.stars {
            shared.stars
        } else {
            MIXED_STARS
        },
        rejected: shared.rejected && rating.rejected,
        labels: shared.labels & rating.labels,
    })
}

/// A label's number, 0 red to 4 purple, darktable's order.
fn index(label: ColourLabel) -> u8 {
    (ColourLabel::ALL.iter())
        .position(|each| *each == label)
        .unwrap_or_default() as u8
}

/// The rating as a cell and the caption draw it.
pub fn cell(rating: Rating) -> CellRating {
    let labels = (ColourLabel::ALL.iter().enumerate())
        .filter(|(i, _)| rating.labels & (1 << i) != 0)
        .map(|(_, label)| *label);
    CellRating {
        stars: rating.stars,
        rejected: rating.rejected,
        labels: ColourLabels::of(labels),
    }
}

/// A click on a cell's first line (`BrowserOutput::cell`): what it did, the cell's photo and
/// its rating as listed, whether it is the active photo, and whether it is one of several
/// selected.
pub struct Cell {
    pub action: CellAction,
    pub photo: PathBuf,
    pub own: Rating,
    pub active: bool,
    pub in_selection: bool,
}

/// The command a click on a cell's first line sends (decisions 37 and 110): on every
/// selected photo, `batched`, where the cell is one of several selected, which way a toggle
/// goes following the active photo's rating, `rateable`, else the cell's own; else on the
/// cell's photo alone, from its own rating, as a batch of one that never opens it, the
/// active photo only while it takes a rating and from `rateable`, its rating with the
/// changes still on their way, as the keys work it out.
pub fn cell_command(
    cell: Cell,
    rateable: Option<Rating>,
    batched: Vec<PathBuf>,
) -> Option<Command> {
    if cell.in_selection && !batched.is_empty() {
        let rating = rateable.unwrap_or(cell.own);
        let change = Rate::of_cell(cell.action, rating).change(rating);
        return Some(command(change, batched));
    }
    // The active photo's own cell from its rating as it will be, as the keys work it out.
    let rating = if cell.active { rateable? } else { cell.own };
    let change = Rate::of_cell(cell.action, rating).change(rating);
    Some(command(change, vec![cell.photo]))
}

/// What Undo and Redo name for a rating's `change` (`Move::Field`), and a rating's batch's
/// notice: the action's name, a reject taken back its own.
pub fn undo_words(change: RatingChange, tr: &Translator) -> String {
    let message = match change {
        RatingChange::Stars(stars) => ActionId::RATING[usize::from(stars.min(5))].0,
        RatingChange::Rejected(true) => ActionId::REJECT.0,
        RatingChange::Rejected(false) => "history-unreject",
        RatingChange::Label { label, .. } => ActionId::LABEL[usize::from(label.min(4))].0,
        RatingChange::ClearLabels => ActionId::LABEL_CLEAR.0,
    };
    let message = match message {
        "history-unreject" => message.to_owned(),
        id => format!("action-{id}"),
    };
    tr.text(&message)
}

/// The caption's tooltips, each with its key as `keymap` has it, and, while `photos` are
/// selected, several, saying how many it rates (decision 37), then the person's note for
/// its mark, `notes`: "Rate 3 stars (3) · Print candidates".
pub fn tips(
    keymap: &Keymap,
    os: OperatingSystem,
    tr: &Translator,
    photos: usize,
    notes: &RatingNotes,
) -> CaptionTips {
    let with_key = |words: String, id: ActionId| match keymap.tip(id, os, tr) {
        Some(key) => {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("action", words);
            args.set("key", key);
            tr.text_with("caption-tip", Some(&args))
        }
        None => words,
    };
    let this = |words: String| {
        if photos > 1 {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("action", words);
            args.set("count", photos as f64);
            tr.text_with("caption-photos", Some(&args))
        } else {
            words
        }
    };
    let plain = CaptionTips::plain_with(tr);
    CaptionTips {
        reject: with_key(this(plain.reject), ActionId::REJECT),
        unreject: with_key(this(plain.unreject), ActionId::REJECT),
        stars: std::array::from_fn(|i| {
            with_key(this(plain.stars[i].clone()), ActionId::RATING[i + 1])
        }),
        clear: with_key(this(plain.clear), ActionId::RATING[0]),
        labels: std::array::from_fn(|i| {
            with_key(this(plain.labels[i].clone()), ActionId::LABEL[i])
        }),
    }
    .noted(notes, tr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::actions::registry;
    use crate::testing::paths::rooted;

    fn rated(stars: u8, rejected: bool, labels: u8) -> Rating {
        Rating {
            stars,
            rejected,
            labels,
        }
    }

    /// A toggle follows the photo it acts on: on where it lacks it, else off; a star the
    /// value given, the current one from a click clearing it.
    #[test]
    fn toggles_follow_the_photo_and_its_current_star_clears_it() {
        let red = rated(3, true, 0b1);
        assert_eq!(Rate::Reject.change(red), RatingChange::Rejected(false));
        assert_eq!(
            Rate::Reject.change(rated(3, false, 0)),
            RatingChange::Rejected(true)
        );
        assert_eq!(
            Rate::Label(0).change(red),
            RatingChange::Label {
                label: 0,
                on: false
            }
        );
        assert_eq!(
            Rate::Label(4).change(red),
            RatingChange::Label { label: 4, on: true }
        );
        assert_eq!(Rate::Stars(3).change(red), RatingChange::Stars(3));
        assert_eq!(Rate::of_cell(CellAction::Rate(3), red), Rate::Stars(0));
        assert_eq!(Rate::of_cell(CellAction::Rate(4), red), Rate::Stars(4));
        let blue = CellAction::ToggleLabel(ColourLabel::Blue);
        assert_eq!(Rate::of_cell(blue, red), Rate::Label(3));
        assert_eq!(Rate::Label(0).checked(red), Some(true));
        assert_eq!(Rate::Stars(3).checked(red), Some(true));
        assert_eq!(Rate::ClearLabels.checked(red), None);
    }

    /// With no photo open, a toggle on several photos follows darktable's rule for a list:
    /// on for all unless every one has it, off for all where every one does; a star shows
    /// checked only where every photo has it.
    #[test]
    fn on_several_photos_a_toggle_turns_on_unless_every_one_has_it() {
        assert_eq!(shared([]), None);
        let some = shared([rated(3, true, 0b11), rated(2, false, 0b1)]).expect("two");
        assert_eq!(some, rated(MIXED_STARS, false, 0b1));
        assert_eq!(Rate::Reject.change(some), RatingChange::Rejected(true));
        let green = Rate::Label(1).change(some);
        assert_eq!(green, RatingChange::Label { label: 1, on: true });
        let red = Rate::Label(0).change(some);
        assert_eq!(
            red,
            RatingChange::Label {
                label: 0,
                on: false
            }
        );
        assert!((0..=5).all(|stars| Rate::Stars(stars).checked(some) == Some(false)));
        let every = shared([rated(3, true, 0), rated(3, true, 0)]).expect("two");
        assert_eq!(Rate::Reject.change(every), RatingChange::Rejected(false));
        assert_eq!(Rate::Stars(3).checked(every), Some(true));
    }

    /// A change sets the rating as the session does: stars take back the reject, a label
    /// changes its bit alone.
    #[test]
    fn a_change_leaves_the_rating_as_the_session_sets_it() {
        let red = rated(3, true, 0b1);
        assert_eq!(applied(RatingChange::Stars(4), red), rated(4, false, 0b1));
        assert_eq!(applied(RatingChange::Stars(9), red), rated(5, false, 0b1));
        assert_eq!(
            applied(RatingChange::Rejected(false), red),
            rated(3, false, 0b1)
        );
        let blue = RatingChange::Label { label: 3, on: true };
        assert_eq!(applied(blue, red), rated(3, true, 0b1001));
        let off = RatingChange::Label {
            label: 0,
            on: false,
        };
        assert_eq!(applied(off, red), rated(3, true, 0));
        let past = RatingChange::Label { label: 5, on: true };
        assert_eq!(applied(past, red), red);
        assert_eq!(applied(RatingChange::ClearLabels, red), rated(3, true, 0));
    }

    #[test]
    fn a_rating_draws_as_a_cell_s() {
        let cell = cell(rated(2, true, 0b1_0001));
        assert_eq!((cell.stars, cell.rejected), (2, true));
        let labels: Vec<_> = cell.labels.iter().collect();
        assert_eq!(labels, [ColourLabel::Red, ColourLabel::Purple]);
    }

    /// Edit › Undo names a rating's change by its action, a reject taken back its own.
    #[test]
    fn undo_names_a_rating_s_change_by_its_action() {
        let tr = Translator::new(apertrust_ui::Locale::EnGb);
        let words = |change| undo_words(change, &tr);
        assert_eq!(words(RatingChange::Stars(3)), "3 stars");
        assert_eq!(words(RatingChange::Stars(0)), "No stars");
        assert_eq!(words(RatingChange::Rejected(true)), "Reject");
        assert_eq!(words(RatingChange::Rejected(false)), "Clear reject");
        let red = RatingChange::Label { label: 0, on: true };
        assert_eq!(words(red), "Red label");
        assert_eq!(words(RatingChange::ClearLabels), "Clear labels");
    }

    /// A cell's star rates that cell's photo alone, as a batch of one from its own rating,
    /// where it is not among several selected, the active photo only while it takes one; a
    /// cell among several selected rates them all, the active photo's rating deciding.
    #[test]
    fn a_cell_rates_its_photo_alone_or_the_selection_it_is_in() {
        let photo = rooted("/photos/B.ARW");
        let cell = |action, active, in_selection| Cell {
            action,
            photo: photo.clone(),
            own: rated(3, false, 0),
            active,
            in_selection,
        };
        let selection = vec![rooted("/photos/A.ARW"), photo.clone()];
        // Another photo's current star, from its own rating: cleared, it alone named.
        let other = cell_command(cell(CellAction::Rate(3), false, false), None, Vec::new());
        assert_eq!(
            other,
            Some(command(RatingChange::Stars(0), vec![photo.clone()]))
        );
        // The active photo open for viewing only, alone: nothing.
        let active = cell(CellAction::Rate(4), true, false);
        assert_eq!(cell_command(active, None, Vec::new()), None);
        // Among several selected: all of them, the active photo's reject deciding.
        let reject = cell(CellAction::ToggleReject, false, true);
        let sent = cell_command(reject, Some(rated(1, true, 0)), selection.clone());
        assert_eq!(
            sent,
            Some(command(RatingChange::Rejected(false), selection))
        );
        // The active photo's own cell, from its rating with the changes on their way: two
        // clicks on its reject before the answer go back, and R then a click too.
        use apertrust_engine::session::{Event, RatingState};
        let a = rooted("/photos/a.ARW");
        let mut m = crate::testing::mirror::mirror();
        m.opening(a.clone(), 1, std::time::Instant::now());
        m.apply(Event::Opened(crate::testing::mirror::photo(1)));
        m.apply(Event::Rating(RatingState {
            through: 1,
            photo: a.clone(),
            rating: rated(3, false, 0),
        }));
        let own = |action| Cell {
            action,
            photo: a.clone(),
            own: rated(3, false, 0),
            active: true,
            in_selection: false,
        };
        let click = |m: &mut crate::mirror::Mirror, number| {
            let sent = cell_command(own(CellAction::ToggleReject), m.rateable(), Vec::new());
            let sent = sent.unwrap();
            m.rating_sent(&sent, number);
            sent
        };
        let on = |on| command(RatingChange::Rejected(on), vec![a.clone()]);
        assert_eq!(click(&mut m, 2), on(true));
        assert_eq!(click(&mut m, 3), on(false));
        let r = command(Rate::Reject.change(m.rateable().unwrap()), Vec::new());
        assert_eq!(r, command(RatingChange::Rejected(true), Vec::new()));
        m.rating_sent(&r, 4);
        assert_eq!(click(&mut m, 5), on(false));
    }

    /// The caption's tooltips name the key, and with several selected how many photos they
    /// rate (decision 37).
    #[test]
    fn the_caption_s_tips_name_the_key_and_the_photos() {
        let tr = Translator::new(apertrust_ui::Locale::EnGb);
        let keymap = Keymap::defaults(registry(), OperatingSystem::Mac);
        let none = RatingNotes::default();
        let one = tips(&keymap, OperatingSystem::Mac, &tr, 1, &none);
        assert_eq!(one.stars[2], "Rate 3 stars (3)");
        assert_eq!(one.reject, "Reject (R)");
        let twelve = tips(&keymap, OperatingSystem::Mac, &tr, 12, &none);
        assert_eq!(twelve.stars[2], "Rate 3 stars on 12 photos (3)");
        assert_eq!(twelve.labels[0], "Red label on 12 photos (F1)");
    }

    /// The person's notes end the tooltips of the marks they name, after the key; a mark
    /// with none, and the current star's Clear the rating, keep their words.
    #[test]
    fn the_caption_s_tips_end_in_the_person_s_notes() {
        let tr = Translator::new(apertrust_ui::Locale::EnGb);
        let keymap = Keymap::defaults(registry(), OperatingSystem::Mac);
        let mut notes = RatingNotes::default();
        notes.stars[2] = "Print candidates".to_owned();
        notes.labels[4] = " Sent to client ".to_owned();
        notes.labels[0] = "   ".to_owned();
        let one = tips(&keymap, OperatingSystem::Mac, &tr, 1, &notes);
        assert_eq!(one.stars[2], "Rate 3 stars (3) · Print candidates");
        assert_eq!(one.labels[4], "Purple label (F5) · Sent to client");
        assert_eq!(one.stars[1], "Rate 2 stars (2)");
        assert_eq!(one.labels[0], "Red label (F1)");
        assert_eq!(one.clear, "Clear the rating (0)");
        let twelve = tips(&keymap, OperatingSystem::Mac, &tr, 12, &notes);
        let said = "Rate 3 stars on 12 photos (3) · Print candidates";
        assert_eq!(twelve.stars[2], said);
    }
}
