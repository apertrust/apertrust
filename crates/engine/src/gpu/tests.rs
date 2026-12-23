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

use apertrust_base::settings::Platform;

use super::*;

/// wgpu's default features build what each platform has (wgpu's `build.rs`).
#[test]
fn the_banner_names_the_backends_built_and_those_not() {
    let expected = match Platform::THIS {
        Platform::Mac => "Metal (Vulkan, DX12, GL not built for macOS)",
        Platform::Linux => "Vulkan, GL (Metal, DX12 not built for Linux)",
        Platform::Windows => "Vulkan, DX12, GL (Metal not built for Windows)",
        Platform::Android => return,
    };
    assert_eq!(backends(), expected);
}

#[test]
fn the_submit_gate_keeps_other_threads_out_while_it_is_held() {
    use std::sync::mpsc;
    use std::time::Duration;

    let gate = SubmitGate::default();
    let held = gate.hold();
    // The holding thread may hold it again, as a toolkit's nested callbacks do.
    drop(gate.hold());
    let (entered, inside) = mpsc::channel();
    let other = {
        let gate = gate.clone();
        std::thread::spawn(move || {
            let _held = gate.hold();
            entered.send(()).expect("the test waits");
        })
    };
    // The other thread waits while the gate is held, and enters once it is free.
    assert!(inside.recv_timeout(Duration::from_millis(100)).is_err());
    drop(held);
    inside
        .recv_timeout(Duration::from_secs(5))
        .expect("the other thread enters once the gate is free");
    other.join().expect("the other thread ends");
}

#[test]
fn a_thread_holding_the_gate_can_wait_for_one_that_submits() {
    let gate = SubmitGate::default();
    let held = gate.hold();
    let submitter = {
        let gate = gate.clone();
        std::thread::spawn(move || drop(gate.hold()))
    };
    // Joined with the gate held, this would never end.
    gate.released(|| submitter.join().expect("the submitter ends"));
    // Held again afterwards: another thread waits until it is dropped.
    let (entered, inside) = std::sync::mpsc::channel();
    let other = {
        let gate = gate.clone();
        std::thread::spawn(move || {
            let _held = gate.hold();
            entered.send(()).expect("the test waits");
        })
    };
    let wait = std::time::Duration::from_millis(100);
    assert!(inside.recv_timeout(wait).is_err());
    drop(held);
    inside
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the other thread enters once the gate is free");
    other.join().expect("the other thread ends");
}

#[test]
fn the_gate_is_held_again_after_a_panic_while_it_was_released() {
    let gate = SubmitGate::default();
    let held = gate.hold();
    let nested = gate.hold();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        gate.released(|| panic!("while released"))
    }));
    assert!(panicked.is_err());
    // Held again, twice over: another thread waits until both are dropped.
    let (entered, inside) = std::sync::mpsc::channel();
    let other = {
        let gate = gate.clone();
        std::thread::spawn(move || {
            let _held = gate.hold();
            entered.send(()).expect("the test waits");
        })
    };
    let wait = std::time::Duration::from_millis(100);
    drop(nested);
    assert!(inside.recv_timeout(wait).is_err());
    drop(held);
    inside
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the other thread enters once the gate is free");
    other.join().expect("the other thread ends");
}

#[test]
fn submissions_are_counted_for_their_own_thread_and_since_an_earlier_count() {
    std::thread::spawn(|| {
        assert_eq!(Submissions::so_far(), Submissions::NONE);
        Submissions::count(Duration::from_millis(3));
        let before = Submissions::so_far();
        Submissions::count(Duration::from_millis(2));
        Submissions::count(Duration::from_millis(5));
        // Another thread's count is its own.
        std::thread::spawn(|| Submissions::count(Duration::from_secs(1)))
            .join()
            .expect("the other thread ends");
        let after = Submissions::so_far();
        assert_eq!(after.count, 3);
        assert_eq!(
            after.since(before),
            Submissions {
                count: 2,
                waited: Duration::from_millis(7),
            }
        );
    })
    .join()
    .expect("the counting thread ends");
}

impl SubmitGate {
    /// How many turns at the gate are asked for and not over, the holder's included,
    /// for a test that waits for them or for something else.
    pub(crate) fn asked(&self) -> u64 {
        let holder = self.0.lock();
        holder.next - holder.serving
    }

