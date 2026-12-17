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

//! The memory budget measured from the GPU (decision 117): what the engine plans within
//! where `engine.memory_budget` gives none, from the GPU's heaps as its driver reports
//! them, or on Metal from the device's working set and the memory available
//! (`apertrust-gpu-memory`), less a margin; [`BUDGET`] where nothing can be read.
//! Beside it the ceiling, the free memory less `MARGIN_FLOOR`, never under the budget,
//! which a zoomed view's whole-image round may take the pipelines to where no tile fits
//! the budget.

use apertrust_gpu_memory::{Heap, Metal};

use crate::gpu::GpuContext;
use crate::pipeline::{BUDGET, mebibytes};

/// The share of the free memory kept free, a fifth, for other programs, which may take
/// memory at any time, and for the estimate's error.
const MARGIN_SHARE: u64 = 5;
/// The least kept free, on a GPU with little memory, and under the ceiling, but where
/// less than it and `LEAST` together is free.
const MARGIN_FLOOR: u64 = 512 << 20;
/// The least budget, `engine.memory_budget`'s least.
const LEAST: u64 = 256 << 20;
/// How far a budget read again must move from the one in use to replace it, with its
/// ceiling ([`moved`]). The memory available drifts by megabytes from turn to turn, and
/// every plan that decides by the budget would flip at its threshold turn after turn: a
/// tiled or whole viewport, rebuilt; the fitted pipeline beside the detail; the detail
/// kept at Fit; parked results; a hold's fallback; a round's tile edges. The detail's
/// tile search, whose memo is keyed by the budget, would run again at each drag step,
/// 240 ms on a 61 MP photo. A dead band, not steps, which flip at a step's edge.
pub const DEAD_BAND: u64 = 256 << 20;

/// What the engine plans within: the budget, and the ceiling where it was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub budget: u64,
    /// The free memory less `MARGIN_FLOOR`, never under the budget: what a zoomed
    /// view's pipelines may take together where a whole-image round finds no tile within
    /// the budget (decision 99). `None` where nothing was measured: the round then takes
    /// tiles within the budget beside the pipelines, as on a GPU whose memory is unknown.
    pub ceiling: Option<u64>,
    /// Where both are read again before each plan, on Metal: what this process had
    /// allocated on the device outside the engine as they were first read, the rest of
    /// what it holds later counted as the engine's ([`from_metal`]). `None` where they are
    /// read once.
    pub reread: Option<u64>,
}

/// The budget `heaps` give, and the ceiling, `None` where they give none: no device-local heap, no budget
/// reported for it, or figures that make no sense, a heap whose usage or budget passes its
/// size, as RADV's usage can after an imported dmabuf is freed (gfx-rs/wgpu#9742).
///
/// - On an `integrated` GPU, whose heaps are one pool, the smaller of the device-local
///   heaps' size and every heap's budget together, less this process's use of them all:
///   RADV moves the budget between its heaps as the process allocates.
/// - On a discrete GPU, the device-local heaps' budget less this process's use of them;
///   the host-visible heaps are system memory, where wgpu places no buffer of the
///   pipeline's.
///
/// Then the larger of a fifth and `MARGIN_FLOOR` stays free, but the budget is never
/// under `LEAST`, which leaves less free where less than both together is free; the
/// ceiling keeps `MARGIN_FLOOR` alone free, never under the budget, so there it leaves
/// as little.
pub fn from_heaps(heaps: &[Heap], integrated: bool) -> Option<Memory> {
    if heaps
        .iter()
        .any(|heap| heap.usage > heap.size || heap.budget > heap.size)
    {
        return None;
    }
    let local = || heaps.iter().filter(|heap| heap.device_local);
    // Saturating: the sizes are the driver's, and a sum past `u64::MAX` is none to plan in.
    let sum = |figures: &mut dyn Iterator<Item = u64>| figures.fold(0, u64::saturating_add);
    let local_size = sum(&mut local().map(|heap| heap.size));
    let (pool, used) = if integrated {
        let budgets = sum(&mut heaps.iter().map(|heap| heap.budget));
        let used = sum(&mut heaps.iter().map(|heap| heap.usage));
        (local_size.min(budgets), used)
    } else {
        let budget = sum(&mut local().map(|heap| heap.budget));
        (budget, sum(&mut local().map(|heap| heap.usage)))
    };
    if local_size == 0 || pool == 0 {
        return None;
    }
    Some(within(pool.saturating_sub(used)))
}

