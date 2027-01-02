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

//! The session's turn as the app takes it: what the engine reported since the last frame,
//! drained through the mirror, the one place events enter, and what it asks in reply; the
//! zoom's view flushed before a command; and the disk cache's, the thumbnails' and the
//! warp interpolator's settings handed to the session as Settings changes them.

use std::time::Instant;

use apertrust_base::cache::Limit;
use apertrust_engine::session::{CacheCommand, Command, Event, LibraryCommand, SessionError};
use apertrust_ui::{Translator, translator};
use eframe::egui;

use crate::format::file_name;
use crate::mirror::{PhotoState, Reaction};
use crate::opening::{choose_first_day, destination_opened, reopened};
use crate::{App, batch_notice, dialog_host, fade, jobs, selection, tool_panel, zoom};

impl App {
    /// Gives the session the disk cache's limit where Settings changed it, applied at once:
    /// the session evicts where it is lowered or turned on (decision 76).
    pub(crate) fn follow_cache_limit(&mut self) {
        for command in cache_commands(&mut self.cache_limit, self.keeper.cache_limit()) {
            self.session.send(command);
        }
    }

    /// Gives the session the thumbnails' setting where Settings changed it, applied at
    /// once to the thumbnails asked for from then on and the photo open.
    pub(crate) fn follow_raw_thumbnails(&mut self) {
        if let Some(raw) = changed(&mut self.raw_thumbnails, self.keeper.raw_thumbnails()) {
            let command = LibraryCommand::RawThumbnails(raw);
            self.session.send(Command::Library(command));
        }
    }

    /// Gives the session the warp interpolator where Settings changed it, applied at once:
    /// the session re-plans the open photo with it (decision 123).
    pub(crate) fn follow_warp_interpolator(&mut self) {
        let now = self.keeper.warp_interpolator();
        if let Some(choice) = changed(&mut self.warp_interpolator, now) {
            self.session.send(Command::WarpInterpolator(choice));
        }
    }

    /// Gives the session whether slow drags are lowered where Settings changed it, applied
    /// from the next drag (decision 132).
    pub(crate) fn follow_lower_slow_drags(&mut self) {
        let now = self.keeper.lower_slow_drags();
        if let Some(on) = changed(&mut self.lower_slow_drags, now) {
            self.session.send(Command::LowerSlowDrags(on));
        }
    }

    /// Gives the session whether a geometry drag moves the last frame where Settings
    /// changed it, applied from the next step (decision 181).
    pub(crate) fn follow_move_geometry_drags(&mut self) {
        let now = self.keeper.move_geometry_drags();
        if let Some(on) = changed(&mut self.move_geometry_drags, now) {
            self.session.send(Command::MoveGeometryDrags(on));
        }
    }

    /// Gives the session the Default tone mapper where Settings changed it, applied to the
    /// next photo with no edit (decisions 33 and 142).
    pub(crate) fn follow_tone_mapper(&mut self) {
        let now = self.keeper.tone_mapper();
        if let Some(method) = changed(&mut self.tone_mapper, now) {
            self.session.send(Command::ToneMapper(method));
        }
    }

