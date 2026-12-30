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

//! Every kernel's passes, the engine's and every operation's, must compile on the software
//! GPU, the fallback every machine has (decision 7): naga validating a kernel does not mean
//! the platform's own shader compiler takes it. On Windows that is WARP, through FXC, the
//! compiler the engine pins for Direct3D 12 (decision 10), which refuses some kernels naga
//! accepts, such as a barrier in a loop it takes for varying (#2381).

use apertrust_engine::compute::ImageKernel;
use apertrust_engine::gpu::{AdapterChoice, Backend, CPU, GpuContext, GpuOptions};
use apertrust_engine::pipeline;

/// Each compute entry point of every kernel that a render runs builds a pipeline, as the
/// engine builds it, on the software adapter: WARP on Windows, lavapipe on Linux, and the
/// default GPU where there is none, as on macOS. The derivative entry points are left
/// out: only the golden harness's gradient check builds them, and FXC takes minutes over
/// the largest (lens correction's reverse mode, over 25 minutes on WARP).
#[test]
fn every_kernel_s_render_passes_compile_on_the_software_gpu() {
    let options = GpuOptions {
        backend: Backend::software(),
        adapter: AdapterChoice::Preferred(CPU.to_owned()),
        ..GpuOptions::default()
    };
    let gpu = pollster::block_on(GpuContext::new(&options)).expect("a GPU adapter");
    let kernels = apertrust_operations::KERNELS
        .iter()
        .chain(pipeline::KERNELS.iter());
    let mut failed = Vec::new();
    for kernel in kernels {
        let module = naga::front::wgsl::parse_str(kernel.wgsl)
            .unwrap_or_else(|e| panic!("{}: {}", kernel.name, e.emit_to_string(kernel.wgsl)));
        for entry_point in &module.entry_points {
            let derivative = ["_backward", "_forward_diff"]
                .iter()
                .any(|end| entry_point.name.ends_with(end));
            if entry_point.stage != naga::ShaderStage::Compute || derivative {
                continue;
            }
            let label = format!("{}::{}", kernel.name, entry_point.name);
            let built = pollster::block_on(ImageKernel::with_entry_point(
                &gpu,
                &label,
                kernel.wgsl,
                &entry_point.name,
            ));
            if let Err(error) = built {
                failed.push(error.to_string());
            }
        }
    }
    assert!(
        failed.is_empty(),
        "on {}:\n{}",
        gpu.adapter.get_info().name,
        failed.join("\n")
    );
}