/// The budget a Metal GPU's memory gives, and the ceiling, `None` where it reports no
/// working set. `outside` is what this process had allocated on the device outside the
/// engine as the budget was first read, in the app the window's; what the device holds
/// past it is the engine's, which the budget counts in, since the engine plans its
/// buffers within it.
///
/// What the engine may hold: what it holds now, and what more the device takes before
/// its working set, on a GPU that shares the computer's memory no more than is available
/// now. `recommendedMaxWorkingSetSize` ignores other programs' use: on a 24 GiB M4 it is
/// 17.76 GiB, where about 7 GiB fitted before macOS began to swap with the usual
/// programs open (#832). Then the margin and the ceiling as [`from_heaps`]'.
pub fn from_metal(metal: &Metal, outside: u64) -> Option<Memory> {
    if metal.working_set == 0 {
        return None;
    }
    let engine = metal.allocated.saturating_sub(outside);
    let more = metal.working_set.saturating_sub(metal.allocated);
    let more = match metal.unified {
        true => more.min(metal.available),
        false => more,
    };
    Some(Memory {
        reread: Some(outside),
        ..within(engine.saturating_add(more))
    })
}

/// The budget and ceiling within `free` bytes: the larger of a fifth and `MARGIN_FLOOR`
/// kept free, but the budget never under `LEAST`; the ceiling `MARGIN_FLOOR` alone kept
/// free, never under the budget.
fn within(free: u64) -> Memory {
    let margin = (free / MARGIN_SHARE).max(MARGIN_FLOOR);
    let budget = free.saturating_sub(margin).max(LEAST);
    let ceiling = free.saturating_sub(MARGIN_FLOOR).max(budget);
    Memory {
        budget,
        ceiling: Some(ceiling),
        reread: None,
    }
}

/// The budget and ceiling of `gpu`: measured from its heaps where they can be read, or
/// on Metal from its memory, to be read again before each plan, else [`BUDGET`] and no
/// ceiling: on a software GPU, whose one heap is all of the computer's memory, on
/// Direct3D 12 or OpenGL, or on a Vulkan device without its memory budget. Logs what it
/// found under `-d memory`.
pub fn measured(gpu: &GpuContext) -> Memory {
    let info = gpu.adapter.get_info();
    let measured = match (info.device_type, info.backend) {
        (wgpu::DeviceType::Cpu, _) => Err("a software GPU"),
        (_, wgpu::Backend::Metal) => metal(gpu, &info),
        _ => heaps(gpu, &info),
    };
    measured.unwrap_or_else(|why| {
        tracing::debug!(
            target: "memory",
            "budget: {:.0} MiB, not measured on {}: {why}",
            mebibytes(BUDGET),
            info.name
        );
        Memory {
            budget: BUDGET,
            ceiling: None,
            reread: None,
        }
    })
}

/// Whether a budget `read` again replaces the budget `in_use`: where it moved at least
/// [`DEAD_BAND`] either way.
pub fn moved(in_use: u64, read: u64) -> bool {
    in_use.abs_diff(read) >= DEAD_BAND
}

