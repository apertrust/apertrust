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

//! What the tests of several crates share, behind the `testing` feature: [`gpu_lock`].

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The lock a test holds while it makes a GPU instance, lists its adapters and opens a
/// device, one process-wide for every crate's: the engine's `GpuContext::new` and the
/// design system's `testing::harness` take it, both in the app's tests. Tests run on
/// several threads at once, and Vulkan's loader crashed where two threads made instances
/// together, or where one listed a new instance's adapters, which unloads the drivers that
/// found no device, while another called into the loader. A plain lock, holding nothing of
/// the GPU.
pub fn gpu_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}