    /// Returns once `turns` turns at the gate are asked for and not over, the holder's
    /// included: how a test knows that a thread it set going waits at the gate,
    /// without timing it. Fails after a minute rather than hang. For the gate's tests
    /// and the session's.
    pub(crate) fn until_asked(&self, turns: u64) {
        use std::time::{Duration, Instant};

        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let asked = self.asked();
            if asked >= turns {
                assert_eq!(asked, turns, "turns asked at the gate");
                return;
            }
            assert!(
                Instant::now() < deadline,
                "turns asked at the gate after a minute: {asked}, not {turns}"
            );
            std::thread::sleep(Duration::from_micros(100));
        }
    }
}

/// A toolkit may call back with no pause between callbacks, as it does while a window
/// resizes; a thread waiting to submit gets the next turn all the same. The test's
/// thread is the toolkit, and each round a new thread asks while it holds the gate.
#[test]
fn a_waiting_thread_enters_after_the_hold_under_way_however_soon_it_is_held_again() {
    use std::sync::{Arc, Mutex};

    /// What the threads did, in the order they did it.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Step {
        /// The toolkit holds the gate, for the nth time.
        Holds(usize),
        /// The toolkit is about to free the gate it holds for the nth time.
        Frees(usize),
        /// The thread asking in the nth round holds the gate.
        Enters(usize),
    }

    let gate = SubmitGate::default();
    let steps = Arc::new(Mutex::new(Vec::new()));
    let step = |step| steps.lock().expect("no step panics").push(step);
    let mut held = gate.hold();
    step(Step::Holds(0));
    let mut expected = vec![Step::Holds(0)];
    for round in 0..20 {
        let waiting = {
            let (gate, steps) = (gate.clone(), steps.clone());
            std::thread::spawn(move || {
                let _held = gate.hold();
                steps
                    .lock()
                    .expect("no step panics")
                    .push(Step::Enters(round));
            })
        };
        // The toolkit's turn and the waiting thread's.
        gate.until_asked(2);
        step(Step::Frees(round));
        drop(held);
        held = gate.hold();
        step(Step::Holds(round + 1));
        // The waiting thread entered before the toolkit held the gate again.
        expected.extend([
            Step::Frees(round),
            Step::Enters(round),
            Step::Holds(round + 1),
        ]);
        let seen = steps.lock().expect("no step panics").clone();
        assert_eq!(seen, expected);
        waiting.join().expect("the waiting thread ends");
    }
    drop(held);
}

/// The adapter a window takes where no setting names one that is there is the one
/// wgpu's own `request_adapter` gives, for every power preference, on this machine's
/// adapters.
#[test]
fn a_window_takes_the_adapter_wgpu_would() {
    use wgpu::PowerPreference;
    let _gpu = apertrust_base::testing::gpu_lock();
    let instance = instance(&GpuOptions::default());
    let all = pollster::block_on(adapters(&instance));
    for preference in [
        PowerPreference::HighPerformance,
        PowerPreference::LowPower,
        PowerPreference::None,
    ] {
        let options = wgpu::RequestAdapterOptions {
            power_preference: preference,
            ..Default::default()
        };
        let wgpu = pollster::block_on(instance.request_adapter(&options));
        let wgpu = wgpu.expect("a GPU adapter, hardware or software");
        let ours = choose(&all, None, &AdapterChoice::Any, preference).expect("one");
        assert_eq!(ours.get_info(), wgpu.get_info(), "{preference:?}");
    }
    let none = choose(&[], None, &AdapterChoice::Any, PowerPreference::None);
    let refused = none.expect_err("no adapter").to_string();
    assert_eq!(refused, "no usable GPU adapter");
}

/// `rank` copies wgpu-core 30's `get_order` (`src/instance.rs`), which a machine with
/// one kind of adapter cannot tell from another order: a newer wgpu-core must be read
/// again.
#[test]
fn wgpu_core_is_still_the_one_rank_was_read_from() {
    let lock = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let lock = std::fs::read_to_string(lock).expect("the workspace's Cargo.lock");
    let version = lock
        .split("[[package]]")
        .find(|package| package.contains("\nname = \"wgpu-core\"\n"))
        .and_then(|package| package.lines().find_map(|l| l.strip_prefix("version = ")))
        .expect("wgpu-core in Cargo.lock");
    assert!(
        version.starts_with("\"30."),
        "wgpu-core is {version}, no longer 30.x: re-check rank against get_order in \
         wgpu-core's src/instance.rs, then this test"
    );
}