/// The budget and ceiling read again before a plan, where [`measured`] gave
/// [`Memory::reread`]: on Metal, from the device's memory now, `outside` still the
/// process's own outside the engine; `None` where it cannot be read, the engine then
/// keeping the figures it has. `outside` stays as first read, so what the window
/// allocates on the shared device later counts as the engine's. Logged under
/// `-d memory -d verbose`.
pub fn reread(gpu: &GpuContext, outside: u64) -> Option<Memory> {
    let read = apertrust_gpu_memory::metal(&gpu.adapter).ok()?;
    let memory = from_metal(&read, outside)?;
    tracing::trace!(
        target: "memory",
        "budget read again: {:.0} MiB, ceiling {:.0} MiB; {:.0} MiB allocated, {:.0} MiB available",
        mebibytes(memory.budget),
        mebibytes(memory.ceiling.unwrap_or(memory.budget)),
        mebibytes(read.allocated),
        mebibytes(read.available)
    );
    Some(memory)
}

/// The budget from `gpu`'s Vulkan heaps ([`from_heaps`]), or why there is none.
fn heaps(gpu: &GpuContext, info: &wgpu::AdapterInfo) -> Result<Memory, &'static str> {
    let heaps = apertrust_gpu_memory::heaps(&gpu.adapter)?;
    for (i, heap) in heaps.iter().enumerate() {
        tracing::debug!(
            target: "memory",
            "heap {i}, {}: {:.0} MiB, budget {:.0} MiB, in use {:.0} MiB",
            if heap.device_local { "device-local" } else { "host-visible" },
            mebibytes(heap.size),
            mebibytes(heap.budget),
            mebibytes(heap.usage)
        );
    }
    let integrated = info.device_type == wgpu::DeviceType::IntegratedGpu;
    let memory = from_heaps(&heaps, integrated)
        .ok_or("no device-local heap with a budget, or its figures make no sense")?;
    let kind = if integrated { "integrated" } else { "discrete" };
    log_measured(&memory, &info.name, kind);
    Ok(memory)
}

/// The budget from `gpu`'s Metal device ([`from_metal`]), what it has allocated now
/// counted as outside the engine, or why there is none.
fn metal(gpu: &GpuContext, info: &wgpu::AdapterInfo) -> Result<Memory, &'static str> {
    let read = apertrust_gpu_memory::metal(&gpu.adapter)?;
    tracing::debug!(
        target: "memory",
        "Metal: working set {:.0} MiB, {:.0} MiB allocated, {}",
        mebibytes(read.working_set),
        mebibytes(read.allocated),
        match read.unified {
            true => format!("unified, {:.0} MiB available", mebibytes(read.available)),
            false => "its own memory".to_owned(),
        }
    );
    let memory = from_metal(&read, read.allocated).ok_or("no working set reported")?;
    log_measured(&memory, &info.name, "Metal, read again before each plan");
    Ok(memory)
}

