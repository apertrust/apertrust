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
//! and usage for this process. The engine makes its memory budget from them.
//!
//! An FFI crate, the one place this reading may use `unsafe` (decision 65): it reaches
//! the adapter's Vulkan handles through wgpu's hal layer and reads, never changes, the
//! physical device's memory properties.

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
