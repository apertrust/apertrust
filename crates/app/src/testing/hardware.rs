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

//! The graphics cards of the test computers, and what each one runs.

use apertrust_engine::gpu::Backend;
use eframe::egui::os::OperatingSystem;
use eframe::egui_wgpu::wgpu;
use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};

use crate::hardware::{Adapter, InUse, Lister, Running, Started};

/// The laptop's names, as wgpu reports them.
pub(crate) const RTX: &str = "NVIDIA GeForce RTX 5060 Laptop GPU";

pub(crate) const RADEON: &str = "AMD Radeon 780M Graphics";

pub(crate) const WARP: &str = "Microsoft Basic Render Driver";

pub(crate) const M4: &str = "Apple M4";

/// An adapter as the helper lists it.
pub(crate) fn adapter(name: &str, kind: wgpu::DeviceType, backend: wgpu::Backend) -> Adapter {
    Adapter {
        name: name.to_owned(),
        kind,
        backend,
    }
}

/// What a computer like the test laptop lists with `backend`, on `os`: on Windows the
/// integrated GPU first, as wgpu lists them there, and WARP with Direct3D 12; on the Mac
/// an Apple GPU alone; on Linux the same GPUs with Vulkan, and no lavapipe.
pub(crate) fn listed(os: OperatingSystem, backend: Backend) -> Vec<Adapter> {
    use wgpu::Backend::{Dx12, Metal, Vulkan};
    let vulkan = [
        adapter(RADEON, IntegratedGpu, Vulkan),
        adapter(RTX, DiscreteGpu, Vulkan),
    ];
    let dx12 = [
        adapter(RADEON, IntegratedGpu, Dx12),
        adapter(RTX, DiscreteGpu, Dx12),
        adapter(WARP, Cpu, Dx12),
    ];
    match (os, backend) {
        (OperatingSystem::Mac, _) => vec![adapter(M4, IntegratedGpu, Metal)],
        (OperatingSystem::Windows, Backend::Auto) => vulkan.into_iter().chain(dx12).collect(),
        (OperatingSystem::Windows, Backend::Dx12) => dx12.into(),
        _ => vulkan.into(),
    }
}

/// What the app hands Settings on such a computer, the RTX in use with Vulkan, listing
/// as [`listed`] does, built as for `os`, whatever this machine's build has.
pub(crate) fn running(os: OperatingSystem) -> Running {
    let backend = if os == OperatingSystem::Mac {
        wgpu::Backend::Metal
    } else {
        wgpu::Backend::Vulkan
    };
    let name = if os == OperatingSystem::Mac { M4 } else { RTX };
    let built = match os {
        OperatingSystem::Windows => wgpu::Backends::DX12 | wgpu::Backends::VULKAN,
        OperatingSystem::Mac => wgpu::Backends::METAL,
        _ => wgpu::Backends::VULKAN,
    };
    Running {
        in_use: Some(InUse {
            name: name.to_owned(),
            backend,
            software: false,
            chosen: false,
            description: String::new(),
        }),
        built,
        lister: Some(Lister::new(move |api| Ok(listed(os, api)))),
        started: Started::default(),
        restart_failed: None,
    }
}
