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

use std::io;
use std::path::Path;

use apertrust_base::cache::UnusedAfter;
use apertrust_base::settings::{Applies, Overrides, Owner, Storage};

use super::*;

/// Settings held in a text, read and never written.
struct Text(&'static str);

impl Storage for Text {
    fn location(&self) -> String {
        "settings.toml".to_owned()
    }

    fn read(&self) -> io::Result<Option<String>> {
        Ok((!self.0.is_empty()).then(|| self.0.to_owned()))
    }

    fn write(&mut self, _: &str) -> io::Result<()> {
        unreachable!("a store that never writes")
    }

    fn set_aside(&mut self) -> io::Result<String> {
        unreachable!("a store that never writes")
    }
}

/// The options `file` and `flags` give.
fn read(file: &'static str, flags: Flags) -> Options {
    read_with(file, &[], flags)
}

/// The options `file`, `--conf`'s `conf` and `flags` give.
fn read_with(file: &'static str, conf: &[&str], flags: Flags) -> Options {
    let overrides = Overrides::read(conf, registry::ALL).expect("read");
    let store = Store::read_only(&Text(file), registry::ALL).with_overrides(&overrides);
    Options::read_with(&store, &flags, None, None, &|_| true)
}

fn flag(adapter: &str) -> Flags {
    Flags {
        adapter: Some(adapter.to_owned()),
        backend: None,
    }
}

#[test]
fn the_engine_s_settings_are_generated_from_the_schema() {
    let ids: Vec<&str> = registry::ALL.iter().map(|setting| setting.id()).collect();
    assert_eq!(
        ids,
        [
            "viewer.anticipate_move",
            "library.raw_thumbnails_from",
            "engine.adapter",
            "engine.backend",
            "engine.memory_budget",
            "processing.warp_interpolator",
            "engine.lower_slow_drags",
            "engine.move_geometry_drags",
            "engine.freeze_slow_drags",
            "engine.tone_mapper",
            "cache.limited",
            "cache.limit",
            "cache.unused_after"
        ]
    );
    assert_eq!(registry::CACHE_LIMIT.requires, Some(CACHE_LIMITED.id));
    assert_eq!(registry::CACHE_UNUSED_AFTER.default(), UnusedAfter::Days90);
    assert_eq!(ENGINE_ADAPTER.owner, Owner::Engine);
    assert_eq!(ENGINE_ADAPTER.default(), "");
    assert_eq!(ENGINE_ADAPTER.applies, Applies::AfterRestart);
    // Drawn on the desktops alone: Android has one graphics card (decision 122).
    use apertrust_base::settings::Platform;
    let desktops = [Platform::Windows, Platform::Mac, Platform::Linux];
    assert_eq!(ENGINE_ADAPTER.platforms, Some(&desktops[..]));
    assert_eq!(ENGINE_MEMORY_BUDGET.owner, Owner::Engine);
    assert_eq!(ENGINE_MEMORY_BUDGET.default(), 2048.0);
    assert_eq!(ENGINE_MEMORY_BUDGET.applies, Applies::AfterRestart);
    assert_eq!(ENGINE_MEMORY_BUDGET.range(), 256.0..=65536.0);
    assert_eq!(VIEWER_ANTICIPATE_MOVE.owner, Owner::Engine);
    assert_eq!(VIEWER_ANTICIPATE_MOVE.applies, Applies::AfterRestart);
    assert_eq!(VIEWER_ANTICIPATE_MOVE.range(), 1.0..=2.0);
}

/// The golden harness reads no settings: it takes the engine's own defaults, which are
/// what a person without a settings file gets, so its results depend on no folder.
#[test]
fn the_defaults_are_those_the_golden_harness_takes() {
    let options = Options::read_with(
        &Store::nowhere(registry::ALL),
        &Flags::default(),
        None,
        None,
        &|_| true,
    );
    assert_eq!(options.gpu.adapter, GpuOptions::default().adapter);
    assert_eq!(options.gpu.adapter, AdapterChoice::Any);
    // Measured from the GPU, where nothing gives it (decision 117).
    assert_eq!(options.budget, None);
    assert_eq!(options.anticipate_move, crate::view::ANTICIPATE_MOVE);
    assert_eq!(options.gpu.backend, GpuOptions::default().backend);
    assert_eq!(options.gpu.backend, Backend::Auto);
    assert_eq!(options.sources, [Source::Default; 3]);
}

#[test]
fn a_flag_comes_before_the_file_and_the_file_before_the_default() {
    let file = "version = 1\n[engine]\nadapter = \"Radeon\"\nmemory_budget = 4096\n";
    let from_file = read(file, Flags::default());
    assert_eq!(
        from_file.gpu.adapter,
        AdapterChoice::Preferred("Radeon".to_owned())
    );
    assert_eq!(from_file.budget, Some(4096 << 20));
    assert_eq!(from_file.sources[..2], [Source::File, Source::File]);

    let from_flag = read(file, flag("M4"));
    assert_eq!(from_flag.gpu.adapter, AdapterChoice::Named("M4".to_owned()));
    assert_eq!(from_flag.budget, Some(4096 << 20));
    assert_eq!(
        from_flag.sources[..2],
        [Source::Flag("--adapter"), Source::File]
    );

    // An empty flag takes wgpu's choice over the file's adapter.
    let emptied = read(file, flag(""));
    assert_eq!(emptied.gpu.adapter, AdapterChoice::Any);
    assert_eq!(emptied.sources[0], Source::Flag("--adapter"));

    let none = read("", Flags::default());
    assert_eq!(
        (none.gpu.adapter, none.budget, none.sources),
        (AdapterChoice::Any, None, [Source::Default; 3])
    );
    // An empty one in the file, and a budget out of range read as the nearer end, or
    // with decimals, rounded.
    let file = "version = 1\n[engine]\nadapter = \"\"\nmemory_budget = 100\n";
    let clamped = read(file, Flags::default());
    assert_eq!(
        (clamped.gpu.adapter, clamped.budget),
        (AdapterChoice::Any, Some(256 << 20))
    );
    let rounded = read(
        "version = 1\nengine.memory_budget = 3000.6\n",
        Flags::default(),
    );
    assert_eq!(rounded.budget, Some(3001 << 20));
}

/// A flag of its own, then `--conf`, then the file, then the default (decision 43).
#[test]
fn a_conf_comes_after_a_flag_and_before_the_file() {
    let file = "version = 1\n[engine]\nadapter = \"Radeon\"\nmemory_budget = 4096\n";
    let conf = ["engine.adapter=RTX", "engine.memory_budget=1024"];
    let from_conf = read_with(file, &conf, Flags::default());
    // Named for this run, so one that names no adapter is an error, as `--adapter`'s.
    assert_eq!(
        from_conf.gpu.adapter,
        AdapterChoice::Named("RTX".to_owned())
    );
    assert_eq!(from_conf.budget, Some(1024 << 20));
    assert_eq!(from_conf.sources[..2], [Source::Conf, Source::Conf]);
    assert_eq!(Source::Conf.to_string(), "--conf");

    let from_flag = read_with(file, &conf, flag("M4"));
    assert_eq!(from_flag.gpu.adapter, AdapterChoice::Named("M4".to_owned()));
    assert_eq!(
        from_flag.sources[..2],
        [Source::Flag("--adapter"), Source::Conf]
    );

    // `cpu`, the software adapter's reserved name, as any other (decision 82).
    let cpu = read_with(file, &["engine.adapter=cpu"], Flags::default());
    assert_eq!(cpu.gpu.adapter, AdapterChoice::Named(gpu::CPU.to_owned()));
    let cpu = read("version = 1\nengine.adapter = \"cpu\"\n", Flags::default());
    assert_eq!(cpu.gpu.adapter, AdapterChoice::Preferred("cpu".to_owned()));
    // Over the default too; an empty one takes wgpu's choice.
    let over_default = read_with("", &["engine.adapter="], Flags::default());
    assert_eq!(over_default.gpu.adapter, AdapterChoice::Any);
    assert_eq!(over_default.sources[..2], [Source::Conf, Source::Default]);
    // Out of range, the nearer end, as the file's.
    let clamped = read_with(file, &["engine.memory_budget=100"], Flags::default());
    assert_eq!(clamped.budget, Some(256 << 20));
    assert_eq!(clamped.sources[..2], [Source::File, Source::Conf]);
}

/// On the software adapter nothing is measured (decision 117): the budget is
/// `pipeline::BUDGET` with no ceiling, `engine.memory_budget` replaces it, still with
/// none, and the view takes both with `viewer.anticipate_move`. Skipped where there is no
/// software adapter, as on macOS.
#[test]
fn a_software_gpu_plans_within_the_fallback_and_a_given_budget_replaces_it() {
    let software = GpuOptions {
        adapter: AdapterChoice::Named(gpu::CPU.to_owned()),
        ..GpuOptions::default()
    };
    let Ok(gpu) = pollster::block_on(GpuContext::new(&software)) else {
        return;
    };
    let fallback = crate::memory::Memory {
        budget: crate::pipeline::BUDGET,
        ceiling: None,
        reread: None,
    };
    assert_eq!(crate::memory::measured(&gpu), fallback);
    let measured = read_with("", &["viewer.anticipate_move=1.5"], Flags::default());
    assert_eq!(measured.budget(&gpu), crate::pipeline::BUDGET);
    let view = measured.view(&gpu);
    assert_eq!(
        (view.budget, view.ceiling, view.anticipate_move),
        (crate::pipeline::BUDGET, None, 1.5)
    );
    let given = read_with("", &["engine.memory_budget=1024"], Flags::default());
    assert_eq!(given.budget(&gpu), 1024 << 20);
    let view = given.view(&gpu);
    assert_eq!((view.budget, view.ceiling), (1024 << 20, None));
}

/// `viewer.anticipate_move`, the zoomed view's margin (decision 99): `--conf` over the
/// file over the default, kept to one decimal, out of its range the nearer end.
#[test]
fn the_anticipate_setting_is_read_into_the_view_options() {
    let none = read("", Flags::default());
    assert_eq!(none.anticipate_move, 1.2);
    let file = "version = 1\n[viewer]\nanticipate_move = 1.5\n";
    assert_eq!(read(file, Flags::default()).anticipate_move, 1.5);
    let conf = read_with(file, &["viewer.anticipate_move=1.0"], Flags::default());
    assert_eq!(conf.anticipate_move, 1.0);
    let clamped = read_with("", &["viewer.anticipate_move=7"], Flags::default());
    assert_eq!(clamped.anticipate_move, 2.0);
    let rounded = read_with("", &["viewer.anticipate_move=1.34"], Flags::default());
    assert_eq!(rounded.anticipate_move, 1.3);
}

/// `processing.warp_interpolator` (decision 123): darktable's four by its names, `--conf`
/// over the file over bicubic, into the session's view options; one the file names that
/// is none of them is the default, as for any setting, and one `--conf` names is refused.
#[test]
fn the_warp_interpolator_is_read_into_the_view_options() {
    use WarpInterpolator::{Bicubic, Bilinear, Lanczos2, Lanczos3};
    let ids: Vec<&str> = PROCESSING_WARP_INTERPOLATOR.options();
    assert_eq!(ids, ["bilinear", "bicubic", "lanczos2", "lanczos3"]);
    assert_eq!(PROCESSING_WARP_INTERPOLATOR.default(), Bicubic);
    assert_eq!(PROCESSING_WARP_INTERPOLATOR.applies, Applies::AtOnce);
    assert_eq!(read("", Flags::default()).warp_interpolator, Bicubic);
    for (id, choice) in [
        ("bilinear", Bilinear),
        ("bicubic", Bicubic),
        ("lanczos2", Lanczos2),
        ("lanczos3", Lanczos3),
    ] {
        let file = format!("version = 1\n[processing]\nwarp_interpolator = \"{id}\"\n");
        let file: &'static str = file.leak();
        assert_eq!(read(file, Flags::default()).warp_interpolator, choice);
        let conf = format!("processing.warp_interpolator={id}");
        let over = read_with(
            "version = 1\n[processing]\nwarp_interpolator = \"bilinear\"\n",
            &[&conf],
            Flags::default(),
        );
        assert_eq!(over.warp_interpolator, choice);
        assert_eq!(choice.id(), id);
    }
    let unknown = "version = 1\n[processing]\nwarp_interpolator = \"nearest\"\n";
    assert_eq!(read(unknown, Flags::default()).warp_interpolator, Bicubic);
    let refused = Overrides::read(["processing.warp_interpolator=nearest"], registry::ALL);
    assert!(refused.is_err());

    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default())).expect("a GPU");
    let options = read_with(
        "",
        &["processing.warp_interpolator=lanczos2"],
        Flags::default(),
    );
    assert_eq!(options.view(&gpu).warp_interpolator, Lanczos2);
}

