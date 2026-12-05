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

//! The selection as the mirror shows it (decision 37): the session's last fact, with the
//! selection commands and opens the app sent that no fact includes yet laid over it, then
//! the photos a slide in Select mode under way has added, sent only as it ends, and the
//! photo a Previous Selection made active followed once a fact includes it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apertrust_engine::session::{Selection, SelectionCommand};

use super::{Mirror, latest};

impl Mirror {
    /// The photos selected: as the session last told them, with the app's commands it has
    /// not told yet laid over them (decision 37).
    fn shown_selection(&self) -> &HashSet<PathBuf> {
        &self.selected.shown
    }

    /// Whether `path` is selected, as the Browser's cells mark it: with the app's selection
    /// commands not yet told laid over the session's, as a value sent is ([`Mirror::selecting`]).
    pub fn is_selected(&self, path: &Path) -> bool {
        self.shown_selection().contains(path)
    }

    /// How many photos are selected, as [`Mirror::is_selected`] tells them: the viewer bar's
    /// count.
    pub fn selected_count(&self) -> usize {
        self.shown_selection().len()
    }

    /// Whether `path` is selected alone, as [`Mirror::is_selected`] tells it.
    #[cfg(test)]
    pub fn selected_alone(&self, path: &Path) -> bool {
        let photos = self.shown_selection();
        photos.len() == 1 && photos.contains(path)
    }

    /// The app sent `command` as `number`: the selection is shown as the session will make
    /// it, by its rules, laid over each fact until one includes the command, as a value
    /// sent is, so a gesture before that fact reads what the last one did. A range runs
    /// from the photo open or opening as it was sent, or from none should that open fail
    /// first, as the session applies it; taking the active photo
    /// out leaves the app to close it ([`Mirror::closing`]). All, Invert and Unedited, which
    /// need the collection, and Previous, which needs the earlier selection the session
    /// keeps, change nothing shown until the session tells them.
    pub fn selecting(&mut self, command: &SelectionCommand, number: u64) {
        let active = (self.photo.asked().map(Path::to_owned)).zip(self.photo.open());
        self.ask(number, Ask::Select(command.clone(), active));
        if *command == SelectionCommand::Previous {
            self.selected.previous = Some(number);
        }
    }

    /// The session's selection, the latest by its `through` ([`latest::takes`]): what it
    /// includes is the session's, the commands sent after it laid over it again, and at the
    /// first fact to include a Previous Selection sent, the photo it made active followed.
    pub(super) fn told_selection(&mut self, selection: Selection) {
        if !latest::takes(Some(self.selection.through), selection.through) {
            return;
        }
        self.selected.told = selection.photos.iter().cloned().collect();
        // What it includes is the session's; the rest laid over it again.
        (self.selected.asked).retain(|asked| asked.number > selection.through);
        self.selection = selection;
        self.lay_over();
        // At the first fact to include it, whatever was sent after it.
        let through = self.selection.through;
        if let Some(previous) = self.selected.previous.filter(|&number| number <= through) {
            self.selected.previous = None;
            self.follow(previous);
        }
    }

    /// The first fact to include the Previous Selection numbered `previous` has come: the
    /// photo the session made active is shown, opening under that number as the session
    /// opened it, or none where it closed the one shown; the same photo, nothing. A failed
    /// write the photo left reported before it is kept apart, as one reported after
    /// ([`Saving::left`](super::Saving::left)).
    fn follow(&mut self, previous: u64) {
        let active = self.selection.active.clone();
        if active.as_deref() == self.photo.asked() {
            return;
        }
        let failed = self.saving.departing();
        match active {
            Some(photo) => self.show_opening(photo, previous, Instant::now()),
            None => self.show_closed(),
        }
        if failed.is_some() {
            self.saving.left = failed;
        }
    }

    /// Whether a selection command that needs the collection or the earlier selection, All,
    /// Invert, Unedited or Previous, is sent and not yet told: what the selection is waits
    /// for the session until then.
    pub fn selection_pending(&self) -> bool {
        self.selected.asked.iter().any(|asked| {
            matches!(
                asked.ask,
                Ask::Select(
                    SelectionCommand::All
                        | SelectionCommand::Invert
                        | SelectionCommand::Unedited
                        | SelectionCommand::Previous,
                    _
                )
            )
        })
    }

    /// Whether the selection shown is the session's: no selection command sent and not yet
    /// told, and as many photos shown as its last fact names. What the Metadata tool shows
    /// of several photos is of the session's selection, so it waits for it.
    pub fn selection_settled(&self) -> bool {
        let selecting =
            (self.selected.asked.iter()).any(|asked| matches!(asked.ask, Ask::Select(..)));
        !selecting && self.selected_count() == self.selection.photos.len()
    }

    /// Whether Previous Selection is sent and not yet told: the earlier selection the last
    /// fact says the session keeps may be the one it has just put back.
    pub fn previous_pending(&self) -> bool {
        (self.selected.asked.iter())
            .any(|asked| matches!(asked.ask, Ask::Select(SelectionCommand::Previous, _)))
    }

