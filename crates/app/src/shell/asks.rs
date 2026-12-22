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

use apertrust_tools::help::Topic;

use crate::help::Feedback;
use crate::workspaces::Ticket;
use crate::{Shell, rating, task};

/// A request the shell makes of the app, answered once.
#[derive(Debug)]
pub(crate) enum Ask {
    /// Settings…: Settings opened in the dialog host in its platform's form, or its
    /// modeless window brought to the front.
    Settings,
    /// Customise Workspace…: its dialog opened in the dialog host, on the workspace shown
    /// (decision 96).
    CustomiseWorkspace,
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
    /// Compress History: asked first where the History end is not at the last step, or sent.
    CompressHistory,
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
    /// A tool's `tool-<tool>-auto_adjust`: its auto adjust run as its wand runs it
    /// (decision 143).
    AutoAdjust(&'static str),
    /// The Toolbar's Auto adjust: every checked tool's auto adjust that can run, in one
    /// command (decision 143).
    AutoAdjustChecked,
    /// Open Recent: the folder its item showed opened, though the list has changed since.
    OpenRecent(PathBuf),
    /// File › Close: what is open closed.
    Close,
    /// Show Log: the log window opened.
    ShowLog,
    /// Help: the Apertrust Guide's page of this topic, or its start page, opened, asked
    /// first unless its address was agreed to (decision 97).
    Help(Option<Topic>),
    /// Help › Report a Bug… or Suggest an Idea…: that issue form opened, asked first as
    /// Help asks.
    Feedback(Feedback),
    /// Get Sample Photos…: the sample photos' folder looked for, then opened or asked
    /// about (decision 129).
    GetSamples,
    /// Help › Check for Updates…: the version list looked up now, its answer told in an
    /// alert (decision 149).
    CheckForUpdates,
    /// Help › Welcome…: what is open closed and the first-start assistant shown again
    /// (decision 155).
    Welcome,
    /// Grid turned off: the selected photo opened in the Viewer where none is open
    /// (`docs/gui.md`, Grid).
    GridOff,
    /// Esc, Select's key: the View on turned off (decision 107).
    ViewOff,
    /// Open…: the open dialog.
    Open,
    /// Open Folder…: the folder dialog.
    OpenFolder,
    /// The Import tool's Folder button, in its window or inside the main window: the
    /// system's folder chooser, starting at its Folder with its variables filled in, empty
    /// where its pattern does not read.
    ImportFolder(String),
    /// Locate… on a missing recent: the folder dialog to find it.
    Locate(PathBuf),
    /// Customise Workspace's Import Workspace…: the open dialog for a workspace file.
    ImportWorkspace(Ticket),
    /// Customise Workspace's Export Workspace…: the save dialog, offering `file`, for the
    /// workspace's file `text`.
    ExportWorkspace { file: String, text: String },
}

/// When the app answers an ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum When {
    /// After the action that asked, before its command goes to the session
    /// ([`App::run_actions`](crate::App::run_actions)).
    AfterAction,
    /// At the end of the frame, where the one dialog a frame opens over the window
    /// ([`App::finish_frame`](crate::App::finish_frame)): what a widget asks while it is
    /// drawn waits for it, and a dialog asked with another waits for a later frame.
    FrameEnd,
}

impl Ask {
    /// Whether it is Customise Workspace's Import Workspace… or Export Workspace….
    pub(crate) fn is_workspace_file(&self) -> bool {
        matches!(self, Ask::ImportWorkspace(_) | Ask::ExportWorkspace { .. })
    }

