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

//! GPU adapter and device setup.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use apertrust_base::settings::Choice;
use thiserror::Error;

use crate::compute::ComputeError;

/// How the engine chooses its GPU adapter, and the device it opens on it.
#[derive(Debug, Clone, Default)]
pub struct GpuOptions {
    /// Which graphics API its instance loads: wgpu's primary backends by default.
    pub backend: Backend,
    /// Which adapter to open: wgpu's choice by default.
    pub adapter: AdapterChoice,
    /// Open the device binding at most this many bytes of a storage buffer at once,
    /// when the adapter allows more: to render, on any GPU, as on one that binds less,
    /// such as lavapipe with 128 MiB (decision 14).
    pub max_storage_binding: Option<u64>,
    /// Open the device with bound windows' offsets aligned to at least this many bytes,
    /// a power of two up to WebGPU's largest, 256, when the adapter asks for less.
    pub storage_offset_alignment: Option<u32>,
}

/// The graphics API the engine's instance loads, and a window's that shares its device
/// (decision 82), as `engine.backend`, `--backend` or `--conf engine.backend` asks.
/// `WGPU_BACKEND`, where set, comes before it ([`instance_descriptor`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Backend {
    /// wgpu's primary backends: Direct3D 12 and Vulkan on Windows, Vulkan on Linux, Metal
    /// on macOS, never GL.
    #[default]
    Auto,
    Dx12,
    Vulkan,
}

/// Each by its id, as the setting, `--conf` and `--backend` take it, in the order Settings
/// › Processing lists them on Windows, the only platform with a choice. macOS has Metal
/// alone, which Automatic is there.
impl Choice for Backend {
    const OPTIONS: &'static [(Backend, &'static str)] = &[
        (Backend::Auto, "auto"),
        (Backend::Dx12, "dx12"),
        (Backend::Vulkan, "vulkan"),
    ];
}

impl Backend {
    /// Its id, as `--backend` and `-d settings` write it.
    pub fn name(self) -> &'static str {
        let found = Backend::OPTIONS
            .iter()
            .find(|(backend, _)| *backend == self);
        found.map_or("auto", |(_, name)| name)
    }

    /// The backends an instance loads for it.
    pub fn backends(self) -> wgpu::Backends {
        match self {
            Backend::Auto => wgpu::Backends::PRIMARY,
            Backend::Dx12 => wgpu::Backends::DX12,
            Backend::Vulkan => wgpu::Backends::VULKAN,
        }
    }

    /// Whether this build of wgpu has it, so an instance can find an adapter on it:
    /// [`Backend::Auto`] always.
    pub fn built(self) -> bool {
        self.built_in(wgpu::Instance::enabled_backend_features())
    }

    /// Whether a build of wgpu with `backends` has it: [`Backend::Auto`] always.
    pub fn built_in(self, backends: wgpu::Backends) -> bool {
        self == Backend::Auto || backends.contains(self.backends())
    }

    /// The API a start opens after one with this API that did not finish (decision 82),
    /// in this build ([`Backend::without_in`]).
    pub fn without(self) -> Backend {
        self.without_in(wgpu::Instance::enabled_backend_features())
    }

    /// The API a start opens after one with this API that did not finish, in a build of
    /// wgpu with `backends`: what Automatic loads but this one, the API left, so a driver
    /// that crashed as it loaded is not loaded again; Automatic where nothing else is left,
    /// as where this is the only API Automatic loads (Vulkan on Linux) or Automatic itself.
    pub fn without_in(self, backends: wgpu::Backends) -> Backend {
        if self == Backend::Auto {
            return Backend::Auto;
        }
        let left = wgpu::Backends::PRIMARY & backends & !self.backends();
        let found = [Backend::Dx12, Backend::Vulkan]
            .into_iter()
            .find(|api| left.contains(api.backends()));
        found.unwrap_or(Backend::Auto)
    }

    /// The API a start opens the CPU on after one with Automatic that did not finish
    /// (decision 82), in this build ([`Backend::software_in`]).
    pub fn software() -> Backend {
        Backend::software_in(wgpu::Instance::enabled_backend_features())
    }

    /// The API a start opens the CPU on after one with Automatic that did not finish, in a
    /// build of wgpu with `backends`: Direct3D 12 alone where it is built, as WARP is its
    /// software adapter on every Windows, Vulkan left out; else Automatic, the platform's
    /// only API.
    pub fn software_in(backends: wgpu::Backends) -> Backend {
        if Backend::Dx12.built_in(backends) {
            Backend::Dx12
        } else {
            Backend::Auto
        }
    }
}