    /// Takes in what the engine has reported since the last frame through the mirror
    /// (`mirror.rs`), the one place events enter, and does what it asks in reply. One of
    /// `logic`'s steps, which eframe calls before each frame and alone while the window is
    /// minimised, after the photo mode's first follow and the task windows' jobs noted.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per reaction the mirror hands back, each a line or a few"
    )]
    pub(crate) fn drain(&mut self, ctx: &egui::Context) {
        let mut show = jobs::Show::Nothing;
        // The loss of the device the session told, which ends the app once its events are in.
        let mut lost = None;
        for event in self.session.events() {
            // An edit not saved over another program's file, in the person's words.
            let event = match event {
                Event::Failed(SessionError::NotSaved {
                    path,
                    through,
                    error,
                }) => {
                    let why = not_saved_words(&translator(ctx), &error);
                    self.mirror.not_saved(&path, through, &why);
                    continue;
                }
                Event::Failed(SessionError::MoveNotKept { path }) => {
                    let mut args = apertrust_ui::i18n::Args::new();
                    // The edit's file is the photo's name with `.apxmp` after it.
                    args.set("name", file_name(&path.with_extension("")));
                    let words = translator(ctx).text_with("edit-move-not-kept", Some(&args));
                    self.mirror.notice = Some(words);
                    continue;
                }
                event => event,
            };
            // A row's refusal of what was typed is the photo's it was typed on: the next
            // photo's page starts without it.
            if matches!(event, Event::Opened(_)) {
                self.panels.forget_refusal();
                self.panels.names.forget();
            }
            for reaction in self.mirror.apply(event) {
                match reaction {
                    Reaction::Jobs(asked) => show = show.max(asked),
                    // The Export tool shows the preview, the newest it holds.
                    Reaction::Preview { through, preview } => {
                        self.export.tool.receive(through, *preview);
                    }
                    Reaction::Summary { through, summary } => {
                        self.metadata.receive(through, summary);
                    }
                    // The names a lens list row asked for, the latest request's.
                    Reaction::TextChoices { command, choices } => {
                        self.panels.names.receive(command, &choices);
                    }
                    Reaction::FolderOpened(path) => self.shell.remember_folder(path),
                    // Import's, for the task open, in its window or inside the main window,
                    // which keeps its own commands'.
                    // What an import this app started landed, kept until it ends.
                    Reaction::Import(event) => match *event {
                        apertrust_engine::session::LibraryEvent::Imported { open, photos } => {
                            if let Some(landed) = self.shell.import.landed.get_mut(&open) {
                                landed.extend(photos.into_iter().filter_map(|photo| {
                                    match photo.result {
                                        apertrust_engine::session::library::ImportResult::Copied {
                                            copy,
                                        } => Some(copy),
                                        _ => None,
                                    }
                                }));
                            }
                        }
                        event => self.hand_task(dialog_host::Handed::Library(event)),
                    },
                    // Settings a pick measured, kept as the user's own.
                    // A reference's L comes with the photo it was measured on (decision 88).
                    // The photo is the open one's: a reading of an earlier photo is stale
                    // while the next opens, and never comes after its `Opened`.
                    Reaction::Measured { tool, settings } => {
                        let photo = match &self.mirror.photo {
                            PhotoState::Open(photo) => {
                                Some(photo.path.to_string_lossy().into_owned())
                            }
                            _ => None,
                        };
                        // A reference's values are kept together, with the photo's path.
                        let mut references: Vec<(_, Vec<(&str, _)>)> = Vec::new();
                        for (setting, value) in settings {
                            let reference = tool_panel::picker_rows::reference_of(
                                self.mirror.tools(),
                                tool,
                                setting,
                            );
                            let Some(reference) = reference else {
                                self.shell.tool_settings.set(tool, setting, value);
                                continue;
                            };
                            match references.iter_mut().find(|(of, _)| *of == reference) {
                                Some((_, measured)) => measured.push((setting, value)),
                                None => references.push((reference, vec![(setting, value)])),
                            }
                        }
                        for ((values, of), measured) in references {
                            let kept = &mut self.shell.tool_settings;
                            let was = kept.text(tool, of).map(str::to_owned);
                            kept.set_reference(tool, (values, of), &measured, photo.clone());
                            // Asked after again only where it changed.
                            let now = kept.text(tool, of).map(str::to_owned);
                            if let Some(path) = now.filter(|now| was.as_ref() != Some(now)) {
                                self.shell.references.check(path, ctx);
                            }
                        }
                    }
                    Reaction::FolderFailed { path, reason } => {
                        self.shell.collections.missing.insert(path, reason);
                    }
                    Reaction::Swapped { open, generation } => {
                        // The system's reduce-motion preference, read as each fade begins.
                        let reduce = self.platform.reduce_motion();
                        let kept = &mut self.picture;
                        self.fade = fade::Fade::begin(ctx, kept, open, generation, reduce);
                    }
                    // The frame stays at Fit, and so does the zoom (decision 99).
                    // Only while the zoom is still the one refused: a later choice, sent or
                    // not yet, stands.
                    Reaction::Unzoomed { command }
                        if command >= self.view_sync.number
                            && self.view_sync.sent == Some(self.shell.zoom.zoomed.view()) =>
                    {
                        self.shell.zoom.zoomed = zoom::Zoomed::FIT;
                        self.shell.zoom.gesture.end();
                        self.view_sync.sent = None;
                    }
                    Reaction::Unzoomed { .. } => {}
                    Reaction::SamplesRelease { open, release } => {
                        self.samples_release(open, release, ctx);
                    }
                    Reaction::Samples { open, got } => self.samples_answered(open, got, ctx),
                    Reaction::UpdateDownload { open, result } => {
                        self.update_downloaded(open, result, ctx);
                    }
                    Reaction::Batch(ended) => {
                        let time = ctx.input(|i| i.time);
                        let notice = batch_notice::batch_notice(&ended, &translator(ctx));
                        self.batch_notice = notice.map(|(said, undo)| (said, undo, time));
                    }
                    // Over the photo for a status message's time, its words the session's
                    // message in the app's language.
                    Reaction::Notice(message) => {
                        let words = translator(ctx);
                        let said = jobs::notice_words(&message, &words);
                        self.status = Some((said, ctx.input(|i| i.time)));
                    }
                    Reaction::DeviceLost(reason) => lost = Some(reason),
                }
            }
        }
        if let Some(reason) = lost {
            // The session saved the edit as it told the loss: an end that waits for it
            // need not wake the session.
            self.lost.session_told();
            self.end_for_lost(&reason, ctx);
        }
        let session = &self.session;
        reopened(&mut self.reopening, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        self.remembered.remember(&self.mirror);
        self.remembered
            .restore(&mut self.mirror, &mut |command| session.send(command));
        // In the Browser's sort as it is now, which a choice since the last frame changed.
        self.mirror.folder.sort(self.shell.browser.sort);
        selection::open_first(&mut self.opening_first, &mut self.mirror, &mut |command| {
            session.send(command)
        });
        // An import that ended having landed a photo opens its destination, choosing its
        // first subfolder once the root has opened ([`choose_first_day`]).
        if let Some(first) = destination_opened(&mut self.choose_after, &self.mirror) {
            let (session, before) = (&self.session, self.shell.zoom.zoomed);
            choose_first_day(
                first,
                self.shell.recents.last(),
                &mut self.remembered,
                &mut self.shell.zoom.zoomed,
                &mut self.mirror,
                &mut |command| session.send(command),
            );
            self.shell.fitted_from(before);
        }
        let mut ended = false;
        for number in self.mirror.jobs.imports_ended() {
            ended = true;
            if let Some(landed) = self.shell.import.landed.remove(&number) {
                self.open_destination(&landed, ctx);
            }
        }
        // The card in with new photos, Import…'s mark, counted again as an import ends or
        // the trees change.
        self.follow_cards(ended);
        self.shell.import.card = self.mirror.cards.marked().cloned();
        // The spinner and the window show the jobs as they stand, in the language now.
        self.jobs_view = self.mirror.jobs.view(&translator(ctx));
        let place = self.shell.jobs_window.position;
        // The jobs that opened the window, for it to close itself once they end well.
        let opened = self.mirror.jobs.opened();
        let view = &self.jobs_view;
        jobs::refresh(view, opened, &mut self.dialogs, show, place, ctx);
    }

    /// Sends the zoom where the person moved it since the view was last sent
    /// ([`ViewSync::flush`]), before a command that may turn the photo or leave it.
    ///
    /// [`ViewSync::flush`]: crate::ViewSync::flush
    pub(crate) fn flush_view(&mut self) {
        let session = &self.session;
        let send = &mut |command| session.send(command);
        let view = self.shell.zoom.zoomed.view();
        self.view_sync.flush(view, Instant::now(), send);
    }
}