/// The order a window takes adapters in where no setting names one that is there, as
/// wgpu-core 30's `request_adapter` sorts them, whatever the list's order.
#[test]
fn adapters_are_ranked_as_wgpu_ranks_them() {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};
    use wgpu::PowerPreference;
    let sorted = |preference| {
        let mut kinds = [Cpu, VirtualGpu, Other, IntegratedGpu, DiscreteGpu];
        kinds.sort_by_key(|kind| rank(*kind, preference));
        kinds
    };
    let fast = [DiscreteGpu, IntegratedGpu, Other, VirtualGpu, Cpu];
    assert_eq!(sorted(PowerPreference::HighPerformance), fast);
    let low = [IntegratedGpu, DiscreteGpu, Other, VirtualGpu, Cpu];
    assert_eq!(sorted(PowerPreference::LowPower), low);
    let listed = [Cpu, VirtualGpu, Other, IntegratedGpu, DiscreteGpu];
    assert_eq!(sorted(PowerPreference::None), listed);
}

/// A flag that names no adapter is an error; a setting that names none falls back to
/// wgpu's choice, with a warning (decision 43, as decision 7 has it), in the engine's
/// own device and in a window's.
#[test]
fn an_adapter_is_found_by_name_and_a_setting_that_names_none_falls_back() {
    let all = {
        let _gpu = apertrust_base::testing::gpu_lock();
        pollster::block_on(adapters(&instance(&GpuOptions::default())))
    };
    let first = all.first().expect("a GPU adapter, hardware or software");
    let info = first.get_info();
    // Its name in other case.
    let named = AdapterChoice::Named(info.name.to_uppercase());
    let found = choose_adapter(&all, None, &named).expect("found by its name");
    assert_eq!(found.get_info(), info);
    let none = "no adapter is called this";
    let refused = choose_adapter(&all, None, &AdapterChoice::Named(none.to_owned()));
    assert!(
        matches!(refused, Err(GpuError::AdapterNotFound(ref name)) if name == none),
        "{refused:?}"
    );
    let preferred = AdapterChoice::Preferred(none.to_owned());
    let fallback = choose_adapter(&all, None, &preferred).expect("wgpu's choice");
    let any = choose_adapter(&all, None, &AdapterChoice::Any).expect("wgpu's choice");
    assert_eq!(fallback.get_info(), any.get_info());

    let open = |adapter| {
        let options = GpuOptions {
            adapter,
            ..GpuOptions::default()
        };
        pollster::block_on(GpuContext::new(&options))
    };
    let refused = open(AdapterChoice::Named(none.to_owned()));
    assert!(
        matches!(refused, Err(GpuError::AdapterNotFound(_))),
        "{refused:?}"
    );
    let fallback = open(preferred).expect("wgpu's choice");
    let any = open(AdapterChoice::Any).expect("wgpu's choice");
    assert_eq!(fallback.adapter.get_info(), any.adapter.get_info());

    // `cpu` names this API's software adapter, where it has one, whatever its name.
    let software = all
        .iter()
        .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu);
    let cpu = AdapterChoice::Named(CPU.to_owned());
    match software {
        Some(software) => {
            let found = choose_adapter(&all, None, &cpu).expect("the software adapter");
            assert_eq!(found.get_info(), software.get_info());
        }
        None => {
            let refused = choose_adapter(&all, None, &cpu).expect_err("no software one");
            let said = "no software GPU adapter (cpu) with this graphics API";
            assert_eq!(refused.to_string(), said);
            let preferred = AdapterChoice::Preferred(CPU.to_owned());
            let fallback = choose_adapter(&all, None, &preferred).expect("wgpu's choice");
            assert_eq!(fallback.get_info(), any.adapter.get_info());
        }
    }
}

