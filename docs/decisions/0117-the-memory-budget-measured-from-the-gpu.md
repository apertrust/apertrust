# 0117. The memory budget measured from the GPU

## Context

The engine plans every render within one memory budget ([0012](0012-planning-regions-scale-and-cache-points.md), [0013](0013-tiled-exports-equal-to-untiled-ones.md), [0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). The budget covers:

- an export's tiles;
- the viewport's cache points;
- the zoomed view's detail and its rounds.

wgpu reports no memory size, so the budget was a setting, `engine.memory_budget`. It was 2 GB by default whatever the GPU ([0008](0008-a-gpu-resident-fp32-pipeline-on-wgpu.md)), and it was shown in Settings › Processing › Hardware acceleration ([0082](0082-hardware-acceleration-the-backends-the-graphics-card-and-the-api-as-settings.md)).

2 GB is wrong both ways. The Radeon 780M is an integrated GPU with a 512 MiB carve-out and 12 GiB of GTT. Its Vulkan device-local heap holds 8.33 GiB. At 2 GB a 61 MP photo with the Colour Equalizer's guided filter could not be zoomed past about half, while it renders at 6 GB (#771, #832). On a discrete GPU with 4 GB of VRAM, 2 GB is too much for both pipelines beside every other program's buffers. With 16 GB it is far too little.

RADV's own accounting has an open bug (gfx-rs/wgpu#9742). It charges an imported dmabuf to the device-local heap when it is made and credits it to the host-visible heap when it is freed, so each heap's usage drifts. On other drivers wgpu checks the budget before each allocation. On RADV it leaves the extension out, because the drift gave it spurious out-of-memory errors. The drift moves usage between heaps without changing their sum.

Measured on the 780M (#832):

- wgpu places every buffer the CPU never maps, all of the pipeline's, in a `DEVICE_LOCAL` memory type alone (`gpu_allocator::MemoryLocation::GpuOnly`), and fails with out of memory where that heap is full, trying no other.
- RADV lays the carve-out and the GTT out as two heaps, device-local (8.33 GiB) and host-visible (4.17 GiB), but they are one pool. As the process's device-local use grows, its budget grows from 6.34 GiB to the heap's size while the host-visible budget shrinks. The two together are what is free. 8.25 GiB of GPU-only buffers were made, at full speed past the starting budget.

## Decision

**The engine measures its budget from the GPU it opened**, as a session or a command starts, where `engine.memory_budget` gives none.

- **Where it reads:** Vulkan's `VK_EXT_memory_budget`, through wgpu's hal layer. It gives each heap's size, whether it is device-local, and this process's budget and usage, with other processes' use already taken off. The reading is `unsafe`, so it lives in an FFI crate of its own, `apertrust-gpu-memory` ([0065](0065-names-and-crates.md)). It is read-only: wgpu still makes, places and frees every buffer, and the figures only size the engine's plans, as the fixed 2 GB did. The extension is asked of the device itself, since wgpu leaves it out of its own list on RADV (below).
- **On Metal:** the reading is the device's `recommendedMaxWorkingSetSize` and `currentAllocatedSize`, through wgpu's hal layer. On unified memory, as on Apple silicon, it also includes the computer's memory available now. That is the free, file-backed and purgeable pages from `host_statistics64`, which the system takes back without swapping.
- **The figure:**
  - on an integrated GPU, whose heaps are one pool, the smaller of the device-local heaps' size and every heap's budget together, less this process's usage of them;
  - on a discrete GPU, the device-local heaps' budget less this process's usage of them; the host-visible heap is system memory across PCIe, where wgpu places no buffer of the pipeline's;
  - on Metal, what the engine holds (the device's allocations past what was outside the engine as it was first read) plus what more the device takes before its working set. On unified memory this is no more than is available now. The working set ignores other programs' use: it is 17.76 GiB on a 24 GiB M4, where about 7 GiB fitted before macOS began to swap (#832).
- **Figures that make no sense are none:** a heap whose usage or budget passes its size, as RADV's usage can be once an imported dmabuf is freed, gives the fallback below.
- **A margin:** the larger of 20 % of that figure and 512 MiB stays free. It is for other programs, which may take memory at any time, and for the estimate's error. The budget is never under 256 MiB, the setting's least. Where under 768 MiB is free, that leaves less than the margin free.
- **A ceiling beside it:** the same free memory less 512 MiB alone, never under the budget.
  - Zoomed, a whole-image round that finds no tile within what the fitted pipeline and the detail leave takes tiles within the budget. It never goes past what the ceiling leaves beside them ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)). The whole budget beside an untiled fitted pipeline came to 8.3 GB at 77% on a 61 MP photo, of the Radeon 780M's 8.5.
  - A live photo's thumbnail still makes no more of its own than the ceiling leaves beside the live pipelines, nor than the budget ([0102](0102-a-photo-never-edited-is-rendered-while-it-is-shown.md)). Its full-resolution raw stage beside a tiled fitted pipeline, 2.5 GB on a 61 MP photo, is counted with it. A thumbnail past what the ceiling leaves is tried again later, as the detail goes or the photo leaves.
  - A budget not measured or given by the setting has no ceiling. The round's tiles, and the still, fit the budget alone.
- **Read once,** as the session starts, and as each CLI command opens its GPU. Reading again before a plan that grows (a zoom, a larger window, another photo) is planned. On Metal, whose GPU shares the computer's memory with every other program, the session reads it again before each plan, at the start of each turn. That takes about half a microsecond on the M4. A reading replaces the budget in use, with its ceiling, only where it moved at least 256 MiB, a dead band. So drift of a few megabytes never flips a plan at a threshold turn after turn, and never misses the zoomed detail's memo of its tile search. What the process had allocated outside the engine is fixed at the first reading, so what the window allocates on the shared device later counts as the engine's.
- **Where nothing can be measured,** 2048 MiB, the default of before: Direct3D 12 until its reading is built (DXGI's `QueryVideoMemoryInfo`), a Vulkan driver without the extension or Vulkan 1.1, and a software GPU, whose one heap is all of the computer's memory.
- **`engine.memory_budget` is an override,** for a GPU whose measurement does not work reliably: a value in `settings.toml` or `--conf engine.memory_budget=N` is the budget as given, 256 to 65536 MiB. It leaves the Settings dialog.
- **What was found is logged:** `-d memory` names each heap with its size, budget and usage, the figure, the margin and the ceiling; `-d settings`, whether the budget was measured or given.

## Options considered

- **2 GB for every GPU,** as before: a third of what the 780M can use, too much for a GPU with 4 GB of VRAM.
- **The device-local budget alone on an integrated GPU:** 6.34 GiB on the 780M where 8.33 GiB is usable, since RADV moves the budget between its heaps as the process allocates.
- **Every heap's budget on a discrete GPU too:** its host-visible heap is system memory, where wgpu places no pipeline buffer.
- **amdgpu's sysfs counters** (`mem_info_vram_*`, `mem_info_gtt_*`): no `unsafe`, but AMD on Linux alone, and every process's use together.
- **wgpu's `MemoryBudgetThresholds` alone:** it fails an allocation past a share of the native budget, but plans nothing; it may be added beside this.
- **`kern.memorystatus_level`, or free and inactive pages, as Metal's memory available.** On the M4, another program took 2, 4 and 6 GiB in turn, and each measure moved as follows:
  - the level moved by 1, 3 and 0 %;
  - free and inactive pages moved by 1.0, 1.7 and 1.8 GiB;
  - free, file-backed and purgeable pages moved by 2.0, 4.0 and 5.1 GiB.

  The system takes the file cache first and moves anonymous pages to the inactive list, which it frees only by compressing or swapping them.
- **A margin of a third:** more than other programs need beside a budget that already takes their use off.
- **Keeping the setting in Settings as Automatic or a number:** an optional number control for a value people set only where the measurement fails.

## Consequences

- On the 780M the budget at start is about 6.7 GiB, where it was 2 GiB, so larger rounds and details fit; a round's submissions must stay within the driver's time limit at those sizes (#833).
- On the M4 with the usual programs open the budget is about 5 to 6 GiB, where it was 2 GiB, and it follows other programs: 2.8 GiB while another held 4 GiB. Windows on Direct3D 12 keeps 2048 MiB until its reading is built.
- On RADV nothing in wgpu refuses an allocation past the budget, so the engine's plan is the only guard there, as the fixed 2 GB was. An allocation past what the GPU has fails as out of memory, which the engine catches. The integrated GPU's figure sums the heaps, so RADV's drift between them leaves it as it is. On a discrete AMD GPU the drift can only shrink the budget.
- `as_hal` and the hal's handles may change with a wgpu release; the reading is one crate, and where it fails the engine plans within 2048 MiB.
- Decision 8's budget is no longer a fixed setting, and decision 82's Hardware acceleration group loses its Memory budget row.
- Tests:
  - the figure for an integrated and a discrete GPU's heaps;
  - the margin and its floor, the ceiling, and the fallback where nothing is read;
  - a round refused where neither what is left nor the ceiling fits a tile;
  - a still refused where the ceiling leaves it nothing beside the live pipeline;
  - an explicit setting given as it is.