/// `engine.lower_slow_drags` (decision 132): on by default, `--conf` over the file, into the
/// session's view options; applied at once.
#[test]
fn lowering_slow_drags_is_on_unless_conf_or_the_file_turns_it_off() {
    assert!(ENGINE_LOWER_SLOW_DRAGS.default());
    assert_eq!(ENGINE_LOWER_SLOW_DRAGS.applies, Applies::AtOnce);
    assert!(read("", Flags::default()).lower_slow_drags);
    let off = "version = 1\n[engine]\nlower_slow_drags = false\n";
    assert!(!read(off, Flags::default()).lower_slow_drags);
    let on = read_with(off, &["engine.lower_slow_drags=true"], Flags::default());
    assert!(on.lower_slow_drags);
    let conf = read_with("", &["engine.lower_slow_drags=false"], Flags::default());
    assert!(!conf.lower_slow_drags);
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default())).expect("a GPU");
    assert!(!conf.view(&gpu).lower_slow_drags);
    assert!(read("", Flags::default()).view(&gpu).lower_slow_drags);
}

/// `engine.move_geometry_drags` (decision 181): on by default, `--conf` over the file, into
/// the session's view options; applied at once, on Settings' Processing page.
#[test]
fn moving_geometry_drags_is_on_unless_conf_or_the_file_turns_it_off() {
    assert!(ENGINE_MOVE_GEOMETRY_DRAGS.default());
    assert_eq!(ENGINE_MOVE_GEOMETRY_DRAGS.applies, Applies::AtOnce);
    assert!(read("", Flags::default()).move_geometry_drags);
    let off = "version = 1\n[engine]\nmove_geometry_drags = false\n";
    assert!(!read(off, Flags::default()).move_geometry_drags);
    let on = read_with(off, &["engine.move_geometry_drags=true"], Flags::default());
    assert!(on.move_geometry_drags);
    let conf = read_with("", &["engine.move_geometry_drags=false"], Flags::default());
    assert!(!conf.move_geometry_drags);
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default())).expect("a GPU");
    assert!(!conf.view(&gpu).move_geometry_drags);
    assert!(read("", Flags::default()).view(&gpu).move_geometry_drags);
}