/// The reserved name of the chosen API's software adapter, whatever the platform calls it
/// (WARP, lavapipe), as `engine.adapter`, `--adapter` and `--conf engine.adapter` take it
/// (decision 82): stored so, a driver or Mesa update that renames it never breaks the
/// choice.
pub const CPU: &str = "cpu";

/// Which adapter the engine opens (decision 43): wgpu's choice, or one by its name, as a
/// flag or `--conf engine.adapter` asks for one run or a setting keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AdapterChoice {
    /// wgpu's: the high-performance adapter, or the one `WGPU_POWER_PREF` prefers.
    #[default]
    Any,
    /// The adapter this text names ([`matching`]): the one of exactly this name, else the
    /// first whose name contains it, ignoring case, or [`CPU`], the software adapter; as a
    /// binary's own flag (`--adapter`) or `--conf engine.adapter=NAME` asks for one run:
    /// one that names none is an error, [`GpuError::AdapterNotFound`], since what was
    /// typed for this run is never ignored.
    Named(String),
    /// The same, as the `engine.adapter` setting keeps it, which may outlive the GPU it
    /// names, after a GPU is removed or the folder moves to another machine: one that
    /// names none is warned of and wgpu's choice taken, as a software adapter is a
    /// fallback and not an error (decision 7), so a settings file never stops the engine.
    Preferred(String),
}

/// An open GPU device with its queue. A clone shares them.
#[derive(Debug, Clone)]
pub struct GpuContext {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Held round each of the engine's submissions ([`GpuContext::submit`]); a client
    /// that shares the device holds it while it may reconfigure a window's surface.
    pub gate: SubmitGate,
    /// Why the device is lost, once it is (decision 145).
    lost: Lost,
}

/// Why a device was lost, set once by the driver's report and shared by every clone of
/// its [`GpuContext`].
#[derive(Debug, Clone, Default)]
struct Lost(Arc<OnceLock<String>>);

impl GpuContext {
    /// A context over a device a client opened, the window's, which the engine shares
    /// (decision 17): it takes the device's report of its loss, so a lost device ends
    /// the engine's work in an error ([`Self::lost`]), never in wgpu's panic.
    pub fn shared(
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        gate: SubmitGate,
    ) -> Self {
        let lost = Lost::default();
        let told = lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            // On one line: the driver's message runs over several.
            let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
            let why = format!("{reason:?}: {message}");
            tracing::error!(target: "gpu", "the GPU device is lost, {why}");
            let _ = told.0.set(why);
        });
        Self {
            adapter,
            device,
            queue,
            gate,
            lost,
        }
    }

    /// Why the device was lost, once the driver has said so: a reset of the GPU, the
    /// card gone, the driver ended or the device destroyed. Nothing more can be drawn
    /// or computed on it; the edit, which no GPU holds, is saved as ever.
    pub fn lost(&self) -> Option<&str> {
        self.lost.0.get().map(String::as_str)
    }

    /// Polls the device, as `Device::poll` does, but a lost device is an error, where
    /// wgpu panics.
    pub fn poll(&self, poll: wgpu::PollType) -> Result<wgpu::PollStatus, ComputeError> {
        if let Some(reason) = self.lost() {
            return Err(ComputeError::DeviceLost(reason.to_owned()));
        }
        // The poll that finds the device lost panics after the driver's report has set the
        // loss, or, for a device idle when it was destroyed, returns once the report is
        // in: either is the loss, any other panic goes on.
        match catch_unwind(AssertUnwindSafe(|| self.device.poll(poll))) {
            Ok(polled) => match self.lost() {
                Some(reason) => Err(ComputeError::DeviceLost(reason.to_owned())),
                None => Ok(polled?),
            },
            Err(panic) => match self.lost() {
                Some(reason) => Err(ComputeError::DeviceLost(reason.to_owned())),
                None => resume_unwind(panic),
            },
        }
    }

    /// Submits `buffers` to the queue, holding the [`SubmitGate`]. Every submission of
    /// the engine's goes through here.
    ///
    /// Under `-d perf` it times its wait for the gate, counted in this thread's
    /// [`Submissions`] and logged where it passes [`GATE_WAIT_LOGGED`] (decision 112's
    /// measurement); with `perf` off it times nothing.
    pub fn submit<I: IntoIterator<Item = wgpu::CommandBuffer>>(
        &self,
        buffers: I,
    ) -> wgpu::SubmissionIndex {
        let asked = tracing::enabled!(target: "perf", tracing::Level::DEBUG).then(Instant::now);
        let held = self.gate.hold();
        let waited = asked.map(|asked| asked.elapsed());
        let index = self.queue.submit(buffers);
        drop(held);
        if let Some(waited) = waited {
            Submissions::count(waited);
            if waited > GATE_WAIT_LOGGED {
                let ms = waited.as_secs_f64() * 1e3;
                tracing::debug!(target: "perf", "submit waited {ms:.1} ms for the gate");
            }
        }
        index
    }
}

