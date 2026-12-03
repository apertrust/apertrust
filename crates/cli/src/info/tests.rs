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

use super::*;

/// `gpu` says which backends were asked for and why, then lists the adapters,
/// Automatic's marked, and the software one as CPU, under its own name (decision 82).
#[test]
fn gpu_says_what_was_asked_for_and_marks_automatic_and_the_cpu() {
    let both = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    let line = |chosen, from, variable| backends_line(both, chosen, from, variable);
    assert_eq!(
        line(gpu::Backend::Auto, Source::Default, None),
        "Backends asked for: Direct3D 12, Vulkan (Automatic, from the default)"
    );
    let dx12 = wgpu::Backends::DX12;
    assert_eq!(
        backends_line(dx12, gpu::Backend::Dx12, Source::File, None),
        "Backends asked for: Direct3D 12 (Direct3D 12, from the settings file)"
    );
    let vulkan = wgpu::Backends::VULKAN;
    for (from, said) in [
        (Source::Flag("--backend"), "--backend"),
        (Source::Conf, "--conf"),
    ] {
        assert_eq!(
            backends_line(vulkan, gpu::Backend::Vulkan, from, None),
            format!("Backends asked for: Vulkan (Vulkan, from {said})")
        );
    }
    let gl = wgpu::Backends::GL;
    let variable = Source::Variable("WGPU_BACKEND");
    assert_eq!(
        backends_line(gl, gpu::Backend::Dx12, variable, Some("gl")),
        "Backends asked for: OpenGL (from WGPU_BACKEND=gl)"
    );
    let info = |name: &str, backend, device_type| wgpu::AdapterInfo {
        name: name.to_owned(),
        ..wgpu::AdapterInfo::new(device_type, backend)
    };
    let adapters = [
        info(
            "AMD Radeon 780M Graphics",
            wgpu::Backend::Vulkan,
            wgpu::DeviceType::IntegratedGpu,
        ),
        info(
            "NVIDIA GeForce RTX 5060",
            wgpu::Backend::Vulkan,
            wgpu::DeviceType::DiscreteGpu,
        ),
        info(
            "Microsoft Basic Render Driver",
            wgpu::Backend::Dx12,
            wgpu::DeviceType::Cpu,
        ),
    ];
    let high = adapter_lines(&adapters, wgpu::PowerPreference::HighPerformance);
    assert_eq!(
        high,
        "Adapters:\n  AMD Radeon 780M Graphics (Vulkan, IntegratedGpu)\n  NVIDIA GeForce \
         RTX 5060 (Vulkan, DiscreteGpu)  <- Automatic\n  Microsoft Basic Render Driver \
         (Dx12, Cpu)  CPU, --adapter cpu\n"
    );
    let low = adapter_lines(&adapters, wgpu::PowerPreference::LowPower);
    assert!(
        low.lines()
            .nth(1)
            .is_some_and(|l| l.ends_with("<- Automatic")),
        "{low}"
    );
    assert_eq!(
        adapter_lines(&[], wgpu::PowerPreference::HighPerformance),
        "Adapters:\n"
    );
}

/// `info` shows the focal length and the crop factor, or that the raw gives none.
#[test]
fn info_shows_the_focal_length_and_crop_factor_or_none() {
    assert_eq!(
        lens_lines(18.3, 28.0 / 18.3),
        "Focal length: 18.3 mm\nCrop factor: 1.53\n"
    );
    assert_eq!(
        lens_lines(0.0, 0.0),
        "Focal length: none recorded\nCrop factor: none\n"
    );
}