/// `engine.freeze_slow_drags` (decision 176): on by default, `--conf` over the file, into
/// the session's view options as it starts.
#[test]
fn freezing_slow_drags_is_on_unless_conf_or_the_file_turns_it_off() {
    assert!(ENGINE_FREEZE_SLOW_DRAGS.default());
    assert_eq!(ENGINE_FREEZE_SLOW_DRAGS.applies, Applies::AfterRestart);
    assert_eq!(ENGINE_FREEZE_SLOW_DRAGS.page, None, "no page in Settings");
    assert!(read("", Flags::default()).freeze_slow_drags);
    let off = "version = 1\n[engine]\nfreeze_slow_drags = false\n";
    assert!(!read(off, Flags::default()).freeze_slow_drags);
    let on = read_with(off, &["engine.freeze_slow_drags=true"], Flags::default());
    assert!(on.freeze_slow_drags);
    let conf = read_with("", &["engine.freeze_slow_drags=false"], Flags::default());
    assert!(!conf.freeze_slow_drags);
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default())).expect("a GPU");
    assert!(!conf.view(&gpu).freeze_slow_drags);
    assert!(read("", Flags::default()).view(&gpu).freeze_slow_drags);
}

/// `engine.tone_mapper`, the Default tone mapper (decision 142): Sigmoid by default,
/// `--conf` over the file, into the session's view options; for the next photo with no
/// edit.
#[test]
fn the_default_tone_mapper_is_sigmoid_unless_conf_or_the_file_says_otherwise() {
    assert_eq!(ENGINE_TONE_MAPPER.default(), Method::Sigmoid);
    assert_eq!(ENGINE_TONE_MAPPER.applies, Applies::NextPhoto);
    assert_eq!(read("", Flags::default()).tone_mapper, Method::Sigmoid);
    let file = "version = 1\n[engine]\ntone_mapper = \"agx\"\n";
    assert_eq!(read(file, Flags::default()).tone_mapper, Method::Agx);
    let over = read_with(file, &["engine.tone_mapper=sigmoid"], Flags::default());
    assert_eq!(over.tone_mapper, Method::Sigmoid);
    let conf = read_with("", &["engine.tone_mapper=agx"], Flags::default());
    assert_eq!(conf.tone_mapper, Method::Agx);
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default())).expect("a GPU");
    assert_eq!(conf.view(&gpu).tone_mapper, Method::Agx);
    assert_eq!(ViewOptions::default().tone_mapper, Method::Sigmoid);
}

