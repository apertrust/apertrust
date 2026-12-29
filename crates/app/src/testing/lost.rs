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

//! A stand-in for what ending on a lost graphics device asks of the world (`lost::Ends`):
//! the system's alert and the process's exit, recorded and never done; and a device of a
//! test's own to lose.

use std::sync::{Arc, Mutex, PoisonError};

use apertrust_engine::gpu::{GpuContext, GpuOptions};

use crate::lost::{Ends, Message};

/// What the app asked of the world, in turn. A clone is a handle on the same record, the
/// test's beside the app's.
#[derive(Clone, Default)]
pub(crate) struct Recording(Arc<Mutex<Asked>>);

#[derive(Default)]
struct Asked {
    alerts: Vec<Message>,
    exits: Vec<i32>,
}

impl Recording {
    /// The alerts asked for, in turn.
    pub(crate) fn alerts(&self) -> Vec<Message> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .alerts
            .clone()
    }

    /// The statuses the process was asked to end with, in turn.
    pub(crate) fn exits(&self) -> Vec<i32> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .exits
            .clone()
    }
}

impl Ends for Recording {
    fn alert(&self, message: &Message) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked.alerts.push(message.clone());
    }

    fn leave(&self, status: i32) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .exits
            .push(status);
    }
}

/// A context over a device of its own, which a test may destroy.
pub(crate) fn device() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// Destroys `gpu`'s device, which wgpu reports lost as the driver's loss is, with the reason
/// Destroyed, at the poll after: what [`GpuContext::lost`] reads is then set.
pub(crate) fn destroy(gpu: &GpuContext) {
    gpu.device.destroy();
    let _ = gpu.poll(eframe::egui_wgpu::wgpu::PollType::Poll);
}
