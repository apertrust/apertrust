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

//! `info` and `gpu`: what the decoder reports about a raw, and the GPU adapters with the
//! one the engine opens.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use apertrust_engine::gpu::{self, GpuContext};
use apertrust_engine::settings::{self as engine, Source};
use apertrust_raw::{CfaColor, Pixels, Rect};

use crate::backend_named;

/// `info FILE`.
#[derive(Debug, clap::Args)]
pub struct Args {
    pub file: PathBuf,
}

/// `gpu`: the adapter and the graphics API to open.
#[derive(Debug, clap::Args)]
pub struct GpuArgs {
    /// Use the adapter of exactly this name, else the first whose name contains it,
    /// ignoring case, or cpu for the software adapter (WARP, lavapipe); one that
    /// names none is an error. Before the settings' engine.adapter; empty for wgpu's
    /// choice.
    #[arg(long)]
    pub adapter: Option<String>,
    /// The graphics API: auto (wgpu's primary ones, Metal on macOS), dx12 or vulkan;
    /// one this build lacks, or that finds no adapter, is an error. Before --conf and
    /// the settings' engine.backend, after WGPU_BACKEND.
    #[arg(long, value_name = "NAME", value_parser = backend_named)]
    pub backend: Option<gpu::Backend>,
}

pub(crate) fn show_info(path: &Path) -> Result<()> {
    let start = Instant::now();
    let raw = apertrust_raw::decode_file(path)?;
    let decoded = start.elapsed();

    let camera = &raw.camera;
    if camera.alias == camera.model {
        println!("Camera: {} {}", camera.make, camera.model);
    } else {
        println!(
            "Camera: {} {}, an alias of the {}",
            camera.make, camera.alias, camera.model
        );
    }
    println!(
        "Size: {}×{}, {} value(s) per pixel, orientation {:?}",
        raw.width, raw.height, raw.components, raw.orientation
    );
    let rect = |r: Rect| format!("{}×{} at ({}, {})", r.width, r.height, r.x, r.y);
    println!(
        "Active area: {}; default crop: {}; {} masked area(s)",
        rect(raw.active_area),
        raw.default_crop.map_or("none".to_owned(), rect),
        raw.masked_areas.len()
    );
    match &raw.cfa {
        Some(cfa) => {
            let rows: Vec<String> = cfa
                .colors
                .chunks(cfa.width as usize)
                .map(|row| row.iter().map(|&c| cfa_letter(c)).collect())
                .collect();
            println!("Mosaic: {}×{}, {}", cfa.width, cfa.height, rows.join(" "));
        }
        None => println!("Mosaic: none"),
    }
    let black = &raw.black_level;
    println!(
        "Levels: black {}×{} {:?}, white {:?}",
        black.width, black.height, black.values, raw.white_levels
    );
    if let Some(masked) = raw.masked_black() {
        println!(
            "Black measured from the masked areas, as darktable measures it: {:?}",
            masked.values
        );
    }
    match &raw.white_balance {
        Some(wb) => println!("White balance as shot: {wb:?}"),
        None => println!("White balance as shot: none"),
    }
    match raw.iso {
        Some(iso) => println!("ISO: {iso}"),
        None => println!("ISO: none recorded"),
    }
    match raw.exposure_bias {
        Some(ev) => println!("Exposure bias: {ev:+.2} EV"),
        None => println!("Exposure bias: none recorded"),
    }
    print!("{}", lens_lines(raw.focal_length, raw.crop_factor));
    if let Some(limit) = raw.linear_response_limit {
        println!("Linear response limit: {limit}");
    }
    for matrix in &raw.color_matrices {
        println!(
            "XYZ to camera ({:?}): {:?}",
            matrix.illuminant, matrix.xyz_to_camera
        );
    }
    let (min, max) = match &raw.pixels {
        Pixels::U16(values) => {
            let (min, max) = values
                .iter()
                .fold((u16::MAX, 0), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            (f64::from(min), f64::from(max))
        }
        Pixels::F32(values) => values.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &v| {
            (lo.min(f64::from(v)), hi.max(f64::from(v)))
        }),
    };
    println!("Values: {min} to {max}");
    println!("Read and decoded in {:.0} ms", decoded.as_secs_f64() * 1e3);
    Ok(())
}

/// The focal length in mm and the crop factor as darktable reads them, each 0 for none.
fn lens_lines(focal_length: f32, crop_factor: f32) -> String {
    let focal_length = if focal_length > 0.0 {
        format!("{focal_length} mm")
    } else {
        "none recorded".to_owned()
    };
    let crop_factor = if crop_factor > 0.0 {
        format!("{crop_factor:.2}")
    } else {
        "none".to_owned()
    };
    format!("Focal length: {focal_length}\nCrop factor: {crop_factor}\n")
}

fn cfa_letter(color: CfaColor) -> char {
    match color {
        CfaColor::Red => 'R',
        CfaColor::Green => 'G',
        CfaColor::Blue => 'B',
        CfaColor::Cyan => 'C',
        CfaColor::Magenta => 'M',
        CfaColor::Yellow => 'Y',
        CfaColor::White => 'W',
        CfaColor::FujiGreen => 'g',
        CfaColor::Unknown => '?',
    }
}