/// A stored name opens the adapter of exactly that name first, then, for one typed by
/// hand, the first whose name holds it, ignoring case; `cpu` the first software
/// adapter, whatever the platform calls it (decision 82).
#[test]
fn a_name_matches_exactly_first_then_by_what_it_holds_and_cpu_the_software_adapter() {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
    let listed = [
        ("NVIDIA GeForce RTX 4090 D", DiscreteGpu),
        ("NVIDIA GeForce RTX 4090", DiscreteGpu),
        ("AMD Radeon 780M Graphics", IntegratedGpu),
        ("Microsoft Basic Render Driver", Cpu),
        ("llvmpipe (LLVM 17.0.6, 256 bits)", Cpu),
    ];
    assert_eq!(matching(&listed, "NVIDIA GeForce RTX 4090"), Some(1));
    assert_eq!(matching(&listed, "nvidia geforce rtx 4090 d"), Some(0));
    // Typed by hand, as the text field kept it: the first that holds it.
    assert_eq!(matching(&listed, "RTX 4090"), Some(0));
    assert_eq!(matching(&listed, "radeon"), Some(2));
    assert_eq!(matching(&listed, "cpu"), Some(3));
    assert_eq!(matching(&listed, "CPU"), Some(3));
    assert_eq!(matching(&listed, "llvmpipe"), Some(4));
    assert_eq!(matching(&listed, "Apple M4"), None);
    assert_eq!(matching(&listed[..3], CPU), None);
    assert_eq!(matching(&[], "radeon"), None);
}

/// wgpu's choice is the first adapter of the best kind for the preference: a software
/// one only where there is nothing else.
#[test]
fn automatic_takes_the_first_of_the_best_kind() {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, VirtualGpu};
    use wgpu::PowerPreference::{HighPerformance, LowPower, None as Listed};
    let kinds = [Cpu, IntegratedGpu, DiscreteGpu, DiscreteGpu];
    assert_eq!(automatic(&kinds, HighPerformance), Some(2));
    assert_eq!(automatic(&kinds, LowPower), Some(1));
    assert_eq!(automatic(&kinds, Listed), Some(0));
    assert_eq!(automatic(&[Cpu, VirtualGpu], HighPerformance), Some(1));
    assert_eq!(automatic(&[Cpu], HighPerformance), Some(0));
    assert_eq!(automatic(&[], HighPerformance), None);
}

#[test]
fn the_primary_backends_load_never_gl_unless_the_environment_says_otherwise() {
    let backends = instance_descriptor(&GpuOptions::default()).backends;
    match wgpu::Backends::from_env() {
        Some(asked) => assert_eq!(backends, asked),
        None => {
            assert_eq!(backends, wgpu::Backends::PRIMARY);
            assert!(!backends.contains(wgpu::Backends::GL), "{backends:?}");
        }
    }
}

/// Each backend loads itself alone, Automatic wgpu's primary set; `WGPU_BACKEND`, where
/// set, comes before any of them (decision 82).
#[test]
fn the_backend_chosen_loads_alone_unless_wgpu_backend_is_set() {
    use wgpu::Backends;
    let each = [
        (Backend::Auto, Backends::PRIMARY),
        (Backend::Dx12, Backends::DX12),
        (Backend::Vulkan, Backends::VULKAN),
    ];
    for (backend, expected) in each {
        assert_eq!(loaded(None, backend), expected, "{backend:?}");
        assert_eq!(
            loaded(Some(Backends::GL), backend),
            Backends::GL,
            "{backend:?}"
        );
        if wgpu::Backends::from_env().is_none() {
            let options = GpuOptions {
                backend,
                ..GpuOptions::default()
            };
            assert_eq!(instance_descriptor(&options).backends, expected);
        }
    }
    // By id, as the setting, `--conf` and `--backend` take them: no Metal.
    for (backend, id) in Backend::OPTIONS {
        assert_eq!(Backend::from_id(id), Some(*backend));
        assert_eq!(backend.name(), *id);
    }
    assert_eq!(Backend::from_id("metal"), None);
    assert_eq!(Backend::from_id("gl"), None);
}