/// The wait for the submit gate a submission logs past, under `-d perf`.
pub const GATE_WAIT_LOGGED: Duration = Duration::from_micros(500);

thread_local! {
    /// This thread's submissions through [`GpuContext::submit`] while `-d perf` is on.
    static SUBMITTED: Cell<Submissions> = const { Cell::new(Submissions::NONE) };
}

/// A thread's submissions through [`GpuContext::submit`] under `-d perf`, and their summed
/// wait for the submit gate: so far ([`Submissions::so_far`]), or between two such counts
/// ([`Submissions::since`]), as a live frame's line gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Submissions {
    pub count: u32,
    pub waited: Duration,
}

impl Submissions {
    const NONE: Submissions = Submissions {
        count: 0,
        waited: Duration::ZERO,
    };

    /// This thread's, so far.
    pub fn so_far() -> Self {
        SUBMITTED.get()
    }

    /// Those after `earlier`, a count of this thread's before them.
    pub fn since(self, earlier: Self) -> Self {
        Submissions {
            count: self.count.saturating_sub(earlier.count),
            waited: self.waited.saturating_sub(earlier.waited),
        }
    }

    /// One more submission of this thread's, that waited `waited` for the gate.
    fn count(waited: Duration) {
        let so_far = SUBMITTED.get();
        SUBMITTED.set(Submissions {
            count: so_far.count.saturating_add(1),
            waited: so_far.waited.saturating_add(waited),
        });
    }
}

/// Keeps the engine's submissions from overlapping a reconfigure of a window's surface
/// on the same device. wgpu-core 30.0.1 configures a surface only once the device's
/// queue is empty, and fails, a failure wgpu's default error handler turns into a panic,
/// when another thread submitted while it waited. A window's
/// toolkit reconfigures its surface on the UI thread whenever the window resizes, so a
/// client that shares its device with the engine holds the gate while its toolkit runs,
/// and the engine holds it round each submission. The thread holding it may hold it
/// again, as a toolkit's callbacks may nest. Other threads take turns in the order they
/// asked, so a toolkit calling back with no pause between its callbacks keeps a waiting
/// submission out for the callback under way at most, never for all that follow it.
#[derive(Debug, Clone, Default)]
pub struct SubmitGate(std::sync::Arc<Gate>);

#[derive(Debug, Default)]
struct Gate {
    holder: std::sync::Mutex<Holder>,
    free: std::sync::Condvar,
}