pub(crate) async fn show_gpu(engine: engine::Options) -> Result<()> {
    // A backend this build lacks lists nothing: said before anything is listed.
    gpu::check_backend(&engine.gpu)?;
    // What the instance asks for, of what this build has: wgpu's primary set names Metal
    // on every platform. wgpu says nothing of which of them loaded: one that did not lists
    // no adapter.
    let asked =
        gpu::instance_descriptor(&engine.gpu).backends & wgpu::Instance::enabled_backend_features();
    let variable = std::env::var(engine::BACKEND_VARIABLE).ok();
    println!(
        "{}",
        backends_line(
            asked,
            engine.gpu.backend,
            engine.sources[2],
            variable.as_deref()
        )
    );
    let adapters: Vec<wgpu::AdapterInfo> = gpu::adapters(&gpu::instance(&engine.gpu))
        .await
        .iter()
        .map(wgpu::Adapter::get_info)
        .collect();
    print!("{}", adapter_lines(&adapters, gpu::power_preference()));

    let gpu = GpuContext::new(&engine.gpu).await?;
    let info = gpu.adapter.get_info();
    let limits = gpu.device.limits();
    const MIB: u64 = 1 << 20;
    println!();
    println!(
        "Engine device: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    if !info.driver.is_empty() {
        println!("  Driver: {} {}", info.driver, info.driver_info);
    }
    println!("  Max buffer: {} MiB", limits.max_buffer_size / MIB);
    println!(
        "  Max storage buffer binding: {} MiB",
        limits.max_storage_buffer_binding_size / MIB
    );
    println!(
        "  Storage buffers per stage: {}, offset alignment {} bytes",
        limits.max_storage_buffers_per_shader_stage, limits.min_storage_buffer_offset_alignment
    );
    println!(
        "  Workgroup: {}×{}×{}, {} invocations, {} KiB of workgroup memory",
        limits.max_compute_workgroup_size_x,
        limits.max_compute_workgroup_size_y,
        limits.max_compute_workgroup_size_z,
        limits.max_compute_invocations_per_workgroup,
        limits.max_compute_workgroup_storage_size / 1024
    );
    println!(
        "  Workgroups per dimension: {}",
        limits.max_compute_workgroups_per_dimension
    );
    Ok(())
}

/// The graphics APIs' names, as the app's Settings names them.
fn api_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Dx12 => "Direct3D 12",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Gl => "OpenGL",
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        wgpu::Backend::Noop => "none",
    }
}

/// `gpu`'s line of the backends the engine's instance `asked` for, as this build has them,
/// and why: `engine.backend`'s `chosen` value and where it came from, `from`, or
/// `WGPU_BACKEND`'s text, `variable`, where it came first (decision 82).
fn backends_line(
    asked: wgpu::Backends,
    chosen: gpu::Backend,
    from: Source,
    variable: Option<&str>,
) -> String {
    let every = [
        wgpu::Backend::Dx12,
        wgpu::Backend::Vulkan,
        wgpu::Backend::Metal,
        wgpu::Backend::Gl,
        wgpu::Backend::BrowserWebGpu,
    ];
    let names: Vec<&str> = every
        .into_iter()
        .filter(|backend| asked.contains(wgpu::Backends::from(*backend)))
        .map(api_name)
        .collect();
    let names = names.join(", ");
    let why = match (from, variable) {
        (Source::Variable(name), Some(text)) => format!("from {name}={text}"),
        (from, _) => {
            let chosen = match chosen {
                gpu::Backend::Auto => "Automatic",
                gpu::Backend::Dx12 => "Direct3D 12",
                gpu::Backend::Vulkan => "Vulkan",
            };
            let source = match from {
                Source::Default => "the default".to_owned(),
                Source::File => "the settings file".to_owned(),
                other => other.to_string(),
            };
            format!("{chosen}, from {source}")
        }
    };
    format!("Backends asked for: {names} ({why})")
}

/// `gpu`'s list of `adapters`, in wgpu's order, each with its name, backend and kind, the
/// one Automatic opens for `preference` marked, and the software adapter marked as CPU,
/// which `--adapter cpu` opens; its own name kept, as this is a tool for finding out.
fn adapter_lines(adapters: &[wgpu::AdapterInfo], preference: wgpu::PowerPreference) -> String {
    let kinds: Vec<wgpu::DeviceType> = adapters.iter().map(|info| info.device_type).collect();
    let automatic = gpu::automatic(&kinds, preference);
    let mut text = String::from("Adapters:\n");
    for (at, info) in adapters.iter().enumerate() {
        let mut line = format!(
            "  {} ({:?}, {:?})",
            info.name, info.backend, info.device_type
        );
        if info.device_type == wgpu::DeviceType::Cpu {
            line.push_str("  CPU, --adapter cpu");
        }
        if automatic == Some(at) {
            line.push_str("  <- Automatic");
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests;
