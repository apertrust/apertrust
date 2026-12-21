# 0082. Hardware acceleration: the backends, the graphics card and the API as settings

## Context

Every Apertrust process creates one wgpu instance (`gpu::instance_descriptor`), and the app's window and the engine share its device (decision 17). The instance loaded every native backend, GL among them, though the engine never chooses GL and no test runs on it. A broken OpenGL driver then stops the app at start: AMD's 32.0.32015.7029 (Radeon 780M) crashes in `atio6axx.dll` as wgpu lists adapters whenever GL loads beside Direct3D 12 or Vulkan, in the app, the CLI and the tests alike.

The graphics card was a text setting, `engine.adapter`, matched against adapter names, so it could not tell one GPU on Direct3D 12 from the same GPU on Vulkan, and nobody could see what there was to choose. The API could only be chosen with wgpu's `WGPU_BACKEND`, which no user knows. On Windows wgpu chooses Vulkan wherever the GPU has a Vulkan driver.

## Decision

**The default backends are wgpu's primary set, never GL:** Direct3D 12 and Vulkan on Windows, Vulkan on Linux, Metal on macOS. `WGPU_BACKEND` still chooses others, GL among them, for experiments.

**Settings › Processing's first group, Hardware acceleration,** applies every change after a restart, since the window's device is the engine's (its second, Warps, applies at once: [0123](0123-the-warp-interpolator-a-setting.md)):

| Row | Setting | What it holds |
| --- | --- | --- |
| Graphics card | `engine.adapter` | A list: Automatic, then each hardware adapter the chosen API finds by name, in the order Automatic ranks them, then a separator and **CPU (no graphics card), slow**, the software adapter, whatever the platform calls it (WARP, lavapipe). Stored as the adapter's name, as before, Automatic as the empty text and CPU as the reserved `cpu` |
| Graphics API | `engine.backend` (new), Windows only (`platforms`) | Automatic, Direct3D 12, Vulkan. Hidden where the platform has one API |

The memory budget is no row here: the engine measures it from the GPU, `engine.memory_budget` overriding it in `settings.toml` or with `--conf` ([0117](0117-the-memory-budget-measured-from-the-gpu.md)).

- **Automatic** is the default of both lists: wgpu's choice, the high-performance adapter on the first backend that has it. It reads "Automatic" alone; the In use line shows what it runs.
- **The card list** holds the adapters the chosen API finds. A short-lived helper process lists them as the dialog opens. So a driver that crashes as it is loaded takes down the helper, not Apertrust, and the row says the cards could not be listed. The helper never loads a backend the setting leaves out.

  A name two adapters share, the same card under Direct3D 12 and Vulkan or two identical GPUs, is listed once. Changing the API lists the cards again. A card the new API lacks goes back to Automatic, saying so on the row.
- **Matching a stored name:** the adapter whose name is the stored text exactly, else, for a name typed by hand as before, the first whose name holds it; `cpu`, the software adapter of the chosen API.
- **CPU where the API has none,** Vulkan on Windows or Linux without lavapipe, is listed disabled, saying it is not found with that API; the Mac, whose Metal has none, does not list it.
- **The adapter's own name** for the software adapter is never shown: the list, the In use line and the warnings say CPU.
- **A card no longer there,** after a GPU is removed or the settings come from another computer, shows "Graphics card not found: Automatic used" in the warning colour, and Automatic runs (decision 7).
- **An "In use" line** under the rows always shows the adapter and API running now. Without a hardware GPU in use, a warning says that Apertrust renders on the processor and is slower.
- **Restart now.** A setting that applies after a restart may have a value other than the one this run started with, compared as values. While that is so, the line "Your choice applies when Apertrust restarts" under the In use line has a Restart now button, the app's `restart` action.

  Apertrust quits as Quit does, through its own quit path. That path saves edits and settings, closes the dialog open as its Cancel, and asks the quit alert where a job runs. Once it has ended, Apertrust starts again with the same flags and what is open:
  - the photos alone by their paths, the active one first (that one alone where all of them would make too long a command line for Windows);
  - a folder as what was open last.
- **A start that did not finish** opens the GPU with Automatic.
  - Before the app opens its device, it writes a marker in the user data folder naming the card and API it tries. It holds the marker locked for the whole start, and removes it once the first frame is drawn.
  - A marker another start holds locked is that start's, under way at the same moment. It is neither read nor written, and this start keeps none.
  - Once the instance lock is built ([0089](0089-one-instance-and-one-window-per-user-data-folder.md)), a second start on the folder hands off, or on macOS is refused, before it reaches the marker. So only the instance's own start writes one. The marker's lock stays as a guard.
  - A start that finds an unlocked marker, the last start having crashed, hung or been closed with a black window, ignores the card and API settings for this run and keeps them in the file. It says so in the window, over its top on every platform: "{ app-name } did not start last time with { card } on { api }, so it started with Automatic". The notice has Keep Automatic, which clears the two settings, and Try again, which restarts with them.
  - Where the marker names Automatic itself, the start opens the CPU and says so, with Keep CPU and Try again.
  - Where the API has no CPU adapter (Metal, Linux without lavapipe), wgpu's choice opens again. The notice says it started with Automatic, with Close alone.
  - Where the user data folder cannot be written, there is no marker.