/// Who holds the gate, and how many times over; and the turns: the next to hand out,
/// and the one the gate is for once free.
#[derive(Debug, Default)]
struct Holder {
    thread: Option<std::thread::ThreadId>,
    depth: usize,
    next: u64,
    serving: u64,
}

impl Gate {
    fn lock(&self) -> std::sync::MutexGuard<'_, Holder> {
        self.holder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes a turn and waits for it, then holds the gate for this thread, `depth` times
    /// over.
    fn enter(&self, depth: usize) {
        let mut holder = self.lock();
        let turn = holder.next;
        holder.next += 1;
        while holder.serving != turn {
            holder = self
                .free
                .wait(holder)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        holder.thread = Some(std::thread::current().id());
        holder.depth = depth;
    }

    /// Frees the gate for the next turn.
    fn leave(&self, holder: &mut Holder) {
        holder.thread = None;
        holder.depth = 0;
        holder.serving += 1;
        self.free.notify_all();
    }
}

impl SubmitGate {
    /// Holds the gate until what this returns is dropped: at once if this thread holds it
    /// already, else after the turns of every thread that asked before this one.
    pub fn hold(&self) -> Held<'_> {
        let gate = &self.0;
        let mut holder = gate.lock();
        if holder.thread == Some(std::thread::current().id()) {
            holder.depth += 1;
        } else {
            drop(holder);
            gate.enter(1);
        }
        Held(gate, std::marker::PhantomData)
    }

    /// How many turns the gate has handed out, for a test counting submissions.
    #[cfg(test)]
    pub(crate) fn turns(&self) -> u64 {
        self.0.lock().next
    }

    /// Runs `f` with the gate free, if this thread holds it, then holds it again as
    /// often as before, also when `f` panics: for waiting on a thread that submits, such
    /// as the engine's when its session ends, from inside a toolkit's callback that holds
    /// the gate.
    pub fn released<R>(&self, f: impl FnOnce() -> R) -> R {
        /// Holds the gate again, `.1` times over, when dropped.
        struct Again<'a>(&'a Gate, usize);
        impl Drop for Again<'_> {
            fn drop(&mut self) {
                self.0.enter(self.1);
            }
        }

        let gate = &self.0;
        let mut holder = gate.lock();
        if holder.thread != Some(std::thread::current().id()) {
            drop(holder);
            return f();
        }
        let again = Again(gate, holder.depth);
        gate.leave(&mut holder);
        drop(holder);
        let result = f();
        drop(again);
        result
    }
}

/// The [`SubmitGate`], held until this is dropped; it never leaves the thread holding it.
#[must_use = "the gate is free again once this is dropped"]
pub struct Held<'a>(&'a Gate, std::marker::PhantomData<*const ()>);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut holder = self.0.lock();
        holder.depth -= 1;
        if holder.depth == 0 {
            self.0.leave(&mut holder);
        }
    }
}

#[derive(Debug, Error)]
pub enum GpuError {
    #[error("no usable GPU adapter")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    #[error("{}", not_found(.0))]
    AdapterNotFound(String),
    #[error("the graphics API {} is not built for {}", .0.name(), system())]
    BackendNotBuilt(Backend),
    #[error("GPU adapter {0:?} cannot draw to the window")]
    CannotDraw(String),
    #[error(
        "{}",
        if *window { "no GPU adapter can draw to the window" } else { "no usable GPU adapter" }
    )]
    NoneUsable { window: bool },
    #[error("could not open the GPU device")]
    RequestDevice(#[from] wgpu::RequestDeviceError),
}