/// `engine.backend`: `WGPU_BACKEND`, then `--backend`, then `--conf`, then the file,
/// then Automatic (decision 82). The file's naming one this build lacks, or one that
/// finds no adapter on this machine, is taken as Automatic; one typed for the run is
/// kept, for opening the device to refuse.
#[test]
fn the_backend_comes_from_wgpu_backend_then_a_flag_then_conf_then_the_file() {
    // `finding` is the backends that list an adapter on the machine the test makes up.
    let read = |file, conf: &[&str], backend, variable: Option<&str>, finding: &[Backend]| {
        let overrides = Overrides::read(conf, registry::ALL).expect("read");
        let store = Store::read_only(&Text(file), registry::ALL).with_overrides(&overrides);
        let flags = Flags {
            adapter: None,
            backend,
        };
        let finds = |backend| finding.contains(&backend);
        let variable = variable.map(str::to_owned);
        let options = Options::read_with(&store, &flags, None, variable, &finds);
        (options.gpu.backend, options.sources[2])
    };
    let every = [Backend::Auto, Backend::Dx12, Backend::Vulkan];
    let options =
        |file, conf: &[&str], backend, variable| read(file, conf, backend, variable, &every);
    // What the file's backend is read as: itself where this build has it, else
    // Automatic.
    let built = |backend: Backend| {
        if backend.built() {
            backend
        } else {
            Backend::Auto
        }
    };
    let file = "version = 1\n[engine]\nbackend = \"vulkan\"\n";
    let conf = ["engine.backend=dx12"];
    assert_eq!(
        options("", &[], None, None),
        (Backend::Auto, Source::Default)
    );
    let from_file = (built(Backend::Vulkan), Source::File);
    assert_eq!(options(file, &[], None, None), from_file);
    assert_eq!(
        options(file, &conf, None, None),
        (Backend::Dx12, Source::Conf)
    );
    let flag = Some(Backend::Vulkan);
    let from_flag = (Backend::Vulkan, Source::Flag("--backend"));
    assert_eq!(options(file, &conf, flag, None), from_flag);
    let variable = Source::Variable("WGPU_BACKEND");
    assert_eq!(options(file, &conf, flag, Some("gl")).1, variable);
    assert_eq!(variable.to_string(), "WGPU_BACKEND");
    // Each of the setting's options by its id in the file.
    for (file, backend) in [
        ("version = 1\nengine.backend = \"auto\"\n", Backend::Auto),
        ("version = 1\nengine.backend = \"dx12\"\n", Backend::Dx12),
        (
            "version = 1\nengine.backend = \"vulkan\"\n",
            Backend::Vulkan,
        ),
    ] {
        let read = options(file, &[], None, None);
        assert_eq!(read, (built(backend), Source::File), "{file}");
    }
    // On a machine where Vulkan lists no adapter, as one with no Vulkan driver: the
    // file's is Automatic, and the same typed for the run is kept, for opening the
    // device to refuse.
    let no_vulkan = [Backend::Auto, Backend::Dx12];
    let read_there = read(file, &[], None, None, &no_vulkan);
    assert_eq!(read_there, (Backend::Auto, Source::File));
    let typed = read(file, &[], flag, None, &no_vulkan);
    assert_eq!(typed, from_flag);
    let conf = ["engine.backend=vulkan"];
    let typed = read("", &conf, None, None, &no_vulkan);
    assert_eq!(typed, (Backend::Vulkan, Source::Conf));
    // Metal is no option: macOS has no other API, which Automatic is there.
    let metal = "version = 1\nengine.backend = \"metal\"\n";
    assert_eq!(
        options(metal, &[], None, None),
        (Backend::Auto, Source::Default)
    );
    let given = |conf: &str| Overrides::read(&[conf.to_owned()], registry::ALL);
    assert!(given("engine.backend=metal").is_err());
    assert!(given("engine.backend=opengl").is_err());
    assert_eq!(ENGINE_BACKEND.applies, Applies::AfterRestart);
    let windows = Some(&[apertrust_base::settings::Platform::Windows][..]);
    assert_eq!(ENGINE_BACKEND.platforms, windows);
}

