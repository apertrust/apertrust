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

//! `apertrust-mcp`: an agent edits a photo with Apertrust through MCP, the Model Context
//! Protocol, over stdio (decision 108; `docs/session-protocol.md`, Agents), through the same
//! tools a person uses, recorded in the same history and undone the same way.
//!
//! Built: the headless slice, `apertrust-mcp --headless`, a session of its own in this
//! process, as `apertrust-cli export` runs one ([`Headless`]), with two levels of access,
//! [`Level::View`] and [`Level::Edit`], and six MCP tools ([`Adapter`]): `list_tools`,
//! `open_photo`, `get_state`, `render`, `edit` and `undo`. The adapter rate-limits every
//! MCP tool call ([`rate`]) and checks every command an MCP tool sends against the access
//! granted ([`access`]). Planned: joining the running app's session over a local channel, and the
//! Photos, Export and Organise levels.
//!
//! The adapter is a library so its tests drive it with no stdio; [`server`] puts it behind
//! `rmcp`'s server, and the binary, `main.rs`, starts it over stdio.

pub mod access;
mod adapter;
mod catalogue;
mod headless;
mod mcp_tools;
pub mod rate;
pub mod server;
#[cfg(test)]
mod testing;
mod values;

pub use access::Level;
pub use adapter::{Adapter, Reply};
pub use headless::Headless;