- **The API that did not start is left out** of the start after it, so a driver that crashes as its API loads is not loaded again.
  - Where the marker names an API and Automatic loads another (on Windows, Direct3D 12 and Vulkan), the start opens Automatic's card on the other API alone. The notice ends "…so it started with Automatic on { api }". Keep, "Keep Automatic on { api }", sets the card to Automatic and the API to that one.
  - That start's marker says it is such a start. So where it does not finish either, the next start goes to the CPU, as after Automatic, and never back to the API first left out.
  - Where the marker names Automatic, the CPU opens on the API whose software adapter the platform has. On Windows that is Direct3D 12 alone for WARP, with Vulkan left out. Keep CPU keeps that API with it.
  - Where the API that did not start is the only one Automatic loads (Vulkan on Linux, Metal on macOS), or `WGPU_BACKEND` chose it, nothing is left out. The start opens Automatic, and Keep clears both settings.
- **`--safe-mode`** starts the app with Automatic for this run. The card and API settings are kept in the file but ignored, as darktable's `--disable-opencl` does for OpenCL. It wins over a marker found, with no notice, and this start's marker names what it tries. Restart now keeps it only while the card and API are as the run started. Try again never keeps it.
- **The CLI** takes `--backend NAME` (`auto`, `dx12`, `vulkan`, the setting's names; on macOS Automatic is Metal) beside `--adapter`, and `--conf engine.backend=…`. Precedence: `WGPU_BACKEND`, then the flag, then `--conf`, then the file, then Automatic; `-d settings` says which won. An unknown name typed for the run is an error.

## Options considered

- **Keeping GL:** a broken OpenGL driver stops Apertrust for a backend it never uses.
- **GL out on Windows alone:** Linux keeps a backend nothing tests; Vulkan covers every GPU Apertrust supports there, lavapipe included.
- **One combined list,** each card with its API ("RTX 5060 · Direct3D 12", "RTX 5060 · Vulkan"): one control, but every card twice and a technical word in front of everyone.
- **The API only through `WGPU_BACKEND`:** nobody finds it, and a person cannot work round a broken driver from Settings.
- **The software adapter only as a fallback:** a person whose driver misbehaves could not choose it.
- **The software adapter stored by its name:** lavapipe's name carries the LLVM version, so a Mesa update would turn the choice into "not found" and run the hardware GPU the person moved away from.
- **Listing the cards in Apertrust's own process:** a driver crashing as it loads would close Apertrust from Settings, as AMD's OpenGL driver did at start.
- **Two identical GPUs told apart by their PCI slot:** a second stored field for machines photo editing rarely runs on.
- **The note without Restart now:** a person must quit and start again by hand for a setting that only applies then.
- **Recovery always on Automatic's APIs:** a driver that crashes as its API loads, as Vulkan's can on Windows, stops every start after it too, since Automatic loads that API again.
- **No way back from a GPU setting that stops the app:** Settings, the only place to change it, is out of reach once the app cannot start; editing `settings.toml` by hand is no answer for most people.

## Consequences

- `gpu::instance_descriptor` takes the backend setting; the app builds the window's instance from the same options, so the window and the engine never disagree on the device.
- The settings schema uses decision 43's `platforms` field for the first time. It keeps `engine.adapter` a text; the Settings dialog draws its row as a list of what the helper lists.
- Restart now is the app's, an action of its own, `restart`, for every setting that applies after a restart.
  - The app to start is found before the app quits. Where it cannot be found, nothing quits and the waiting line says why.
  - The new process starts as the app's last step, after its event loop has returned, so it never races the old one for a file. It is the same executable on Windows and Linux (on Linux `/proc/self/exe`, or the AppImage it runs from where the executable lies in its mount). On macOS it is the app bundle through `open -n -a` when no terminal started it, else the executable.
  - Before it starts, the ending instance releases the instance lock and its channel ([0089](0089-one-instance-and-one-window-per-user-data-folder.md), planned). So the new process becomes the instance rather than handing off to the one ending.
  - The new process is given the same flags, with the folders an environment variable chose among them, since `open` passes no environment. It is also given what is open:
    - the photos alone, the active one first, or that one alone where all of them would pass 30,000 characters, under the 32,767 Windows takes;
    - a folder as what was open last;
    - for nothing, or for what is no longer there, the start window.
- The marker is `starting.toml` in the user data folder (`Folders::starting`), locked with the standard library's file lock, naming what the start tries: the settings before anything loads a driver, then what the engine's settings resolve them to, `WGPU_BACKEND` included. The engine takes the run's Automatic or CPU, and its API, through `Options::instead`, which logs why under `-d settings`; `gpu::Backend::without` gives the API left after the one that did not start, and `gpu::Backend::software` the CPU's. The CLI writes no marker and has no `--safe-mode`.
- A crash after the first frame, as while a photo's kernels compile, is not caught: the marker has gone by then.
- `apertrust-cli gpu` is a diagnostic tool. It says which backends it asked for and why (Automatic, the settings file, `--backend`, `--conf` or `WGPU_BACKEND`). It lists their adapters, marking the one Automatic opens and the software one as CPU under its own name.