/// In place of the card and API settings for this run (decision 82): the adapter given,
/// preferred, and the API given, Automatic or one, over `--conf` and the file, which keep theirs, and the
/// budget as read; `WGPU_BACKEND` still first. The file's backend is never looked for.
#[test]
fn instead_of_the_card_and_api_takes_its_own_and_automatic() {
    let file = "version = 1\n[engine]\nadapter = \"Radeon\"\nbackend = \"vulkan\"\n";
    let conf = [
        "engine.adapter=RTX".to_owned(),
        "engine.memory_budget=4096".into(),
    ];
    let overrides = Overrides::read(&conf, registry::ALL).expect("read");
    let store = Store::read_only(&Text(file), registry::ALL).with_overrides(&overrides);
    let looked = std::cell::Cell::new(false);
    let finds = |_| {
        looked.set(true);
        true
    };
    let read_on = |adapter, backend, variable: Option<&str>| {
        let instead = Instead {
            adapter,
            backend,
            by: "--safe-mode",
        };
        let variable = variable.map(str::to_owned);
        Options::read_with(&store, &Flags::default(), Some(instead), variable, &finds)
    };
    let read = |adapter, variable| read_on(adapter, Backend::Auto, variable);
    let by = Source::Instead("--safe-mode");
    let automatic = read("", None);
    assert_eq!(automatic.gpu.adapter, AdapterChoice::Any);
    assert_eq!(automatic.gpu.backend, Backend::Auto);
    assert_eq!(automatic.sources, [by, Source::Conf, by]);
    assert_eq!(automatic.budget, Some(4096 << 20));
    let cpu = read(gpu::CPU, None);
    assert_eq!(
        cpu.gpu.adapter,
        AdapterChoice::Preferred(gpu::CPU.to_owned())
    );
    // An API given in place of the file's, as after one that did not finish.
    let dx12 = read_on("", Backend::Dx12, None);
    assert_eq!((dx12.gpu.backend, dx12.sources[2]), (Backend::Dx12, by));
    let variable = read("", Some("dx12"));
    assert_eq!(variable.sources[2], Source::Variable("WGPU_BACKEND"));
    assert!(!looked.get());
    assert_eq!(by.to_string(), "--safe-mode");
}