    /// When the app answers it, and its place in the order it answers asks in. After the
    /// action that asked: Settings, Customise Workspace…, View › Jobs, Export Again, a task,
    /// Next or Previous Photo, a rating, Discard History, Compress History, Create a Style, Copy Edit, Apply Edit, a tool's
    /// action, a tool's enable, a tool's auto adjust, the Toolbar's Auto adjust, Open Recent, Close, Show Log, Help,
    /// Report a Bug and Suggest an Idea, Get Sample Photos, Check for Updates, Welcome, Grid off and the View off, Help and Grid off asked outside an
    /// action, by a tool's ⋯ or Esc in Grid say, at the frame's end. At the end of the
    /// frame: Open…,
    /// else Open Folder…, the Import tool's Folder, then Locate…, Import Workspace… and
    /// Export Workspace… where no other dialog opens.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each ask placed here by name (decision 119)"
    )]
    fn place(&self) -> (When, u8) {
        match self {
            Ask::Settings => (When::AfterAction, 0),
            Ask::CustomiseWorkspace => (When::AfterAction, 1),
            Ask::ShowJobs => (When::AfterAction, 2),
            Ask::ExportAgain => (When::AfterAction, 3),
            Ask::Task(_) => (When::AfterAction, 4),
            Ask::Step(_) => (When::AfterAction, 5),
            Ask::Rate(_) => (When::AfterAction, 6),
            Ask::DiscardHistory => (When::AfterAction, 7),
            Ask::CompressHistory => (When::AfterAction, 8),
            Ask::CreateStyle => (When::AfterAction, 9),
            Ask::CopyEdit => (When::AfterAction, 10),
            Ask::ApplyEdit => (When::AfterAction, 11),
            Ask::ToolAction { .. } => (When::AfterAction, 12),
            Ask::Enable(_) => (When::AfterAction, 13),
            Ask::AutoAdjust(_) => (When::AfterAction, 14),
            Ask::AutoAdjustChecked => (When::AfterAction, 15),
            Ask::OpenRecent(_) => (When::AfterAction, 16),
            Ask::Close => (When::AfterAction, 17),
            Ask::ShowLog => (When::AfterAction, 18),
            Ask::Help(_) => (When::AfterAction, 19),
            Ask::Feedback(_) => (When::AfterAction, 20),
            Ask::GetSamples => (When::AfterAction, 21),
            Ask::CheckForUpdates => (When::AfterAction, 22),
            Ask::Welcome => (When::AfterAction, 23),
            Ask::GridOff => (When::AfterAction, 24),
            Ask::ViewOff => (When::AfterAction, 25),
            Ask::Open => (When::FrameEnd, 26),
            Ask::OpenFolder => (When::FrameEnd, 27),
            Ask::ImportFolder(_) => (When::FrameEnd, 28),
            Ask::Locate(_) => (When::FrameEnd, 29),
            Ask::ImportWorkspace(_) => (When::FrameEnd, 30),
            Ask::ExportWorkspace { .. } => (When::FrameEnd, 31),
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

    /// What the shell has asked since the app last took it that the app answers after an
    /// action, in the order it answers them ([`Ask::place`]), whatever order they were
    /// asked in; those of the frame's end wait for it.
    pub(crate) fn take_asked(&mut self) -> Vec<Ask> {
        let asked = std::mem::take(&mut self.asked);
        let (mut now, later): (Vec<_>, _) =
            (asked.into_iter()).partition(|ask| ask.place().0 == When::AfterAction);
        self.asked = later;
        now.sort_by_key(Ask::place);
        now
    }

    /// The first ask `wanted` picks, in the app's order, taken; the rest wait for the app.
    /// The end of the frame takes its dialogs' with it, one a frame; a test bench answers
    /// the asks it plays the app for with it, and a test looks at what was asked.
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
            Ask::Welcome,
            Ask::GetSamples,
            Ask::Help(None),
            Ask::ShowLog,
            Ask::Close,
            Ask::OpenRecent(PathBuf::from("/photos/Wedding")),
            Ask::Enable("vignetting"),
            Ask::AutoAdjustChecked,
            Ask::AutoAdjust("lifting"),
            Ask::ToolAction {
                tool: "orientation",
                action: "rotate_90_clockwise",
            },
            Ask::ApplyEdit,
            Ask::CopyEdit,
            Ask::CreateStyle,
            Ask::DiscardHistory,
            Ask::CompressHistory,
            Ask::Rate(rating::Rate::Stars(3)),
            Ask::Step(true),
            Ask::ExportAgain,
            Ask::ShowJobs,
            Ask::Settings,
            Ask::CustomiseWorkspace,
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
                "CustomiseWorkspace",
                "ShowJobs",
                "ExportAgain",
                r#"Task(Content("import"))"#,
                "Step(false)",
                "Rate(Stars(3))",
                "DiscardHistory",
                "CompressHistory",
                "CreateStyle",
                "CopyEdit",
                "ApplyEdit",
                r#"ToolAction { tool: "orientation", action: "rotate_90_clockwise" }"#,
                r#"Enable("vignetting")"#,
                r#"AutoAdjust("lifting")"#,
                "AutoAdjustChecked",
                r#"OpenRecent("/photos/Wedding")"#,
                "Close",
                "ShowLog",
                "Help(None)",
                "GetSamples",
                "Welcome",
            ]
        );
        assert!(shell.take_asked().is_empty(), "each answered once");
    }

    /// The dialogs of the frame's end wait for it, after the action's asks; there the first
    /// in the order opens, Open… before Open Folder…, which waits for a later frame.
    #[test]
    fn the_frame_s_end_takes_its_dialogs_one_at_a_time() {
        let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
        let gone = PathBuf::from("/photos/Gone");
        shell.ask(Ask::Locate(gone.clone()));
        shell.ask(Ask::OpenFolder);
        shell.ask(Ask::ImportFolder("/photos".to_owned()));
        shell.ask(Ask::Open);
        shell.ask(Ask::Close);
        let answered = shell.take_asked();
        assert!(matches!(answered[..], [Ask::Close]), "{answered:?}");
        let dialog = |ask: &Ask| matches!(ask, Ask::Open | Ask::OpenFolder);
        assert!(matches!(shell.take_ask(dialog), Some(Ask::Open)));
        let folder = shell.take_ask(|ask| matches!(ask, Ask::ImportFolder(_)));
        assert!(matches!(folder, Some(Ask::ImportFolder(start)) if start == "/photos"));
        assert_eq!(shell.asked.len(), 2, "{:?}", shell.asked);
        // The next frame's end.
        assert!(matches!(shell.take_ask(dialog), Some(Ask::OpenFolder)));
        let locate = shell.take_ask(|ask| matches!(ask, Ask::Locate(_)));
        assert!(matches!(locate, Some(Ask::Locate(path)) if path == gone));
        assert!(shell.asked.is_empty());
    }
}
