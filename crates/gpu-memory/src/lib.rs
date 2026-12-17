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

//! The GPU's memory as its driver reports it, which wgpu does not (decision 117): each
//! Vulkan heap's size, whether it is device-local, and `VK_EXT_memory_budget`'s budget
//! and usage for this process; on Metal, the device's working set and what this process
//! has allocated on it, with the computer's memory available now. The engine makes its
//! memory budget from them.
//!
//! An FFI crate, the one place this reading may use `unsafe` (decision 65): it reaches
//! the adapter's Vulkan or Metal handles through wgpu's hal layer and reads, never
//! changes, the device's memory properties.

#![allow(unsafe_code)]

/// One memory heap of the GPU, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heap {
    pub size: u64,
    /// How much of the heap this process can use before allocations may fail or slow
    /// down: other processes' use taken off, this process's own counted in.
    pub budget: u64,
    /// How much of it this process uses now.
    pub usage: u64,
    /// Whether it is the GPU's own memory, where wgpu places every buffer the CPU never
    /// maps.
    pub device_local: bool,
}

/// A Metal GPU's memory, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metal {
    /// `recommendedMaxWorkingSetSize`: how much the device's resources may take before
    /// it is likely to be overcommitted. On Apple silicon a share of the computer's
    /// memory, whatever other programs use: 17.76 GiB on a 24 GiB M4.
    pub working_set: u64,
    /// `currentAllocatedSize`: what this process's resources on the device take now.
    pub allocated: u64,
    /// `hasUnifiedMemory`: whether the GPU shares the computer's memory, as on Apple
    /// silicon, where [`Self::available`] bounds it too.
    pub unified: bool,
    /// The computer's memory available now, other programs' use taken off: free pages
    /// and those the system takes back without swapping.
    pub available: u64,
}

/// The heaps of `adapter`, or why they cannot be read: an adapter on another backend
/// than Vulkan, or a Vulkan device without Vulkan 1.1 or `VK_EXT_memory_budget`.
pub fn heaps(adapter: &wgpu::Adapter) -> Result<Vec<Heap>, &'static str> {
    #[cfg(any(target_os = "linux", windows))]
    {
        vulkan::heaps(adapter)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = adapter;
        Err("no Vulkan on this platform")
    }
}

/// The memory of `adapter` on Metal, or why it cannot be read: an adapter on another
/// backend, or memory available that the system does not report. Cheap enough to read
/// before each plan: about half a microsecond on the M4.
pub fn metal(adapter: &wgpu::Adapter) -> Result<Metal, &'static str> {
    #[cfg(target_os = "macos")]
    {
        metal::memory(adapter)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = adapter;
        Err("no Metal on this platform")
    }
}

#[cfg(any(target_os = "linux", windows))]
mod vulkan {
    use ash::vk;

    use super::Heap;

    pub(super) fn heaps(adapter: &wgpu::Adapter) -> Result<Vec<Heap>, &'static str> {
        // SAFETY: the guard keeps the adapter alive while it is held, and nothing here
        // creates, destroys or changes a Vulkan object: it only reads properties.
        let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() };
        let hal = hal.ok_or("not a Vulkan adapter")?;
        let instance = hal.shared_instance();
        let capabilities = hal.physical_device_capabilities();
        if instance.instance_api_version() < vk::API_VERSION_1_1
            || capabilities.properties().api_version < vk::API_VERSION_1_1
        {
            return Err("Vulkan older than 1.1");
        }
        // Asked of the device itself, not of wgpu's list, which leaves the extension out on
        // RADV for its own checks on each allocation: RADV charges an imported dmabuf to the
        // device-local heap and credits it to the host-visible one when it is freed
        // (gfx-rs/wgpu#9742). The engine sums the heaps where that matters, and takes figures
        // that make no sense as none.
        let raw = instance.raw_instance();
        // SAFETY: a query of the adapter's own physical device, valid while `hal` is held.
        let extensions =
            unsafe { raw.enumerate_device_extension_properties(hal.raw_physical_device()) };
        let supported = extensions.map_err(|_| "its extensions could not be listed")?;
        let named = |e: &vk::ExtensionProperties| {
            e.extension_name_as_c_str() == Ok(ash::ext::memory_budget::NAME)
        };
        if !supported.iter().any(named) {
            return Err("no VK_EXT_memory_budget");
        }
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut properties = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
        // SAFETY: Vulkan 1.1's query on the adapter's own physical device, valid while
        // `hal` is held, with the budget structure of an extension the device supports.
        unsafe {
            raw.get_physical_device_memory_properties2(hal.raw_physical_device(), &mut properties);
        }
        let memory = properties.memory_properties;
        let count = (memory.memory_heap_count as usize).min(vk::MAX_MEMORY_HEAPS);
        let heaps = (0..count)
            .map(|i| Heap {
                size: memory.memory_heaps[i].size,
                budget: budget.heap_budget[i],
                usage: budget.heap_usage[i],
                device_local: (memory.memory_heaps[i].flags)
                    .contains(vk::MemoryHeapFlags::DEVICE_LOCAL),
            })
            .collect();
        Ok(heaps)
    }
}