/// Logs a measured budget under `-d memory`, on the adapter `name`, `how` it was taken.
fn log_measured(memory: &Memory, name: &str, how: &str) {
    tracing::debug!(
        target: "memory",
        "budget: {:.0} MiB, measured on {name} ({how}): the free memory less a fifth or at least {:.0} MiB, never under {:.0} MiB; ceiling {:.0} MiB",
        mebibytes(memory.budget),
        mebibytes(MARGIN_FLOOR),
        mebibytes(LEAST),
        mebibytes(memory.ceiling.unwrap_or(memory.budget))
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    const MIB: u64 = 1 << 20;

    fn budget(heaps: &[Heap], integrated: bool) -> Option<u64> {
        from_heaps(heaps, integrated).map(|memory| memory.budget)
    }

    fn heap(size: u64, budget: u64, usage: u64, device_local: bool) -> Heap {
        Heap {
            size,
            budget,
            usage,
            device_local,
        }
    }

    /// The Radeon 780M's heaps as RADV gave them (#832): device-local 8.33 GiB with a
    /// budget of 6.34 GiB, host-visible 4.17 GiB with 3.08 GiB, 0.19 GiB in use. As an
    /// integrated GPU the pool is the device-local heap's size, under both budgets'
    /// 9.42 GiB; as a discrete one only the device-local budget would count.
    #[test]
    fn an_integrated_gpu_takes_both_budgets_up_to_the_device_local_size() {
        let heaps = [
            heap(4473921536, 3307073536, 0, false),
            heap(8947851264, 6807355392, 204 * MIB, true),
        ];
        let free = 8947851264 - 204 * MIB;
        assert_eq!(budget(&heaps, true), Some(free - free / 5));
        let free = 6807355392 - 204 * MIB;
        assert_eq!(budget(&heaps, false), Some(free - free / 5));
    }

    /// An integrated GPU whose budgets together are less than its device-local heap
    /// takes the budgets: 3 GiB, 1 in use, and of the 2 free 512 MiB kept, more than a
    /// fifth.
    #[test]
    fn an_integrated_gpu_with_little_free_takes_the_budgets() {
        let heaps = [
            heap(4 * GIB, GIB, 0, false),
            heap(8 * GIB, 2 * GIB, GIB, true),
        ];
        assert_eq!(budget(&heaps, true), Some(2 * GIB - 512 * MIB));
    }

    /// A discrete GPU with 16 GiB of VRAM, 14 of it its budget and 1 in use: a fifth of
    /// the 13 free kept free; its host-visible heap, system memory, never counted.
    #[test]
    fn a_discrete_gpu_takes_its_device_local_budget_alone() {
        let heaps = [
            heap(32 * GIB, 30 * GIB, 0, false),
            heap(16 * GIB, 14 * GIB, GIB, true),
        ];
        let free = 13 * GIB;
        assert_eq!(budget(&heaps, false), Some(free - free / 5));
    }

    /// Where a fifth is under 512 MiB, 512 MiB stays free, but the budget is never
    /// under 256 MiB, which leaves less free where under 768 MiB is.
    #[test]
    fn a_small_gpu_keeps_512_mib_free_and_plans_within_256_mib_at_least() {
        let small = [heap(2 * GIB, GIB, 0, true)];
        assert_eq!(budget(&small, false), Some(512 * MIB));
        let tiny = [heap(GIB, 600 * MIB, 0, true)];
        assert_eq!(budget(&tiny, false), Some(LEAST));
    }

    /// No device-local heap, or none with a budget reported, gives nothing to measure; nor
    /// do figures that make no sense, a usage wrapped past zero as RADV's can be.
    #[test]
    fn heaps_with_nothing_to_measure_give_no_budget() {
        let wrapped = [
            heap(4 * GIB, 3 * GIB, u64::MAX - GIB, false),
            heap(8 * GIB, 6 * GIB, 2 * GIB, true),
        ];
        assert_eq!(from_heaps(&wrapped, true), None);
        assert_eq!(from_heaps(&[], false), None);
        assert_eq!(from_heaps(&[heap(8 * GIB, 6 * GIB, 0, false)], true), None);
        assert_eq!(from_heaps(&[heap(8 * GIB, 0, 0, true)], false), None);
    }

    /// A Metal GPU's figure, from fixed readings (decision 117): what the engine holds,
    /// the device's allocations past what was outside it, and what more the device takes
    /// before its working set, on unified memory no more than is available; then the
    /// margin and the ceiling as the heaps'. Each row: working set, allocated, outside,
    /// unified, available, and the free memory the budget is taken within.
    #[test]
    fn a_metal_gpu_takes_its_working_set_or_the_memory_available() {
        let working_set = 17_760 * MIB;
        #[rustfmt::skip]
        let rows = [
            // The M4 at rest: 7 GiB available, under the working set.
            (working_set, 0, 0, true, 7 * GIB, 7 * GIB),
            // The window's 300 MiB outside the engine take from the working set alone;
            // the memory available has them off already.
            (working_set, 300 * MIB, 300 * MIB, true, 7 * GIB, 7 * GIB),
            // The engine holding 4 GiB counts them in: 4 and the 3 GiB still available.
            (working_set, 4 * GIB + 300 * MIB, 300 * MIB, true, 3 * GIB, 7 * GIB),
            // Little used elsewhere: the working set, less the window's, is the bound.
            (working_set, 300 * MIB, 300 * MIB, true, 20 * GIB, working_set - 300 * MIB),
            // The engine near the working set: what it holds and the 200 MiB left of it.
            (working_set, working_set - 200 * MIB, 0, true, 5 * GIB, working_set),
            // Past the working set: what it holds, no more.
            (working_set, working_set + GIB, 0, true, 5 * GIB, working_set + GIB),
            // The window freed some of its own since: none of the engine's counted for it.
            (working_set, 100 * MIB, 300 * MIB, true, 7 * GIB, 7 * GIB),
            // A GPU with its own memory: its working set alone, whatever is available.
            (8 * GIB, GIB, 512 * MIB, false, 0, 8 * GIB - 512 * MIB),
        ];
        for (working_set, allocated, outside, unified, available, free) in rows {
            let read = Metal {
                working_set,
                allocated,
                unified,
                available,
            };
            let row = (working_set, allocated, outside, unified, available);
            let memory = from_metal(&read, outside).unwrap();
            assert_eq!(
                memory,
                Memory {
                    reread: Some(outside),
                    ..within(free)
                },
                "{row:?}"
            );
        }
        // The margin as the heaps': a fifth of 7 GiB, 512 MiB of 2 GiB, the least of 600 MiB.
        let at = |available| {
            let read = Metal {
                working_set,
                allocated: 0,
                unified: true,
                available,
            };
            from_metal(&read, 0).unwrap()
        };
        assert_eq!(at(7 * GIB).budget, 7 * GIB - 7 * GIB / 5);
        assert_eq!(at(7 * GIB).ceiling, Some(7 * GIB - 512 * MIB));
        assert_eq!(at(2 * GIB).budget, 2 * GIB - 512 * MIB);
        assert_eq!(at(600 * MIB).budget, LEAST);
    }

    /// On Metal the budget is measured, never the fallback, and read again before each
    /// plan, what the device holds as it is first read counted as outside the engine;
    /// elsewhere this test checks nothing.
    #[test]
    fn a_metal_gpu_is_measured_and_read_again() {
        let gpu = crate::testing::gpu();
        if gpu.adapter.get_info().backend != wgpu::Backend::Metal {
            return;
        }
        let memory = measured(&gpu);
        let outside = memory.reread.expect("read again on Metal");
        assert!(
            memory
                .ceiling
                .is_some_and(|ceiling| ceiling >= memory.budget)
        );
        assert!(reread(&gpu, outside).is_some_and(|again| again.reread == Some(outside)));
    }

    /// A Metal device that reports no working set gives nothing to measure.
    #[test]
    fn a_metal_gpu_without_a_working_set_gives_no_budget() {
        let read = Metal {
            working_set: 0,
            allocated: 0,
            unified: true,
            available: 7 * GIB,
        };
        assert_eq!(from_metal(&read, 0), None);
    }

    /// The ceiling keeps 512 MiB alone free: on the Radeon 780M's heaps 8.33 GiB less the
    /// 204 MiB in use and 512 MiB, past the budget's fifth; never under the budget, as on
    /// a small GPU whose margin is the floor already, and on one with 600 MiB free, where
    /// the budget's 256 MiB least leaves 344 MiB free.
    #[test]
    fn the_ceiling_keeps_512_mib_free() {
        let heaps = [
            heap(4473921536, 3307073536, 0, false),
            heap(8947851264, 6807355392, 204 * MIB, true),
        ];
        let memory = from_heaps(&heaps, true).unwrap();
        assert_eq!(memory.ceiling, Some(8947851264 - 204 * MIB - 512 * MIB));
        assert!(memory.ceiling.unwrap() > memory.budget);
        let small = from_heaps(&[heap(2 * GIB, GIB, 0, true)], false).unwrap();
        assert_eq!(small.ceiling, Some(small.budget));
        let tiny = from_heaps(&[heap(GIB, 600 * MIB, 0, true)], false).unwrap();
        assert_eq!(tiny.ceiling, Some(LEAST));
    }
}