/// A setting `now` where it differs from the `last` the session was given, which then
/// becomes it; none where it is the same.
pub(crate) fn changed<T: PartialEq + Copy>(last: &mut T, now: T) -> Option<T> {
    (now != *last).then(|| {
        *last = now;
        now
    })
}

/// What the session is sent where Settings changed the disk cache's limit from `last` to
/// `now`: the limit, then the sizes, so Settings › Storage's total and limit agree; nothing
/// where it is the same.
pub(crate) fn cache_commands(last: &mut Limit, now: Limit) -> Vec<Command> {
    let Some(limit) = changed(last, now) else {
        return Vec::new();
    };
    vec![
        Command::Cache(CacheCommand::Limit(limit)),
        Command::Cache(CacheCommand::Sizes),
    ]
}

/// Why the session could not write an edit over another program's file
/// (`SessionError::NotSaved`), as `edit-not-saved` and the save state say it: that file now
/// opens for viewing only, or it cannot be read.
pub(crate) fn not_saved_words(words: &Translator, error: &SessionError) -> String {
    match error {
        SessionError::ViewOnly(_) => words.text("edit-not-saved-view-only"),
        SessionError::StillChanging => words.text("edit-not-saved-still-changing"),
        _ => words.text("edit-not-saved-unreadable"),
    }
}