/// The instance every Apertrust process creates, the app's included, from the same
/// `options` as its engine, so a window and the engine always load the same backends: the
/// backend `options` chooses, by default wgpu's primary backends, Direct3D 12 and Vulkan on
/// Windows, Vulkan on Linux, Metal on macOS, never GL, which the engine never chooses and a
/// broken OpenGL driver can crash in as adapters are listed (decision 82); with FXC as
/// Direct3D 12's shader compiler (decision 10). wgpu's default would use DXC wherever it
/// finds a `dxcompiler.dll`, a compiler CI never runs. wgpu's environment variables still
/// choose others, before the options, for experiments: `WGPU_BACKEND` (GL among them) and
/// `WGPU_DX12_COMPILER`.
///
/// The tests' instances, the engine's own and its clients' through `testing`, leave out
/// wgpu's debug labels, which a debug build names every object with: Vulkan's loader
/// crashed naming an object for one test while another listed a new instance's adapters.
pub fn instance_descriptor(options: &GpuOptions) -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    descriptor.backends = loaded(wgpu::Backends::from_env(), options.backend);
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc.with_env();
    #[cfg(feature = "testing")]
    descriptor.flags.remove(wgpu::InstanceFlags::DEBUG);
    descriptor
}

/// The backends an instance loads: `WGPU_BACKEND`'s, `asked`, where it is set, else
/// `backend`'s.
fn loaded(asked: Option<wgpu::Backends>, backend: Backend) -> wgpu::Backends {
    asked.unwrap_or(backend.backends())
}

/// Creates a wgpu instance from [`instance_descriptor`].
pub fn instance(options: &GpuOptions) -> wgpu::Instance {
    wgpu::Instance::new(instance_descriptor(options))
}

/// Whether an instance for `options` can find an adapter on the backend they choose: an
/// error where they choose one this build lacks, unless `WGPU_BACKEND` chooses in their
/// place. The app checks it before its window opens; [`GpuContext::new`] checks it too.
pub fn check_backend(options: &GpuOptions) -> Result<(), GpuError> {
    usable(wgpu::Backends::from_env(), options.backend)
}

/// Whether an instance that loads `backend` alone lists any adapter on this machine:
/// Vulkan finds none without a Vulkan driver, as in a virtual machine, over Remote
/// Desktop or on an old GPU, where Direct3D 12 still has WARP. Creates an instance for it,
/// so it is asked only of a backend the settings file names, and only where
/// `WGPU_BACKEND`, which the instance would load in its place, is not set.
pub fn finds_adapter(backend: Backend) -> bool {
    !listed(backend).is_empty()
}

/// [`check_backend`], with `WGPU_BACKEND`'s backends `asked`.
fn usable(asked: Option<wgpu::Backends>, backend: Backend) -> Result<(), GpuError> {
    if asked.is_none() && !backend.built() {
        return Err(GpuError::BackendNotBuilt(backend));
    }
    Ok(())
}

/// Lists every adapter the instance can see, software ones included.
pub async fn adapters(instance: &wgpu::Instance) -> Vec<wgpu::Adapter> {
    instance.enumerate_adapters(wgpu::Backends::all()).await
}

/// Every adapter an instance that loads `backend` lists, software ones included, in
/// wgpu's order, as Settings' list of graphics cards takes them from a helper process
/// (decision 82). `WGPU_BACKEND`, where set, chooses the backends in its place, as for the
/// engine's own instance. The tests list them under the lock [`GpuContext::new`] takes.
pub fn listed(backend: Backend) -> Vec<wgpu::AdapterInfo> {
    #[cfg(feature = "testing")]
    let _listing = apertrust_base::testing::gpu_lock();
    let options = GpuOptions {
        backend,
        ..GpuOptions::default()
    };
    let all = pollster::block_on(adapters(&instance(&options)));
    all.iter().map(wgpu::Adapter::get_info).collect()
}

/// Which of `adapters`, each by its name and kind, the text `name` opens (decision 82):
/// [`CPU`], whatever its case, the first software one; else the one whose name is `name`,
/// ignoring case, else, for a name typed by hand, the first whose name contains it, so
/// that "RTX 4090" never opens an "RTX 4090 D" listed before it.
pub fn matching(adapters: &[(&str, wgpu::DeviceType)], name: &str) -> Option<usize> {
    if name.eq_ignore_ascii_case(CPU) {
        return adapters
            .iter()
            .position(|(_, kind)| *kind == wgpu::DeviceType::Cpu);
    }
    let wanted = name.to_lowercase();
    let exact = adapters
        .iter()
        .position(|(other, _)| other.to_lowercase() == wanted);
    exact.or_else(|| {
        adapters
            .iter()
            .position(|(other, _)| other.to_lowercase().contains(&wanted))
    })
}