/// Unlimited while `cache.limited` is off, whatever `cache.limit` says; else the limit
/// in bytes, by the file's rules and `--conf`'s alike.
#[test]
fn the_cache_s_settings_give_its_limit() {
    let limit = |file, conf: &[&str]| {
        let overrides = Overrides::read(conf, registry::ALL).expect("read");
        let store = Store::read_only(&Text(file), registry::ALL).with_overrides(&overrides);
        cache_limit(&store)
    };
    assert_eq!(limit("", &[]), Limit::Bytes(4_000_000_000));
    let file = "version = 1\n[cache]\nlimit = 12.5\n";
    assert_eq!(limit(file, &[]), Limit::Bytes(12_500_000_000));
    let off = "version = 1\n[cache]\nlimited = false\nlimit = 12.5\n";
    assert_eq!(limit(off, &[]), Limit::Unlimited);
    assert_eq!(
        limit(off, &["cache.limited=true"]),
        Limit::Bytes(12_500_000_000)
    );
    assert_eq!(limit(file, &["cache.limited=false"]), Limit::Unlimited);
    // Out of range, the nearer end: half a gigabyte, a thousand.
    assert_eq!(limit(file, &["cache.limit=0.1"]), Limit::Bytes(500_000_000));
    let most = "version = 1\ncache.limit = 5000\n";
    assert_eq!(limit(most, &[]), Limit::Bytes(1_000_000_000_000));
}

