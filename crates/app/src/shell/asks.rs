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

//! What the shell asks the app for (`docs/gui.md`, A frame): what an action or a widget
//! asks that the shell cannot do itself, a dialog or a window to open, a command built
//! from the mirror, kept in one list, [`Shell::asked`], which the app answers
//! in one order, [`Ask::place`], with one `match` ([`App::answer`](crate::App::answer)).

use std::path::PathBuf;

use crate::{Shell, rating, task};

/// A request the shell makes of the app, answered once.
#[derive(Debug)]
pub(crate) enum Ask {
    /// Settings…: Settings opened in the dialog host in its platform's form, or its
    /// modeless window brought to the front.
    Settings,
    /// View › Jobs: the jobs window opened, or brought to the front, as the spinner's click
    /// does.
    ShowJobs,
    /// Export Again: the preview that decides its question sent.
    ExportAgain,
    /// A task, Import's, opened in a task window of its own or inside the main window
    /// (decisions 113 and 114).
    Task(Box<dyn task::Content>),
    /// Next Photo, or Previous Photo (`false`): the photo it reaches opened.
    Step(bool),
    /// A rating's action: the active photo's rating changed, on every selected photo.
    Rate(rating::Rate),
    /// Discard History…: asked first, or sent.
    DiscardHistory,
    /// Create a Style… or Save Edit as Style…: its dialog opened.
    CreateStyle,
    /// Copy Edit: the active photo's edit copied.
    CopyEdit,
    /// Apply Edit: the edit copied applied.
    ApplyEdit,
    /// A tool's own action, by its tool and action, run as its button does.
    ToolAction {
        tool: &'static str,
        action: &'static str,
    },
    /// A tool's `tool-<tool>-enable`: the tool turned on or off as its rocker does
    /// (decision 115).
    Enable(&'static str),
    /// Open Recent: the folder its item showed opened, though the list has changed since.
    OpenRecent(PathBuf),
    /// File › Close: what is open closed.
    Close,
    /// Show Log: the log window opened.
    ShowLog,
}

impl Ask {
    /// Its place in the order the app answers asks in, after the action that asked and
    /// before its command goes to the session: Settings, View › Jobs, Export Again, a
    /// task, Next or Previous Photo, a rating, Discard History, Create a Style, Copy Edit,
    /// Apply Edit, a tool's action, a tool's enable, Open Recent, Close and Show Log.
    fn place(&self) -> u8 {
        match self {
            Ask::Settings => 0,
            Ask::ShowJobs => 1,
            Ask::ExportAgain => 2,
            Ask::Task(_) => 3,
            Ask::Step(_) => 4,
            Ask::Rate(_) => 5,
            Ask::DiscardHistory => 6,
            Ask::CreateStyle => 7,
            Ask::CopyEdit => 8,
            Ask::ApplyEdit => 9,
            Ask::ToolAction { .. } => 10,
            Ask::Enable(_) => 11,
            Ask::OpenRecent(_) => 12,
            Ask::Close => 13,
            Ask::ShowLog => 14,
        }
    }
}

impl Shell {
    /// Asks the app for `ask`: an earlier ask of its kind not yet answered gives way to it,
    /// so Open Recent chosen twice opens the folder chosen last, and Close twice closes
    /// once.
    pub(crate) fn ask(&mut self, ask: Ask) {
        let kind = std::mem::discriminant(&ask);
        self.asked
            .retain(|waiting| std::mem::discriminant(waiting) != kind);
        self.asked.push(ask);
    }

    /// What the shell has asked since the app last took it, in the order the app answers
    /// it ([`Ask::place`]), whatever order it was asked in.
    pub(crate) fn take_asked(&mut self) -> Vec<Ask> {
        let mut asked = std::mem::take(&mut self.asked);
        asked.sort_by_key(Ask::place);
        asked
    }

    /// The first ask `wanted` picks, in the app's order, taken; the rest wait for the app.
    /// A test bench answers the asks it plays the app for with it, and a test looks at what
    /// was asked.
    #[cfg(test)]
    pub(crate) fn take_ask(&mut self, wanted: impl Fn(&Ask) -> bool) -> Option<Ask> {
        let (at, _) = (self.asked.iter().enumerate())
            .filter(|(_, ask)| wanted(ask))
            .min_by_key(|(_, ask)| ask.place())?;
        Some(self.asked.remove(at))
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::os::OperatingSystem;

    use super::*;
    use crate::settings::Settings;
    use apertrust_ui::Locale;

    /// A frame that asks for several things at once has them answered in the one order,
    /// whatever order they were asked in, each once.
    #[test]
    fn several_asks_are_answered_in_the_one_order() {
        let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
        let asked = [
            Ask::ShowLog,
            Ask::Close,
            Ask::OpenRecent(PathBuf::from("/photos/Wedding")),
            Ask::Enable("vignette"),
            Ask::ToolAction {
                tool: "flip",
                action: "rotate_cw",
            },
            Ask::ApplyEdit,
            Ask::CopyEdit,
            Ask::CreateStyle,
            Ask::DiscardHistory,
            Ask::Rate(rating::Rate::Stars(3)),
            Ask::Step(true),
            Ask::ExportAgain,
            Ask::ShowJobs,
            Ask::Settings,
            // Asked again: answered once, as asked last.
            Ask::Step(false),
            Ask::Close,
        ];
        for ask in asked {
            shell.ask(ask);
        }
        shell.open_import();
        let answered: Vec<String> = (shell.take_asked().iter())
            .map(|ask| format!("{ask:?}"))
            .collect();
        assert_eq!(
            answered,
            [
                "Settings",
                "ShowJobs",
                "ExportAgain",
                r#"Task(Content("import"))"#,
                "Step(false)",
                "Rate(Stars(3))",
                "DiscardHistory",
                "CreateStyle",
                "CopyEdit",
                "ApplyEdit",
                r#"ToolAction { tool: "flip", action: "rotate_cw" }"#,
                r#"Enable("vignette")"#,
                r#"OpenRecent("/photos/Wedding")"#,
                "Close",
                "ShowLog",
            ]
        );
        assert!(shell.take_asked().is_empty(), "each answered once");
    }
}