/// The adapter of `adapters` that `name` opens ([`matching`]).
fn named<'a>(adapters: &'a [wgpu::Adapter], name: &str) -> Option<&'a wgpu::Adapter> {
    let infos: Vec<wgpu::AdapterInfo> = adapters.iter().map(wgpu::Adapter::get_info).collect();
    let listed: Vec<(&str, wgpu::DeviceType)> = infos
        .iter()
        .map(|info| (info.name.as_str(), info.device_type))
        .collect();
    matching(&listed, name).map(|at| &adapters[at])
}

/// What [`GpuError::AdapterNotFound`] says of `name`.
fn not_found(name: &str) -> String {
    if name.eq_ignore_ascii_case(CPU) {
        "no software GPU adapter (cpu) with this graphics API".to_owned()
    } else {
        format!("no GPU adapter name contains {name:?}")
    }
}

/// Warns that the `engine.adapter` setting names no adapter.
fn preferred_missing(name: &str) {
    tracing::warn!(target: "gpu", "engine.adapter {name:?} names no adapter: wgpu's choice used");
}

/// The adapter `choice` asks for among `adapters`, for a client that creates the engine's
/// device itself from the adapters its toolkit lists, as the app's window does: only those
/// that can draw to `surface`, where there is one. [`AdapterChoice::Any`], and a
/// [`AdapterChoice::Preferred`] that names none, take wgpu's choice, in the order wgpu's
/// `request_adapter` sorts them by their kind for the power preference `WGPU_POWER_PREF`
/// sets, high performance by default.
pub fn choose_adapter(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
    choice: &AdapterChoice,
) -> Result<wgpu::Adapter, GpuError> {
    choose(adapters, surface, choice, power_preference())
}

/// The power preference wgpu's choice is made for: `WGPU_POWER_PREF`'s, else high
/// performance.
pub fn power_preference() -> wgpu::PowerPreference {
    wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance)
}

/// Which of the adapters of `kinds`, in wgpu's order, wgpu's choice takes for
/// `preference`: the first of the best kind, as [`rank`] orders them.
pub fn automatic(kinds: &[wgpu::DeviceType], preference: wgpu::PowerPreference) -> Option<usize> {
    (0..kinds.len()).min_by_key(|at| rank(kinds[*at], preference))
}

/// [`choose_adapter`] for `preference`.
fn choose(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
    choice: &AdapterChoice,
    preference: wgpu::PowerPreference,
) -> Result<wgpu::Adapter, GpuError> {
    let draws = |adapter: &wgpu::Adapter| surface.is_none_or(|s| adapter.is_surface_supported(s));
    let usable: Vec<wgpu::Adapter> = adapters.iter().filter(|a| draws(a)).cloned().collect();
    match choice {
        AdapterChoice::Any => {}
        AdapterChoice::Named(name) => match (named(&usable, name), named(adapters, name)) {
            (Some(adapter), _) => return Ok(adapter.clone()),
            (None, Some(adapter)) => return Err(GpuError::CannotDraw(adapter.get_info().name)),
            (None, None) => return Err(GpuError::AdapterNotFound(name.clone())),
        },
        AdapterChoice::Preferred(name) => match (named(&usable, name), named(adapters, name)) {
            (Some(adapter), _) => return Ok(adapter.clone()),
            (None, Some(adapter)) => tracing::warn!(
                target: "gpu",
                "engine.adapter {name:?}: {} cannot draw to the window, wgpu's choice used",
                adapter.get_info().name
            ),
            (None, None) => preferred_missing(name),
        },
    }
    // The first of the best kind, as wgpu's stable sort leaves it.
    let kinds: Vec<wgpu::DeviceType> = usable.iter().map(|a| a.get_info().device_type).collect();
    let best = automatic(&kinds, preference).map(|at| usable[at].clone());
    best.ok_or(GpuError::NoneUsable {
        window: surface.is_some(),
    })
}

