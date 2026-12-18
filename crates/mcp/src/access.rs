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

//! The access `--access` grants and the check of each command the adapter sends against it
//! (decision 108, section 7): `view`, reading alone, by default, or `edit`, changes to the
//! open photo's edit too. A command beyond it is refused, `NoAccess { needs }`, naming the
//! level it needs.

use apertrust_engine::session::{Access, Command};

/// A level of access `--access` grants: decision 108's `View` or `EditOpenPhoto`. Photos,
/// Export and Organise come with the live connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Level {
    /// Reading the photo open, its values, its history and its renders.
    View,
    /// Changing the open photo's edit too, and undoing the agent's own changes.
    Edit,
}

impl Level {
    /// The session's class this level grants.
    pub fn access(self) -> Access {
        match self {
            Level::View => Access::View,
            Level::Edit => Access::EditOpenPhoto,
        }
    }

    /// Its name, as `--access` takes it.
    pub fn id(self) -> &'static str {
        match self {
            Level::View => "view",
            Level::Edit => "edit",
        }
    }
}

/// What a headless run needs to send `command`: its [`Command::access`], but no more than
/// `own`, what the adapter knows it does in a session of its own, each MCP tool's
/// `McpTool::own`: [`Access::View`] for an open and a render's size, the photo and the view
/// being the agent's own there, [`Access::EditOpenPhoto`] for its undo of its own newest
/// step, and [`Access::Person`], the command's own class, for the rest.
pub fn needs(command: &Command, own: Access) -> Access {
    command.access().min(own)
}

/// Refuses what needs more than `granted`, `NoAccess { needs }`, in words that say what to
/// do.
pub fn check(granted: Level, needs: Access) -> Result<(), String> {
    if needs <= granted.access() {
        return Ok(());
    }
    Err(match needs {
        Access::View | Access::EditOpenPhoto => format!(
            "No access: this needs edit access, and apertrust-mcp was started with --access {}. \
             Ask the person to start it with --access edit.",
            granted.id()
        ),
        Access::Photos | Access::Export | Access::Organise => format!(
            "No access: this needs {needs:?} access, which apertrust-mcp does not grant yet."
        ),
        Access::Person => {
            "No access: this is the person's alone; no assistant may do it.".to_owned()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step of the edit needs edit; reading needs view; the person's commands are never
    /// granted.
    #[test]
    fn view_refuses_an_edit_and_no_level_grants_the_persons_commands() {
        let set = Command::SetControl {
            tool: "exposure".into(),
            control: "exposure".into(),
            value: apertrust_engine::session::ControlValue::Number(1.0),
            done: true,
        };
        let step = Command::Step {
            source: apertrust_engine::session::StepSource::Assistant,
            note: None,
            commands: vec![set],
        };
        let edit = needs(&step, Access::Person);
        assert_eq!(edit, Access::EditOpenPhoto);
        assert!(
            check(Level::View, edit)
                .unwrap_err()
                .contains("--access edit")
        );
        assert_eq!(check(Level::Edit, edit), Ok(()));
        assert_eq!(check(Level::View, Access::View), Ok(()));
        for level in [Level::View, Level::Edit] {
            assert!(check(level, needs(&Command::Reset, Access::Person)).is_err());
        }
    }

    /// In its own session, an open and the view are the agent's own, and its undo edits.
    #[test]
    fn a_headless_open_and_resize_need_view_and_its_undo_edit() {
        let open = Command::Open("a.CR2".into());
        assert_eq!(open.access(), Access::Photos);
        assert_eq!(needs(&open, Access::View), Access::View);
        let resize = Command::Resize {
            width: 256,
            height: 256,
        };
        assert_eq!(needs(&resize, Access::View), Access::View);
        assert_eq!(
            needs(&Command::Undo, Access::EditOpenPhoto),
            Access::EditOpenPhoto
        );
        assert!(check(Level::View, Access::EditOpenPhoto).is_err());
    }
}