    /// The open numbered `open` failed: it selected nothing, and a range sent after it runs
    /// from no photo, as the session, with none active then, applies it.
    pub(super) fn open_failed(&mut self, open: u64) {
        let before = self.selected.asked.len();
        self.selected.asked.retain(|asked| asked.number != open);
        let mut changed = self.selected.asked.len() != before;
        // By the open's number, not its photo's: a later open of the same photo stands.
        for asked in &mut self.selected.asked {
            if let Ask::Select(_, active) = &mut asked.ask
                && active.as_ref().is_some_and(|(_, number)| *number == open)
            {
                *active = None;
                changed = true;
            }
        }
        if changed {
            self.lay_over();
        }
    }

    /// A slide in Select mode under way has crossed `photos` (decision 94): each not yet
    /// selected is shown selected from now on, laid over the rest, though nothing is sent
    /// until the slide ends ([`Mirror::slid`]), so the whole slide is one change of the
    /// selection.
    pub fn sliding<'a>(&mut self, photos: impl IntoIterator<Item = &'a PathBuf>) {
        let added: Vec<PathBuf> = (photos.into_iter())
            .filter(|photo| !self.is_selected(photo))
            .cloned()
            .collect();
        if !added.is_empty() {
            self.selected.slide.extend(added);
            self.lay_over();
        }
    }

    /// Whether a slide in Select mode has added photos not yet sent ([`Mirror::sliding`]).
    pub fn slide_under_way(&self) -> bool {
        !self.selected.slide.is_empty()
    }

    /// The slide under way ends: the photos it added are no longer laid over apart, for the
    /// command that sends them to lay them over in their place.
    pub fn slid(&mut self) {
        self.selected.slide.clear();
        self.lay_over();
    }

    /// Lays `ask`, numbered `number`, over the selection until a fact includes it.
    pub(super) fn ask(&mut self, number: u64, ask: Ask) {
        self.selected.asked.push(Asked { number, ask });
        self.lay_over();
    }

    /// `selected_shown`: the session's selection, each command not yet told applied in order,
    /// then the photos a slide under way added.
    pub(super) fn lay_over(&mut self) {
        let mut photos = self.selected.told.clone();
        for asked in &self.selected.asked {
            asked.ask.apply(&mut photos);
        }
        photos.extend(self.selected.slide.iter().cloned());
        self.selected.shown = photos;
    }
}

/// The selection as the mirror shows it, beside the session's last fact
/// ([`Mirror::selection`]).
#[derive(Debug, Default)]
pub(super) struct Selected {
    /// The photos of the session's last fact.
    told: HashSet<PathBuf>,
    /// The selection commands and the opens the app sent that no fact includes yet, in the
    /// order sent ([`Mirror::selecting`]).
    pub(super) asked: Vec<Asked>,
    /// The number of the Previous Selection sent that no fact includes yet, unless a photo
    /// was asked for or closed since: once one does, the photo the session made active is
    /// shown ([`Mirror::follow`]).
    pub(super) previous: Option<u64>,
    /// The photos a slide in Select mode under way added, not sent until it ends
    /// ([`Mirror::sliding`]).
    slide: HashSet<PathBuf>,
    /// `told` with `asked` and `slide` laid over it, as the session will make it: what the
    /// cells mark ([`Mirror::is_selected`]).
    shown: HashSet<PathBuf>,
}

/// A command the app sent that changes the selection, laid over the session's until a
/// fact includes it ([`Mirror::selecting`]).
#[derive(Debug)]
pub(super) struct Asked {
    /// Its number, as the session numbered it.
    pub(super) number: u64,
    ask: Ask,
}

/// What a command does to the selection, by the session's rules.
#[derive(Debug)]
pub(super) enum Ask {
    /// A selection command, with the photo open or opening as it was sent and the number
    /// of the open that asked for it, from which a range runs.
    Select(SelectionCommand, Option<(PathBuf, u64)>),
    /// An open: a photo outside the selection is selected alone.
    Open(PathBuf),
}

impl Ask {
    fn apply(&self, photos: &mut HashSet<PathBuf>) {
        match self {
            Ask::Open(path) => {
                if !photos.contains(path) {
                    *photos = HashSet::from([path.clone()]);
                }
            }
            Ask::Select(SelectionCommand::Set(set), _) => *photos = set.iter().cloned().collect(),
            Ask::Select(SelectionCommand::Add(photo), _) => {
                photos.insert(photo.clone());
            }
            Ask::Select(SelectionCommand::Remove(photo), _) => {
                photos.remove(photo);
            }
            Ask::Select(SelectionCommand::Range { to, order }, active) => {
                let active = active.as_ref().map(|(photo, _)| photo.as_path());
                let at = |photo: &Path| order.iter().position(|listed| listed == photo);
                *photos = match active.and_then(at).zip(at(to)) {
                    Some((from, to)) => {
                        let (first, last) = (from.min(to), from.max(to));
                        order[first..=last].iter().cloned().collect()
                    }
                    None => HashSet::new(),
                };
                photos.insert(to.clone());
                photos.extend(active.map(Path::to_owned));
            }
            Ask::Select(SelectionCommand::Clear, _) => photos.clear(),
            // They need the collection, or the earlier selection: as the session tells them.
            Ask::Select(
                SelectionCommand::All
                | SelectionCommand::Invert
                | SelectionCommand::Unedited
                | SelectionCommand::Previous,
                _,
            ) => {}
        }
    }
}

#[cfg(test)]
mod tests;