/// The engine opens no folder or file of settings (decision 43): its manifest takes
/// base's settings part, its jobs (decision 57), its cache (decision 76) and its
/// downloader (decision 129), never its folders, and no code of its opens a store or names
/// the file; only the binaries do.
#[test]
fn the_engine_reads_no_settings_file_itself() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("the manifest");
    let base: Vec<&str> = manifest
        .lines()
        .filter(|line| line.starts_with("apertrust-base"))
        .collect();
    assert_eq!(
        base,
        [
            "apertrust-base = { workspace = true, features = [\"jobs\", \"cache\", \"download\"] }",
            "apertrust-base = { workspace = true, features = [\"codegen\"] }",
        ]
    );
    // Nor do base's defaults turn its folders on.
    let base = std::fs::read_to_string(root.join("../base/Cargo.toml")).expect("base's");
    let features = base
        .split("\n[features]\n")
        .nth(1)
        .expect("base's features");
    let features = features.split("\n[").next().unwrap_or_default();
    let mut keys = features.lines().filter_map(|line| line.split('=').next());
    assert!(
        !keys.any(|key| key.trim() == "default"),
        "apertrust-base has default features: {features}"
    );
    let mut folders = vec![root.join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("the sources") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            // Its code, not its comments or its tests, inline or in their own file.
            if path.ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source");
            let code = text.split("\n#[cfg(test)]\nmod tests").next();
            let code = code.unwrap_or_default().lines();
            let code = code.filter(|l| !l.trim_start().starts_with("//"));
            let opening = [
                "FileStorage",
                "Store::open",
                "Store::read_only",
                "apertrust_base::folders",
                "Folders::",
            ];
            for line in code {
                for opens in opening {
                    assert!(!line.contains(opens), "{}: {line}", path.display());
                }
            }
        }
    }
}