/// Where wgpu-core 30's `request_adapter` sorts an adapter of `device_type` for
/// `preference`, the lowest first: for high performance a discrete GPU, then an integrated
/// one, then any other, a virtual one and a software one; for low power an integrated GPU
/// before a discrete one; for none, every adapter as listed. Settings lists the graphics
/// cards in this order (decision 82).
pub fn rank(device_type: wgpu::DeviceType, preference: wgpu::PowerPreference) -> u8 {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};
    let low_power = preference == wgpu::PowerPreference::LowPower;
    match device_type {
        _ if preference == wgpu::PowerPreference::None => 0,
        DiscreteGpu if low_power => 2,
        IntegratedGpu if low_power => 1,
        DiscreteGpu => 1,
        IntegratedGpu => 2,
        Other => 3,
        VirtualGpu => 4,
        Cpu => 5,
    }
}

/// The device the engine needs from an adapter, for whoever creates it: the engine
/// itself, or a UI that shares its device with the engine.
pub fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    device_descriptor_with(adapter, &GpuOptions::default())
}

/// [`device_descriptor`], with the limits `options` lower.
pub fn device_descriptor_with(
    adapter: &wgpu::Adapter,
    options: &GpuOptions,
) -> wgpu::DeviceDescriptor<'static> {
    // Full-resolution images need the adapter's own limits rather than the WebGPU
    // defaults: a 60 MP RGBA float32 buffer is about 960 MB.
    let mut limits = adapter.limits();
    if let Some(bytes) = options.max_storage_binding {
        limits.max_storage_buffer_binding_size = limits.max_storage_buffer_binding_size.min(bytes);
    }
    if let Some(alignment) = options.storage_offset_alignment {
        limits.min_storage_buffer_offset_alignment = limits
            .min_storage_buffer_offset_alignment
            .max(alignment.clamp(4, 256).next_power_of_two());
    }
    wgpu::DeviceDescriptor {
        label: Some("apertrust"),
        // GPU timestamps for timing passes, where the adapter has them.
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits: limits,
        ..Default::default()
    }
}

/// The backends this build of wgpu can use, and those it was built without, for the
/// startup banner: `Metal (Vulkan, DX12, GL not built for macOS)`.
pub fn backends() -> String {
    let built = wgpu::Instance::enabled_backend_features();
    let all = [
        (wgpu::Backends::VULKAN, "Vulkan"),
        (wgpu::Backends::METAL, "Metal"),
        (wgpu::Backends::DX12, "DX12"),
        (wgpu::Backends::GL, "GL"),
    ];
    let names = |with: bool| -> Vec<&str> {
        all.iter()
            .filter(|(backend, _)| built.contains(*backend) == with)
            .map(|(_, name)| *name)
            .collect()
    };
    let (with, without) = (names(true), names(false));
    let with = if with.is_empty() {
        "none".to_owned()
    } else {
        with.join(", ")
    };
    if without.is_empty() {
        return with;
    }
    format!("{with} ({} not built for {})", without.join(", "), system())
}

/// The platform this build is for, by its name.
fn system() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macOS",
        "linux" => "Linux",
        "windows" => "Windows",
        other => other,
    }
}

/// An adapter as the gpu domain names it: `Apple M4 (Metal, integrated)`.
fn adapter_name(info: &wgpu::AdapterInfo) -> String {
    let backend = match info.backend {
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Dx12 => "DX12",
        wgpu::Backend::Gl => "GL",
        wgpu::Backend::BrowserWebGpu => "WebGPU",
        wgpu::Backend::Noop => "no backend",
    };
    let kind = match info.device_type {
        wgpu::DeviceType::IntegratedGpu => "integrated",
        wgpu::DeviceType::DiscreteGpu => "discrete",
        wgpu::DeviceType::VirtualGpu => "virtual",
        wgpu::DeviceType::Cpu => "software",
        wgpu::DeviceType::Other => "other",
    };
    format!("{} ({backend}, {kind})", info.name)
}

