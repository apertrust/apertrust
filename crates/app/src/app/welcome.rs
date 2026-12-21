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

//! The Welcome assistant as the app runs it ([`crate::welcome`]; decision 155): whether it
//! shows, what each choice writes to the settings, the record kept in `state.toml` and its
//! end once anything opens, the record done once it is open.
//!
//! - **Each choice** goes through the settings' own path, as Settings' rows do, so the
//!   window takes the language, the theme and the size at once: `locale`, `theme`, `scale`,
//!   `import.default_folder`, `import.subfolder` and `updates.check` as `settings_dialog::Change`s, the
//!   workspace as the View menu's choice of one ([`Shell::switch_workspace`]).
//! - **Choose…** asks the Import tool's folder chooser, taken for the assistant while its
//!   `asker` flag is on ([`App::welcome_folder`]).
//! - **Download and Open** runs Get Sample Photos… with no question ([`App::welcome_samples`]),
//!   its folder opening when the download ends, and a failure told on the page with Try
//!   Again, the assistant staying ([`App::welcome_failed`]); **Choose Folder…** is Open
//!   Folder…; **Allow Access to
//!   All Files…**, on Your photos where the assistant fills the window, is the start window's
//!   own request ([`actions::ask_files`]).
//! - **Next and Skip** write the page reached to `state.toml`; anything opened, from here or
//!   any other way, ends the assistant, and once open, the record for good
//!   ([`App::follow_welcome`]).
//! - **Help › Welcome…** shows it again, the record done and kept so ([`App::welcome_again`]):
//!   what is open is closed as File › Close does, and the start window shows the assistant
//!   from its first page with the settings chosen, until something opens, Close on its last
//!   page or the start window's close.

use std::path::{Path, PathBuf};

use eframe::egui;
use toml::Value;

use apertrust_engine::session::library::SamplesFailure;

use crate::mirror::{Mirror, PhotoState};
use crate::welcome::{Asked, Assistant, Current, Editor, Failed};
use crate::{App, Shell, actions, collections, folder, opened, samples, settings_dialog};

/// The assistant with what the settings hold, as the pages show it chosen, where the
/// start window is to show it: the record is not done. `pictures` is the person's Pictures
/// folder, where Download and Open puts the sample photos.
pub(crate) fn assistant<'a>(
    assistant: &'a mut Assistant,
    shell: &'a Shell,
    pictures: Option<&Path>,
    ctx: &egui::Context,
) -> Option<(&'a mut Assistant, Current<'a>)> {
    // It asks nothing, so the platform's alert is not needed.
    let why = samples::why_no_folder(pictures);
    let current = Current {
        locale: shell.locale,
        system: shell.system_locale,
        theme: shell.theme,
        scale: ctx.zoom_factor(),
        folder: &shell.import.settings.default_folder,
        subfolder: &shell.import.settings.subfolder,
        samples_off: why.map(|why| apertrust_ui::tr(ctx, why)),
        workspace_off: (shell.workspace.given)
            .then(|| crate::tool_panel::utility::overridden(&apertrust_ui::translator(ctx))),
        files: actions::files(),
        software: assistant.software,
    };
    let welcoming = welcoming(shell, assistant);
    welcoming.then_some((assistant, current))
}

/// Whether a folder is listed, or a photo open: not one still opening, nor one that failed.
fn open_for_good(mirror: &Mirror) -> bool {
    matches!(mirror.folder.folder, folder::Folder::Open(_))
        || matches!(mirror.photo, PhotoState::Open(_))
}

/// Whether the start window shows the assistant: the record is not done, or Help ›
/// Welcome… showed it again.
fn welcoming(shell: &Shell, assistant: &Assistant) -> bool {
    !shell.recents.welcome().done || assistant.again()
}

impl App {
    /// Ends the assistant once anything is open or an open waits (Finder's files, a second
    /// start's), by whatever way, its folder chooser no longer its own, and keeps that once a
    /// folder or a photo is open for good: its record done, shown again or not. An open that
    /// fails, the command line's among them, leaves the record as it was, so the assistant
    /// shows once nothing is open. Gives it whether the window's graphics card is a software
    /// renderer, which Your photos says.
    pub(crate) fn follow_welcome(&mut self) {
        self.welcome.software = (self.hardware.in_use.as_ref()).is_some_and(|card| card.software);
        if opened(&self.mirror) || self.join.pending() {
            self.welcome.end_again();
            if open_for_good(&self.mirror) && !self.shell.recents.welcome().done {
                self.shell.recents.welcome_done();
                self.shell.recents.save();
            }
        }
        self.welcome
            .asker
            .set(welcoming(&self.shell, &self.welcome));
    }

