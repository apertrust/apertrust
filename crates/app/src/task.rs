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

//! Task windows (decision 113; `docs/gui.md`, Task windows): the dialog host's resizable
//! modal windows for a place to work, Import's first. Built so far: what the app hands the
//! dialog open ([`Handed`], through `Dialogs::hand`) and what a task asks of the app
//! ([`Asked`], as `dialog_host::Output::Task`). The window itself and its content come with
//! Import's move into it.

// Nothing hands or asks these outside the tests until Import moves into its window.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Import's task window, decision 113, is the first to use them"
    )
)]

use std::path::PathBuf;

use apertrust_engine::session::LibraryEvent;
use eframe::egui;

/// What the app hands the dialog open (`Dialog::hand`).
#[derive(Clone, Debug, PartialEq)]
pub enum Handed {
    /// One of the library's events for the task's commands (`Reaction::Import` today).
    Library(LibraryEvent),
    /// The folder the system's folder chooser answered with, which the task asked for
    /// ([`Asked::ChooseFolder`]).
    Folder(PathBuf),
}

/// What a task asks of the app, with its id, as `dialog_host::Output::Task`.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// Each text setting by its key in full, as the store keeps it, written at once with no
    /// history step.
    Settings(Vec<(&'static str, String)>),
    /// Each of its tool's collapsible groups by id, opened or closed, kept in `edit.groups`
    /// under the tool's id.
    Groups(Vec<(&'static str, bool)>),
    /// Its column's width, in points, to keep (`import.column_width` for Import).
    Column(f32),
    /// The job it started, by its command's number: the jobs window opens for it and Quit
    /// waits for it.
    Started(u64),
    /// The system's folder chooser on the task's window, at this folder where given, its
    /// answer handed back as [`Handed::Folder`].
    ChooseFolder(Option<PathBuf>),
    /// The size its window was left at, in points without the host's frame, to open at
    /// next (`<task>.window_size`).
    Sized(egui::Vec2),
}
