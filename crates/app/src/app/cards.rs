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

//! The cards coming in (decision 85): watched against the trees Import's check walks, so
//! Import…'s mark follows them, and Import opened for a card newly in where When a card is
//! connected says so and Import is free to open.

use std::path::{Path, PathBuf};

use apertrust_engine::session::Places;
use eframe::egui;

use crate::actions::{ActionId, State};
use crate::{App, actions, dialog_host, import};

impl App {
    /// Watches the cards coming in against the trees Import's check walks, as its sheet
    /// would send them now, where the folders they resolve to changed since last sent, as
    /// at the start, or where `again`, an import having ended, so each card's count follows
    /// (decision 85). The cards mirrored stay, the new watch's counts replacing theirs.
    /// With When a card is connected at Do nothing, the watch stops and no card is kept, so
    /// none is marked, and those in are told anew, as at the start, once another choice
    /// watches again.
    pub(crate) fn follow_cards(&mut self, again: bool) {
        let chosen = self.shell.import.card_connected;
        if chosen == import::cards::CardConnected::Nothing {
            self.mirror.cards = import::cards::Cards::default();
        }
        let places = Places {
            open_folder: self.mirror.folder.shown().map(Path::to_owned),
            ..self.places.clone()
        };
        let trees = import::trees(&self.shell.import.settings.settings(places));
        let watched = &mut self.cards_watched;
        if let Some(command) = import::cards::watch(watched, trees, again, chosen) {
            self.session.send(command);
        }
    }

    /// Opens Import with the card at `root` chosen, as Import… does, for a card newly in
    /// while When a card is connected says Open Import (decision 85), where Import is free
    /// to open ([`import_free`]); else the card is only marked. The start window closed on
    /// the Mac shows again for it, as for Import… chosen in the menus.
    pub(crate) fn open_import_for(&mut self, root: Option<PathBuf>, ctx: &egui::Context) {
        let free = import_free(
            &self.shell.registry,
            &self.state(ctx),
            self.dialogs.dialog_shown(),
        );
        let chosen = self.shell.import.card_connected;
        let Some(root) = import::cards::opens(chosen, root, free) else {
            return;
        };
        self.reveal(ctx);
        self.shell.import.card_come = Some(root);
        self.run_actions([ActionId::IMPORT], ctx, &[]);
        self.shell.import.card_come = None;
    }
}

/// Whether Import may open by itself for a card newly in (decision 85): where `registry`'s
/// Import… can run in `state`, no dialog, alert or task up, and no dialog's window
/// `shown`, Settings' on the Mac among them, so it never takes the place of a window the
/// person works in.
/// The jobs and the log windows, beside which Import… opens too, and the start window are
/// no reason: Import opens in a window of its own from it.
pub(crate) fn import_free(
    registry: &actions::Registry,
    state: &State,
    shown: Option<dialog_host::Shown>,
) -> bool {
    let import = registry
        .action(ActionId::IMPORT)
        .is_some_and(|a| a.enabled(state));
    import && shown.is_none()
}
