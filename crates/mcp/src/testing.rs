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

//! What the tests of several modules share: an adapter over the engine's synthetic session,
//! editing with the built-in tools or a test's own.

use std::sync::mpsc;

use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_plugin::Operation;
use apertrust_tools::ProcessingTool;

use crate::access::Level;
use crate::adapter::Adapter;
use crate::headless::Headless;

/// An adapter granted `level` over a synthetic session, or none with no GPU adapter.
pub fn adapter(level: Level) -> Option<Adapter> {
    adapter_among(level, apertrust_tools::TOOLS)
}

/// [`adapter`] over a session editing with `tools`.
pub fn adapter_among(
    level: Level,
    tools: &'static [&'static dyn ProcessingTool],
) -> Option<Adapter> {
    adapter_of(level, apertrust_operations::OPERATIONS, tools)
}

/// [`adapter`] over a session rendering `operations` and editing with `tools`.
pub fn adapter_of(
    level: Level,
    operations: &'static [&'static dyn Operation],
    tools: &'static [&'static dyn ProcessingTool],
) -> Option<Adapter> {
    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return None;
    };
    let (woken, wakes) = mpsc::channel();
    let session = apertrust_engine::session::testing::start(
        gpu.clone(),
        operations,
        tools,
        "0.1.0",
        move || {
            let _ = woken.send(());
        },
    );
    Some(Adapter::new(Headless::new(session, gpu, wakes), level))
}
