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
//! them (`apertrust-gpu-memory`), less a margin; [`BUDGET`] where nothing can be read.

use apertrust_gpu_memory::Heap;

use crate::gpu::GpuContext;
use crate::pipeline::{BUDGET, mebibytes};

/// The share of the free memory kept free, a fifth, for other programs, which may take
/// memory at any time, and for the estimate's error.
const MARGIN_SHARE: u64 = 5;
/// The least kept free, on a GPU with little memory.
const MARGIN_FLOOR: u64 = 512 << 20;
/// The least budget, `engine.memory_budget`'s least.
const LEAST: u64 = 256 << 20;

/// The budget `heaps` give, `None` where they give none: no device-local heap, no budget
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
/// Then the larger of a fifth and `MARGIN_FLOOR` stays free, and the budget is never
/// under `LEAST`.
pub fn from_heaps(heaps: &[Heap], integrated: bool) -> Option<u64> {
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
    let free = pool.saturating_sub(used);
    let margin = (free / MARGIN_SHARE).max(MARGIN_FLOOR);
    Some(free.saturating_sub(margin).max(LEAST))
}

/// The budget of `gpu`: measured from its heaps where they can be read, else [`BUDGET`]:
/// on a software GPU, whose one heap is all of the computer's memory, on another backend
/// than Vulkan, or on a device without its memory budget. Logs what it found under
/// `-d memory`.
pub fn measured(gpu: &GpuContext) -> u64 {
    let info = gpu.adapter.get_info();
    let fallback = |why: &str| {
        tracing::debug!(
            target: "memory",
            "budget: {:.0} MiB, not measured on {}: {why}",
            mebibytes(BUDGET),
            info.name
        );
        BUDGET
    };
    if info.device_type == wgpu::DeviceType::Cpu {
        return fallback("a software GPU");
    }
    let heaps = match apertrust_gpu_memory::heaps(&gpu.adapter) {
        Ok(heaps) => heaps,
        Err(why) => return fallback(why),
    };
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
    let Some(budget) = from_heaps(&heaps, integrated) else {
        return fallback("no device-local heap with a budget, or its figures make no sense");
    };
    let kind = if integrated { "integrated" } else { "discrete" };
    tracing::debug!(
        target: "memory",
        "budget: {:.0} MiB, measured on {} ({kind}), a fifth or at least {:.0} MiB kept free",
        mebibytes(budget),
        info.name,
        mebibytes(MARGIN_FLOOR)
    );
    budget
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    const MIB: u64 = 1 << 20;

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
        assert_eq!(from_heaps(&heaps, true), Some(free - free / 5));
        let free = 6807355392 - 204 * MIB;
        assert_eq!(from_heaps(&heaps, false), Some(free - free / 5));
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
        assert_eq!(from_heaps(&heaps, true), Some(2 * GIB - 512 * MIB));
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
        assert_eq!(from_heaps(&heaps, false), Some(free - free / 5));
    }

    /// Where a fifth is under 512 MiB, 512 MiB stays free, and the budget is never
    /// under 256 MiB.
    #[test]
    fn a_small_gpu_keeps_512_mib_free_and_plans_within_256_mib_at_least() {
        let small = [heap(2 * GIB, GIB, 0, true)];
        assert_eq!(from_heaps(&small, false), Some(512 * MIB));
        let tiny = [heap(GIB, 600 * MIB, 0, true)];
        assert_eq!(from_heaps(&tiny, false), Some(LEAST));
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
}
