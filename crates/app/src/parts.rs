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

//! What the app is made of (decision 120; `docs/gui.md`, Testing): what `launch::run`
//! hands `App::new`, and what `App::new` reads from the window, its render state and its
//! GPU, the session started on the window's device among them. `App::with` makes the app of
//! them with no window, render state or device, so the tests make theirs the same way.

use std::path::PathBuf;
use std::sync::Arc;

use apertrust_ui::Locale;
use eframe::egui_wgpu;

use crate::launch::Launch;
use crate::platform::Platform;
use crate::recents::Recents;
use crate::session_link::SessionLink;
use crate::settings::{Keeper, Settings};
use crate::{dialog_host, hardware, lost, presets, recovery, storage, workspaces};

/// The parts of the app [`crate::App::with`] puts together.
pub(crate) struct Parts {
    /// The paths the command line gave to open, with which the files the system gives the
    /// app at its launch open.
    pub(crate) paths: Vec<PathBuf>,
    /// Writes the settings back.
    pub(crate) keeper: Keeper,
    /// The settings, as read before the window opened.
    pub(crate) settings: Settings,
    /// The language the system asks for, the interface's unless the settings keep another.
    pub(crate) system: Locale,
    pub(crate) recents: Recents,
    /// The workspaces, as read, and the one the settings name, which the Tools panel shows.
    pub(crate) workspaces: workspaces::Workspaces,
    pub(crate) workspace: workspaces::Workspace,
    /// The folder of the person's workspace files, none without a user data folder.
    pub(crate) workspaces_folder: Option<PathBuf>,
    pub(crate) presets: presets::Presets,
    /// The folders the app started with, which Settings › Storage shows.
    pub(crate) storage_folders: storage::Folders,
    /// The session's log kept in memory, while Settings says so.
    pub(crate) kept: apertrust_base::log::Kept,
    /// Whether it reopens what was open last, how it restarts, its start marker and the
    /// second starts' hand-offs.
    pub(crate) launch: Launch,
    /// The session: the engine's, started on the window's device, or a test's.
    pub(crate) session: Box<dyn SessionLink>,
    /// The open dialog, the window's gestures and the files the system asks the app to
    /// open.
    pub(crate) platform: Box<dyn Platform>,
    /// The dialogs' windows (decision 41).
    pub(crate) dialogs: dialog_host::AppDialogs,
    /// What Settings › Processing's Hardware acceleration group is handed.
    pub(crate) hardware: hardware::Running,
    /// What the window says after a start that did not finish.
    pub(crate) notice: Option<recovery::Notice>,
    /// The present mode the window's surface is to take at its first frame, none to leave
    /// eframe's.
    pub(crate) present_mode: Option<egui_wgpu::wgpu::PresentMode>,
    /// What ends the app where its graphics device is lost (decision 145), on the window's
    /// device, or none in a test.
    pub(crate) lost: Arc<lost::Ending>,
}
