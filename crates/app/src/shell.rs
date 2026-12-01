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

//! `Shell`'s methods, by concept (decision 119). The struct and its fields stay in
//! `main.rs`, private to the crate root, which these child modules see; each holds one
//! concept's `impl Shell`, its methods `pub(crate)` where another module calls them.

mod asks;
mod cursors;
mod history;
mod menus;
mod panels;
mod recents;
mod scopes;
mod tasks;
mod toolbar;
mod window;
pub(crate) mod workspace;
mod zoom;

pub(crate) use asks::Ask;