/// Logs the adapters there are, `chosen` marked, with its driver and limits (the gpu
/// domain), as darktable's `-d opencl` lists its devices; `all` may be empty, as when
/// the domain is off. Warns when `chosen` is a software adapter: everything still works
/// there, only slower (decision 7).
pub fn log_adapters(all: &[wgpu::Adapter], chosen: &wgpu::Adapter) {
    let info = chosen.get_info();
    let mut listed = false;
    for adapter in all {
        let other = adapter.get_info();
        if other == info {
            listed = true;
            tracing::debug!(target: "gpu", "adapter: {}  <- chosen", adapter_name(&other));
        } else {
            tracing::debug!(target: "gpu", "adapter: {}", adapter_name(&other));
        }
    }
    if !listed {
        tracing::debug!(target: "gpu", "adapter: {}  <- chosen", adapter_name(&info));
    }
    let driver = format!("{} {}", info.driver, info.driver_info);
    if !driver.trim().is_empty() {
        tracing::debug!(target: "gpu", "driver: {}", driver.trim());
    }
    let limits = chosen.limits();
    let timestamps = chosen.features().contains(wgpu::Features::TIMESTAMP_QUERY);
    tracing::debug!(
        target: "gpu",
        "limits: buffer {} MiB, binding {} MiB, timestamps: {}",
        limits.max_buffer_size >> 20,
        limits.max_storage_buffer_binding_size >> 20,
        if timestamps { "yes" } else { "no" }
    );
    if info.device_type == wgpu::DeviceType::Cpu {
        tracing::warn!(target: "gpu", "software adapter: {}, rendering is slow", info.name);
    }
}

impl GpuContext {
    #[cfg_attr(
        feature = "testing",
        expect(
            clippy::await_holding_lock,
            reason = "the tests block on it, one context made at a time"
        )
    )]
    pub async fn new(options: &GpuOptions) -> Result<Self, GpuError> {
        // The tests', the engine's own and its clients', make their contexts one at a time,
        // under the one lock the design system's harness takes too: Vulkan's loader crashed
        // where two threads made instances together.
        #[cfg(feature = "testing")]
        let _making = apertrust_base::testing::gpu_lock();
        check_backend(options)?;
        let instance = instance(options);
        // Every adapter, to look one up by name or to list them under `-d gpu`.
        let all = if options.adapter != AdapterChoice::Any
            || tracing::enabled!(target: "gpu", tracing::Level::DEBUG)
        {
            adapters(&instance).await
        } else {
            Vec::new()
        };
        let found = match &options.adapter {
            AdapterChoice::Any => None,
            AdapterChoice::Named(name) => {
                let adapter = named(&all, name).cloned();
                Some(adapter.ok_or_else(|| GpuError::AdapterNotFound(name.clone()))?)
            }
            AdapterChoice::Preferred(name) => {
                let adapter = named(&all, name).cloned();
                if adapter.is_none() {
                    preferred_missing(name);
                }
                adapter
            }
        };
        let adapter = match found {
            Some(adapter) => adapter,
            None => {
                instance
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: power_preference(),
                        ..Default::default()
                    })
                    .await?
            }
        };

        log_adapters(&all, &adapter);
        let descriptor = device_descriptor_with(&adapter, options);
        let (device, queue) = adapter.request_device(&descriptor).await?;
        let (limits, own) = (device.limits(), adapter.limits());
        if limits.max_storage_buffer_binding_size < own.max_storage_buffer_binding_size
            || limits.min_storage_buffer_offset_alignment > own.min_storage_buffer_offset_alignment
        {
            tracing::debug!(
                target: "gpu",
                "limits as asked: binding {:.1} MiB, offsets aligned to {} B",
                limits.max_storage_buffer_binding_size as f64 / (1 << 20) as f64,
                limits.min_storage_buffer_offset_alignment
            );
        }

        Ok(Self::shared(adapter, device, queue, SubmitGate::default()))
    }
}

#[cfg(test)]
mod tests;