/// A backend this build lacks finds no adapter, so it is an error, unless
/// `WGPU_BACKEND` chooses in its place; Automatic is always there. Windows builds
/// every one.
#[test]
fn a_backend_this_build_lacks_is_refused_unless_wgpu_backend_chooses() {
    assert!(usable(None, Backend::Auto).is_ok());
    let windows = Platform::THIS == Platform::Windows;
    let built = windows || Platform::THIS == Platform::Linux;
    assert_eq!(Backend::Vulkan.built(), built);
    assert_eq!(Backend::Dx12.built(), windows);
    let Some(lacking) = [Backend::Dx12, Backend::Vulkan]
        .into_iter()
        .find(|backend| !backend.built())
    else {
        return;
    };
    let refused = usable(None, lacking).expect_err("not built");
    let system = system();
    let named = format!(
        "the graphics API {} is not built for {system}",
        lacking.name()
    );
    assert_eq!(refused.to_string(), named);
    assert!(usable(Some(wgpu::Backends::PRIMARY), lacking).is_ok());
}

/// After a start that did not finish (decision 82): on Windows, which builds Direct3D
/// 12 and Vulkan, the API that failed is left out and the other taken, and the CPU is
/// opened on Direct3D 12 alone, WARP's; on Linux Vulkan is the only API, and on macOS
/// Metal, so Automatic stays; Automatic itself leaves nothing out.
#[test]
fn a_start_after_one_that_did_not_finish_leaves_its_api_out() {
    let windows = wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL;
    assert_eq!(Backend::Vulkan.without_in(windows), Backend::Dx12);
    assert_eq!(Backend::Dx12.without_in(windows), Backend::Vulkan);
    assert_eq!(Backend::Auto.without_in(windows), Backend::Auto);
    assert_eq!(Backend::software_in(windows), Backend::Dx12);
    let linux = wgpu::Backends::VULKAN | wgpu::Backends::GL;
    assert_eq!(Backend::Vulkan.without_in(linux), Backend::Auto);
    assert_eq!(Backend::software_in(linux), Backend::Auto);
    let mac = wgpu::Backends::METAL;
    assert_eq!(Backend::Vulkan.without_in(mac), Backend::Auto);
    assert_eq!(Backend::software_in(mac), Backend::Auto);
    assert_eq!(
        Backend::software(),
        Backend::software_in(wgpu::Instance::enabled_backend_features())
    );
}

/// Automatic finds an adapter wherever the tests run, hardware or software; one this
/// build lacks finds none.
#[test]
fn automatic_finds_an_adapter_and_a_backend_not_built_none() {
    if wgpu::Backends::from_env().is_some() {
        return;
    }
    assert!(finds_adapter(Backend::Auto));
    for backend in [Backend::Dx12, Backend::Vulkan] {
        if !backend.built() {
            assert!(!finds_adapter(backend), "{backend:?}");
        }
    }
}

#[test]
fn direct3d_12_compiles_with_fxc_unless_the_environment_says_otherwise() {
    let compiler = instance_descriptor(&GpuOptions::default())
        .backend_options
        .dx12
        .shader_compiler;
    let expected = wgpu::Dx12Compiler::from_env().unwrap_or(wgpu::Dx12Compiler::Fxc);
    assert_eq!(format!("{compiler:?}"), format!("{expected:?}"));
    if std::env::var_os("WGPU_DX12_COMPILER").is_none() {
        assert!(matches!(compiler, wgpu::Dx12Compiler::Fxc), "{compiler:?}");
    }
}

/// What polls a lost device ends in an error, where wgpu's own `Device::poll` panics.
#[test]
fn polling_a_lost_device_is_an_error_and_never_a_panic() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    gpu.poll(wgpu::PollType::Poll).expect("a live device polls");
    assert!(gpu.lost().is_none());
    // wgpu reports a destroyed device lost, as it does the driver's loss, at the first
    // poll after, with the reason Destroyed: that poll, ours, is the error already, though
    // wgpu's returns Ok for a device idle then.
    gpu.device.destroy();
    assert!(matches!(
        gpu.poll(wgpu::PollType::Poll),
        Err(ComputeError::DeviceLost(_))
    ));
    assert!(gpu.lost().is_some());
    // And every poll after.
    assert!(matches!(
        gpu.poll(wgpu::PollType::Poll),
        Err(ComputeError::DeviceLost(_))
    ));
    // Waiting for work that will never finish returns, too.
    assert!(matches!(
        gpu.wait_for(&gpu.done()),
        Err(ComputeError::DeviceLost(_))
    ));
}