#[cfg(target_os = "macos")]
mod metal {
    use std::sync::OnceLock;

    use objc2_metal::MTLDevice;

    use super::Metal;

    // Mach's, in the system library every program links; libc does not declare it.
    unsafe extern "C" {
        fn host_page_size(
            host: libc::host_t,
            page_size: *mut libc::vm_size_t,
        ) -> libc::kern_return_t;
    }

    pub(super) fn memory(adapter: &wgpu::Adapter) -> Result<Metal, &'static str> {
        // SAFETY: the guard keeps the adapter alive while it is held, and nothing here
        // creates, destroys or changes a Metal object: it only reads properties.
        let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Metal>() };
        let hal = hal.ok_or("not a Metal adapter")?;
        let device = hal.raw_device();
        let unified = device.hasUnifiedMemory();
        Ok(Metal {
            working_set: device.recommendedMaxWorkingSetSize(),
            allocated: device.currentAllocatedSize() as u64,
            unified,
            available: if unified { available()? } else { 0 },
        })
    }

    /// The computer's memory available now: free pages, file-backed pages and purgeable
    /// ones, which the system takes back without swapping, as `host_statistics64` counts
    /// them. Not free and inactive pages, nor `kern.memorystatus_level`, which follow other
    /// programs' use far less: on the M4, with the usual programs open and the compressor
    /// holding 7 GiB, as another process took 2, 4 and 6 GiB, free and inactive pages
    /// moved by 1.0, 1.7 and 1.8 GiB, since the system takes the file cache first and moves
    /// anonymous pages to the inactive list, which it frees only by compressing or swapping
    /// them, and `kern.memorystatus_level` by 1, 3 and 0 % of 24 GiB, as it counts memory
    /// the compressor can still make. Free, file-backed and purgeable pages moved by 2.0,
    /// 4.0 and 5.1 GiB, the last as macOS began to compress, from 7 to 8 GiB at rest, about
    /// what fitted before macOS swapped (#832).
    fn available() -> Result<u64, &'static str> {
        // mach_host_self() adds a reference to the host port at each call: taken once.
        static HOST: OnceLock<libc::mach_port_t> = OnceLock::new();
        #[expect(
            deprecated,
            reason = "libc points to the mach2 crate, which Apertrust does not use"
        )]
        // SAFETY: a call with no arguments, returning this task's name for the host port.
        let host = *HOST.get_or_init(|| unsafe { libc::mach_host_self() });
        // SAFETY: integers alone, for which zero is a value.
        let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
        let mut count = libc::HOST_VM_INFO64_COUNT;
        // SAFETY: `stats` is a `vm_statistics64` of `count` integers, which the call fills
        // up to the count it writes back.
        let result = unsafe {
            libc::host_statistics64(
                host,
                libc::HOST_VM_INFO64,
                (&raw mut stats).cast(),
                &raw mut count,
            )
        };
        if result != libc::KERN_SUCCESS {
            return Err("the memory available could not be read");
        }
        // The host's page size, the one its counts are in: not `vm_page_size`, this task's,
        // which may differ from it in an x86_64 build under Rosetta.
        let mut page: libc::vm_size_t = 0;
        // SAFETY: the host port above and a `vm_size_t` the call writes.
        if unsafe { host_page_size(host, &raw mut page) } != libc::KERN_SUCCESS || page == 0 {
            return Err("the page size could not be read");
        }
        let page = page as u64;
        // The speculative pages, the file read ahead, are in both `free_count` and
        // `external_page_count` (`vm_stat` shows free pages less them): counted once.
        let pages = (u64::from(stats.free_count) + u64::from(stats.external_page_count))
            .saturating_sub(u64::from(stats.speculative_count))
            + u64::from(stats.purgeable_count);
        Ok(pages * page)
    }
}