    /// Help › Welcome…: what is open closed, as File › Close does, a Metadata field's draft
    /// sent first, so the start window shows, and the assistant from its first page with
    /// the settings as they are chosen. The record is left as it was: where it is done, the
    /// assistant keeps no page and ends as anything opens; where it is not, it goes on as a
    /// first start's does.
    pub(crate) fn welcome_again(&mut self, ctx: &egui::Context) {
        self.send_drafts(ctx);
        self.close();
        let editing = Editor::of(&self.shell.workspace.shown.id);
        let done = self.shell.recents.welcome().done;
        let updates = crate::package::offers_update_check().then(|| self.keeper.updates_check());
        self.welcome.restart(editing, updates, done);
        self.welcome.asker.set(true);
    }

    /// Does what the assistant asked, in order.
    pub(crate) fn welcome_asked(&mut self, asked: Vec<Asked>, ctx: &egui::Context) {
        for asked in asked {
            match asked {
                Asked::Locale(locale) => self.welcome_set("locale", locale.id().into(), ctx),
                Asked::Workspace(id) => self.shell.switch_workspace(id),
                Asked::Theme(theme) => self.welcome_set("theme", theme.id().into(), ctx),
                // Whole hundredths, as the size's setting steps.
                Asked::Scale(scale) => {
                    let scale = (f64::from(scale) * 100.0).round() / 100.0;
                    self.welcome_set("scale", scale.into(), ctx);
                }
                Asked::Folder(folder) => {
                    self.welcome_set("import.default_folder", folder.into(), ctx);
                }
                Asked::Subfolder(pattern) => {
                    self.welcome_set("import.subfolder", pattern.into(), ctx);
                }
                Asked::Updates(check) => self.welcome_set("updates.check", check.into(), ctx),
                // From where the chooser starts: the disk looks, as the Import tool's does.
                Asked::ChooseFolder => {
                    // Never Places' ＋'s, whose look a closed Import window left unasked.
                    self.shell.import.place = false;
                    let home = self.places.home.clone();
                    self.shell.import.chooser.start(String::new(), home, ctx);
                    self.shell.import.asker = Some(std::rc::Rc::clone(&self.welcome.asker));
                }
                Asked::Samples => self.welcome_samples(ctx),
                Asked::OwnFolder => self.carry_out(vec![collections::Asked::OpenFolder], ctx),
                Asked::AllowFiles => actions::ask_files(),
                // A done record keeps no page, so shown again it keeps none.
                Asked::Step(page) => {
                    self.shell.recents.set_welcome_step(page.id());
                    self.shell.recents.save();
                }
                Asked::Leave => self.welcome.end_again(),
            }
        }
    }

    /// The download's failure `failure` told on the assistant's page, where it shows: its
    /// line, Try Again for Download and Open, nothing opened, the assistant not ended.
    /// Returns false where it does not show, for the alert.
    pub(crate) fn welcome_failed(&mut self, failure: &SamplesFailure) -> bool {
        let shows = welcoming(&self.shell, &self.welcome);
        if shows {
            self.welcome.failed = Some(Failed::of(failure));
        }
        shows
    }

    /// The setting `id` set to `value` through Settings' own path.
    fn welcome_set(&mut self, id: &'static str, value: Value, ctx: &egui::Context) {
        let change = settings_dialog::Change::Set(id, value);
        crate::apply_settings(&[change], &mut self.shell, &mut self.keeper, ctx);
    }

    /// The folder the system's chooser gave, where the assistant asked for it: written as
    /// `import.default_folder`, as a pattern that reads it back; false where it was another
    /// window's ask, which the caller hands the folder to.
    pub(crate) fn welcome_folder(&mut self, folder: Option<&PathBuf>, ctx: &egui::Context) -> bool {
        let ours = self
            .shell
            .import
            .asker
            .as_ref()
            .is_some_and(|asker| std::rc::Rc::ptr_eq(asker, &self.welcome.asker));
        if ours {
            self.shell.import.asker = None;
            if let Some(folder) = folder {
                let text = crate::welcome::folder_setting(folder);
                self.welcome_set("import.default_folder", text.into(), ctx);
            }
        }
        ours
    }
}
