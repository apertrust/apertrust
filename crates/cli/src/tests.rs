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

use apertrust_engine::edit::{self, Edit, EditError};
use apertrust_engine::history::{Entry, Note, StepSource, Wrote};
use apertrust_engine::settings::Source;
use apertrust_engine::sidecar;
use apertrust_export::disk::Error as DiskError;
use apertrust_export::settings::registry::EXPORT_FORMAT;
use apertrust_export::{Format, jpeg, png};
use apertrust_library::presets;
use apertrust_plugin::{ImageContext, Value};
use apertrust_tools::testing::Sample;
use apertrust_tools::{ControlValue, Mark};

use super::*;
use crate::edit::{describe, enable, reset_control, reset_param, wrote};
use crate::export::{Sizes, destination, destination_failed, export_preset, format_of};
use crate::info::{adapter_lines, backends_line};
use crate::preview::{ScopesGraph, interval_ms, write_file};
use crate::set_flags::{SetFlags, read_sets, set_controls, set_params};
use crate::sidecar_edit::{saved_edit, stamp, write_if_unchanged};

const WITH_SAMPLE: &[&dyn ProcessingTool] = &[&Sample];

#[test]
fn preview_output_never_truncates_an_existing_photo() {
    let directory = std::env::temp_dir().join(format!(
        "apertrust-cli-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let photo = directory.join("photo.ARW");
    std::fs::write(&photo, b"original raw bytes").unwrap();
    let alias = directory.join("alias.png");
    std::fs::hard_link(&photo, &alias).unwrap();
    for path in [&photo, &alias] {
        assert!(
            write_file(
                path,
                &Format::Png(png::Options::default()),
                &[[0.5; 4]],
                1,
                1
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&photo).unwrap(), b"original raw bytes");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn intervals_must_convert_to_nonzero_durations() {
    for value in ["1e-17", "1e300", "0", "-1", "NaN"] {
        assert!(interval_ms(value).is_err(), "{value}");
    }
    assert_eq!(interval_ms("0.001"), Ok(0.001));
}

/// `gpu` says which backends were asked for and why, then lists the adapters,
/// Automatic's marked, and the software one as CPU, under its own name (decision 82).
#[test]
fn gpu_says_what_was_asked_for_and_marks_automatic_and_the_cpu() {
    let both = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    let line = |chosen, from, variable| backends_line(both, chosen, from, variable);
    assert_eq!(
        line(gpu::Backend::Auto, Source::Default, None),
        "Backends asked for: Direct3D 12, Vulkan (Automatic, from the default)"
    );
    let dx12 = wgpu::Backends::DX12;
    assert_eq!(
        backends_line(dx12, gpu::Backend::Dx12, Source::File, None),
        "Backends asked for: Direct3D 12 (Direct3D 12, from the settings file)"
    );
    let vulkan = wgpu::Backends::VULKAN;
    for (from, said) in [
        (Source::Flag("--backend"), "--backend"),
        (Source::Conf, "--conf"),
    ] {
        assert_eq!(
            backends_line(vulkan, gpu::Backend::Vulkan, from, None),
            format!("Backends asked for: Vulkan (Vulkan, from {said})")
        );
    }
    let gl = wgpu::Backends::GL;
    let variable = Source::Variable("WGPU_BACKEND");
    assert_eq!(
        backends_line(gl, gpu::Backend::Dx12, variable, Some("gl")),
        "Backends asked for: OpenGL (from WGPU_BACKEND=gl)"
    );
    let info = |name: &str, backend, device_type| wgpu::AdapterInfo {
        name: name.to_owned(),
        ..wgpu::AdapterInfo::new(device_type, backend)
    };
    let adapters = [
        info(
            "AMD Radeon 780M Graphics",
            wgpu::Backend::Vulkan,
            wgpu::DeviceType::IntegratedGpu,
        ),
        info(
            "NVIDIA GeForce RTX 5060",
            wgpu::Backend::Vulkan,
            wgpu::DeviceType::DiscreteGpu,
        ),
        info(
            "Microsoft Basic Render Driver",
            wgpu::Backend::Dx12,
            wgpu::DeviceType::Cpu,
        ),
    ];
    let high = adapter_lines(&adapters, wgpu::PowerPreference::HighPerformance);
    assert_eq!(
        high,
        "Adapters:\n  AMD Radeon 780M Graphics (Vulkan, IntegratedGpu)\n  NVIDIA GeForce \
         RTX 5060 (Vulkan, DiscreteGpu)  <- Automatic\n  Microsoft Basic Render Driver \
         (Dx12, Cpu)  CPU, --adapter cpu\n"
    );
    let low = adapter_lines(&adapters, wgpu::PowerPreference::LowPower);
    assert!(
        low.lines()
            .nth(1)
            .is_some_and(|l| l.ends_with("<- Automatic")),
        "{low}"
    );
    assert_eq!(
        adapter_lines(&[], wgpu::PowerPreference::HighPerformance),
        "Adapters:\n"
    );
}

#[test]
fn a_full_disk_stops_a_run_whether_the_rename_or_the_encoder_found_it() {
    let full = || std::io::Error::from(std::io::ErrorKind::StorageFull);
    let renamed = anyhow::Error::new(DiskError::Write {
        path: "a.jpg".into(),
        source: full(),
    });
    let encoded =
        anyhow::Error::new(apertrust_export::Error::Io(full())).context("cannot write a.jpg");
    assert!(destination_failed(&renamed));
    assert!(destination_failed(&encoded));
    // A photo's own error does not.
    let bad = anyhow::Error::new(apertrust_export::Error::Quality(1)).context("cannot write");
    assert!(!destination_failed(&bad));
    assert!(!destination_failed(&anyhow!("any other")));
}

fn flags(sets: &[&str], params: &[&str]) -> SetFlags {
    SetFlags {
        sets: sets.iter().map(|s| (*s).to_owned()).collect(),
        params: params.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// The edit error under the CLI's context, if that is what failed.
fn refusal(result: Result<()>) -> String {
    format!("{:#}", result.unwrap_err())
}

/// Applies the flags as `edit` and `export` do, on `image`.
fn apply_on(
    edit: &mut Edit,
    flags: &SetFlags,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
) -> Result<()> {
    let sets = read_sets(&flags.sets, tools)?;
    set_controls(edit, &sets, image)?;
    set_params(edit, &flags.params, operations, tools)
}

/// Applies the flags on Sample's photo, `testing::image`, which records no exposure
/// bias.
fn apply(
    edit: &mut Edit,
    flags: &SetFlags,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<()> {
    let image = apertrust_tools::testing::image();
    apply_on(edit, flags, operations, tools, &image)
}

/// An override of a saved edit whose end lies before its default steps, as `--set`, is a
/// change: it applies the tools the end leaves not applied, as the
/// session's first change there does (decision 78), so `export --set` renders what
/// `edit --set` then `export` would.
#[test]
fn an_override_applies_the_tools_a_saved_end_leaves_out() {
    use apertrust_engine::history::{Clock, Log, MachineId};

    let image = apertrust_tools::testing::image();
    let planned = |edit: &Edit| {
        let bound = edit::instances(edit, OPERATIONS, TOOLS, &image);
        (bound.instances.iter()).any(|i| i.operation.manifest().id == "exposure")
    };
    let at_original = || {
        let mut log = Log::default();
        log.add_defaults(&["exposure"], Clock::at(1, None, MachineId::UNKNOWN));
        log.set_end(0);
        log.fold()
    };
    let mut edit = at_original();
    assert!(!planned(&edit));
    let set = flags(&["exposure.exposure=1"], &[]);
    apply_on(&mut edit, &set, OPERATIONS, TOOLS, &image).unwrap();
    assert!(planned(&edit));
}

/// `--set` refuses a choice's option the photo does not list, after reading every
/// flag, and takes it on a photo that lists it (decision 30): Sample's method lists
/// camera only on a photo that records an exposure bias.
#[test]
fn set_refuses_an_option_the_photo_does_not_list() {
    let camera = flags(&["sample.method=camera"], &[]);
    let mut edit = Edit::default();
    let said = refusal(apply(&mut edit, &camera, OPERATIONS, WITH_SAMPLE));
    assert!(said.contains("this photo does not list camera"), "{said}");
    assert!(edit.is_empty());
    // A flag that cannot be read is refused before any photo, here none.
    let unread = flags(&["sample.method=sepia"], &[]);
    assert!(read_sets(&unread.sets, WITH_SAMPLE).is_err());
    assert!(read_sets(&camera.sets, WITH_SAMPLE).is_ok_and(|s| s[0].is_choice()));
    let mut biased = apertrust_tools::testing::image();
    if let Some(camera) = &mut biased.camera {
        camera.exposure_bias = -0.7;
    }
    apply_on(&mut edit, &camera, OPERATIONS, WITH_SAMPLE, &biased).unwrap();
    assert_eq!(
        edit.tool("sample").unwrap().get("method"),
        Some(&ControlValue::Choice(3))
    );
}

/// A switched tool on at its defaults is shown on, not as no settings, and its
/// reset control by control leaves it so.
#[test]
fn a_switched_tool_on_at_its_defaults_is_shown_on() {
    use apertrust_tools::processing::grain::Grain;
    let tools: &[&dyn ProcessingTool] = &[&Grain];
    let mut edit = Edit::default();
    apply(
        &mut edit,
        &flags(&["grain.strength=25"], &[]),
        OPERATIONS,
        tools,
    )
    .unwrap();
    assert_eq!(
        describe(&edit, OPERATIONS, tools),
        ["grain: strength 25 (kept)"]
    );
    edit.reset_control(&Grain, "strength").unwrap();
    assert_eq!(describe(&edit, OPERATIONS, tools), ["grain: on"]);
}

/// A tool turned off is shown off with the values it keeps, switched or on by default,
/// and one on by default turned off at its defaults as off alone (decision 115); a
/// switched tool off holding nothing is no setting. An always-on tool and an unknown
/// one are refused.
#[test]
fn a_tool_turned_off_is_shown_off_with_the_values_it_keeps() {
    use apertrust_tools::processing::exposure::Exposure;
    use apertrust_tools::processing::grain::Grain;
    use apertrust_tools::processing::highlight_reconstruction::HighlightReconstruction;
    let tools: &[&dyn ProcessingTool] = &[&HighlightReconstruction, &Exposure, &Grain];
    let mut edit = Edit::default();
    let sets = flags(&["grain.strength=25", "exposure.exposure=1"], &[]);
    apply(&mut edit, &sets, OPERATIONS, tools).unwrap();
    let on = describe(&edit, OPERATIONS, tools);
    assert_eq!(on.len(), 2, "{on:?}");
    for id in ["grain", "exposure", "highlights"] {
        enable(&mut edit, tools, id, false).unwrap();
    }
    let off = describe(&edit, OPERATIONS, tools);
    let expected: Vec<String> = ["highlights: off".to_owned()]
        .into_iter()
        .chain(on.iter().map(|line| {
            let (id, values) = line.split_once(": ").unwrap();
            format!("{id}: off, {values}")
        }))
        .collect();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(off, expected);
    // On again: the values it kept; a switched tool off at its defaults is no setting.
    for id in ["grain", "exposure", "highlights"] {
        enable(&mut edit, tools, id, true).unwrap();
    }
    assert_eq!(describe(&edit, OPERATIONS, tools), on);
    edit.reset_control(&Grain, "strength").unwrap();
    enable(&mut edit, tools, "grain", false).unwrap();
    assert_eq!(describe(&edit, OPERATIONS, tools), on[..1]);
    // Refused, naming why.
    let refused = |id, on| {
        format!(
            "{:#}",
            enable(&mut Edit::default(), TOOLS, id, on).unwrap_err()
        )
    };
    assert_eq!(
        refused("demosaic", false),
        "demosaic is always on: it cannot be turned on or off"
    );
    assert_eq!(refused("nosuch", true), "no tool nosuch");
}

#[test]
fn set_and_reset_take_tool_controls() {
    let mut edit = Edit::default();
    apply(
        &mut edit,
        &flags(&["sample.brightness=0.5", "sample.size=coarse"], &[]),
        OPERATIONS,
        WITH_SAMPLE,
    )
    .unwrap();
    let values = edit.tool("sample").unwrap();
    assert_eq!(values.number("brightness"), Some(0.5));
    assert_eq!(values.get("size"), Some(&ControlValue::Choice(2)));
    assert_eq!(values.mark("brightness"), Some(Mark::Kept));
    assert_eq!(
        describe(&edit, OPERATIONS, WITH_SAMPLE),
        ["sample: brightness 0.5 (kept), size coarse (kept)"]
    );

    for (set, says) in [
        ("sample.brightness=9", "outside -3 to 4"),
        ("sample.brightness=bright", "cannot read"),
        ("sample.contrast=1", "no control contrast"),
        ("exposure.exposure=1", "no tool exposure"),
        ("sample.brightness", "expected TOOL.CONTROL=VALUE"),
        ("brightness=1", "expected TOOL.CONTROL"),
    ] {
        let said = refusal(apply(
            &mut edit,
            &flags(&[set], &[]),
            OPERATIONS,
            WITH_SAMPLE,
        ));
        assert!(said.contains(says), "--set {set}: {said}");
    }
    reset_control(
        &mut edit,
        WITH_SAMPLE,
        "sample.brightness",
        &ImageContext::full(0, 0),
    )
    .unwrap();
    reset_control(
        &mut edit,
        WITH_SAMPLE,
        "sample.size",
        &ImageContext::full(0, 0),
    )
    .unwrap();
    assert!(edit.is_empty());
    assert!(
        reset_control(
            &mut edit,
            WITH_SAMPLE,
            "sample.contrast",
            &ImageContext::full(0, 0)
        )
        .is_err()
    );
}

/// `--set` and `--reset` bring back inside its range a number their move of a range
/// leaves outside, in the same change, kept (decision 30): AgX's pivot reaches from
/// black to white relative exposure.
#[test]
fn set_and_reset_clamp_what_a_moved_range_leaves_outside() {
    use apertrust_tools::processing::agx::PIVOT;
    let pivot = |edit: &Edit| {
        let values = edit.tool("agx").unwrap();
        (values.number(PIVOT), values.mark(PIVOT))
    };
    // Black raised past the pivot at −5 EV.
    let mut edit = Edit::default();
    let raised = flags(
        &["agx.curve_pivot_x=-5", "agx.range_black_relative_ev=-4"],
        &[],
    );
    apply(&mut edit, &raised, OPERATIONS, TOOLS).unwrap();
    assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
    // Black reset from −15 EV to its default of −10, past the pivot at −12.
    let mut edit = Edit::default();
    let lowered = flags(
        &["agx.range_black_relative_ev=-15", "agx.curve_pivot_x=-12"],
        &[],
    );
    apply(&mut edit, &lowered, OPERATIONS, TOOLS).unwrap();
    edit.keep(edit::tool(TOOLS, "agx").unwrap(), PIVOT, false)
        .unwrap();
    let image = ImageContext::full(0, 0);
    reset_control(&mut edit, TOOLS, "agx.range_black_relative_ev", &image).unwrap();
    assert_eq!(pivot(&edit), (Some(-10.0), Some(Mark::Kept)));
}

#[test]
fn param_takes_only_unowned_parameters_of_operations_an_unedited_photo_runs() {
    let mut edit = Edit::default();
    apply(
        &mut edit,
        &flags(&[], &["exposure.black=0.01", "agx.base_primaries=srgb"]),
        OPERATIONS,
        WITH_SAMPLE,
    )
    .unwrap();
    assert_eq!(
        edit.params("exposure").unwrap().get("black"),
        Some(Value::Float(0.01))
    );
    for (set, refused) in [
        (
            "exposure.exposure=1",
            EditError::Owned {
                operation: "exposure",
                param: "exposure",
                tool: "sample",
            },
        ),
        (
            "grain.strength=10",
            EditError::Optional { operation: "grain" },
        ),
    ] {
        let error = apply(&mut edit, &flags(&[], &[set]), OPERATIONS, WITH_SAMPLE).unwrap_err();
        assert_eq!(
            error.downcast_ref::<EditError>(),
            Some(&refused),
            "--param {set}"
        );
    }
    let said = refusal(apply(
        &mut edit,
        &flags(&[], &["exposure.black=2"]),
        OPERATIONS,
        WITH_SAMPLE,
    ));
    assert!(said.contains("outside -1 to 1"), "{said}");
    // The built-in Exposure tool owns every exposure parameter, so its control sets
    // them instead.
    let error = apply(
        &mut edit,
        &flags(&[], &["exposure.exposure=1"]),
        OPERATIONS,
        TOOLS,
    )
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<EditError>(),
        Some(&EditError::Owned {
            operation: "exposure",
            param: "exposure",
            tool: "exposure",
        })
    );
    apply(
        &mut edit,
        &flags(&["exposure.exposure=1"], &[]),
        OPERATIONS,
        TOOLS,
    )
    .unwrap();
    assert_eq!(edit.tool("exposure").unwrap().number("exposure"), Some(1.0));
    reset_control(
        &mut edit,
        TOOLS,
        "exposure.exposure",
        &ImageContext::full(0, 0),
    )
    .unwrap();
    reset_param(&mut edit, OPERATIONS, WITH_SAMPLE, "exposure.black").unwrap();
    assert!(reset_param(&mut edit, OPERATIONS, WITH_SAMPLE, "grain.strength").is_err());
    assert_eq!(
        describe(&edit, OPERATIONS, WITH_SAMPLE),
        ["agx: base_primaries srgb"]
    );
}

#[test]
fn the_edit_command_saves_what_its_flags_set_beside_the_photo() {
    let directory = std::env::temp_dir().join(format!("apertrust-cli-edit-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let photo = directory.join("IMG.ARW");
    std::fs::write(&photo, b"not read").unwrap();
    let run = |sets: &[&str], params: &[&str], resets: &[&str], clear| {
        let resets: Vec<String> = resets.iter().map(|s| (*s).to_owned()).collect();
        edit(
            &photo,
            EditArgs {
                flags: &flags(sets, params),
                note: None,
                resets: &resets,
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear,
                order: FlagOrder::default(),
            },
            OPERATIONS,
            WITH_SAMPLE,
        )
    };
    run(&["sample.grain=40"], &["exposure.black=0.01"], &[], false).unwrap();
    // A choice's options are the photo's (decision 30), so setting one decodes the
    // raw, which this file is not: refused, the saved edit as it was.
    let refused = run(&["sample.size=fine"], &[], &[], false).unwrap_err();
    assert!(
        format!("{refused:#}").contains("for its options"),
        "{refused:#}"
    );
    run(&["sample.brightness=0.5"], &[], &[], false).unwrap();
    let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE).unwrap();
    assert!(!newer);
    let values = saved.tool("sample").unwrap();
    assert_eq!(values.number("grain"), Some(40.0));
    assert_eq!(values.number("brightness"), Some(0.5));
    assert_eq!(values.choice("size"), None);
    assert_eq!(
        saved.params("exposure").unwrap().get("black"),
        Some(Value::Float(0.01))
    );
    let xml = std::fs::read_to_string(sidecar::path_for(&photo)).unwrap();
    assert!(xml.contains(r#"apertrust:version="2""#), "{xml}");
    assert!(xml.contains(r#"apertrust:photo="IMG.ARW""#), "{xml}");
    // The build that wrote it: this one's version (decision 44).
    let build = format!(
        r#"x:xmptk="Apertrust {}""#,
        apertrust_base::program!().version
    );
    assert!(xml.contains(&build), "{xml}");

    // The instances an export renders from it: grain joins the default pipeline.
    let ids: Vec<&str> = edit::instances(
        &saved,
        OPERATIONS,
        WITH_SAMPLE,
        &apertrust_tools::testing::image(),
    )
    .all()
    .unwrap()
    .iter()
    .map(|instance| instance.operation.manifest().id)
    .collect();
    assert!(ids.contains(&"grain"), "{ids:?}");

    run(&[], &[], &["sample.grain"], false).unwrap();
    assert!(
        saved_edit(&photo, OPERATIONS, WITH_SAMPLE)
            .unwrap()
            .0
            .tool("sample")
            .unwrap()
            .get("grain")
            .is_none()
    );
    run(&[], &[], &[], true).unwrap();
    assert!(
        saved_edit(&photo, OPERATIONS, WITH_SAMPLE)
            .unwrap()
            .0
            .is_empty()
    );
    // Each run a change of its own, a step of each tool and operation it wrote, in
    // the order of its flags, sharing a batch where there are several, after the steps
    // before it; --clear one Reset, the log kept. A run that changes nothing adds none.
    run(&[], &[], &["sample.grain"], false).unwrap();
    let path = sidecar::path_for(&photo);
    let log = sidecar::read(&path, OPERATIONS, WITH_SAMPLE, &[])
        .unwrap()
        .log;
    let steps = log.steps();
    assert_eq!((steps.len(), log.end()), (5, 5));
    assert!(steps[0].batch.is_some() && steps[0].batch == steps[1].batch);
    let names: Vec<_> = (steps.iter())
        .map(|step| match step.change.entries() {
            [Entry::Tool { tool, .. }] => tool.clone(),
            [Entry::Operation { operation, .. }] => operation.clone(),
            _ => "reset".to_owned(),
        })
        .collect();
    assert_eq!(names, ["sample", "exposure", "sample", "sample", "reset"]);
    assert!(steps.iter().all(|step| step.source == StepSource::You));
    assert_eq!(steps[4].note, Some(Note::reset()));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// `edit`'s steps follow the command line: each flag at its place, `--clear` first
/// wherever it came.
#[test]
fn the_edit_command_s_steps_follow_the_command_line() {
    let argv = [
        "apertrust-cli",
        "edit",
        "IMG.ARW",
        "--param",
        "exposure.black=0.01",
        "--disable",
        "exposure",
        "--set",
        "sample.grain=40",
        "--reset-param",
        "colorin.type",
        "--clear",
        "--reset",
        "grain.strength",
        "--enable",
        "grain",
    ];
    let matches = Cli::command().try_get_matches_from(argv).unwrap();
    let cli = Cli::from_arg_matches(&matches).unwrap();
    let Command::Edit(crate::edit::Args {
        flags,
        resets,
        param_resets,
        enables,
        disables,
        clear,
        ..
    }) = cli.command
    else {
        panic!("edit");
    };
    let args = EditArgs {
        flags: &flags,
        note: None,
        resets: &resets,
        param_resets: &param_resets,
        enables: &enables,
        disables: &disables,
        clear,
        order: FlagOrder::of(matches.subcommand_matches("edit").unwrap()),
    };
    let sets = read_sets(&flags.sets, WITH_SAMPLE).unwrap();
    let tool = |id: &str| Wrote::Tool(id.to_owned());
    let operation = |id: &str| Wrote::Operation(id.to_owned());
    assert_eq!(
        wrote(&args, &sets),
        [
            Wrote::All,
            operation("exposure"),
            tool("exposure"),
            tool("sample"),
            operation("colorin"),
            tool("grain"),
            tool("grain"),
        ]
    );
    // `--enable` and `--disable` turn their tools on and off in that order too.
    assert_eq!(args.toggles(), [("exposure", false), ("grain", true)]);
    // With no command line, kind by kind.
    let args = EditArgs {
        order: FlagOrder::default(),
        ..args
    };
    assert_eq!(
        wrote(&args, &sets),
        [
            Wrote::All,
            tool("grain"),
            operation("colorin"),
            tool("sample"),
            operation("exposure"),
            tool("grain"),
            tool("exposure"),
        ]
    );
    assert_eq!(args.toggles(), [("grain", true), ("exposure", false)]);
}

/// `edit` writes only over the file it read: one another program changed meanwhile is
/// left as it is, for `edit` to read again.
#[test]
fn the_edit_command_writes_only_over_the_file_it_read() {
    let directory =
        std::env::temp_dir().join(format!("apertrust-cli-stamp-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("IMG.ARW.apxmp");
    std::fs::write(&path, "read").unwrap();
    let read = stamp(&path).unwrap();
    std::fs::write(&path, "another program's").unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(!written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "another program's");
    let read = stamp(&path).unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "ours");
    // Another program's bytes of the same size, the modified time set back as it was.
    let read = stamp(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::write(&path, "them").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(!written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "them");
    // No file as it was read, then one that is there but cannot be read, here a folder
    // in its place: refused, nothing written over it.
    std::fs::remove_file(&path).unwrap();
    let read = stamp(&path).unwrap();
    assert_eq!(read, None);
    std::fs::create_dir(&path).unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(written.is_err());
    assert!(path.is_dir());
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn the_edit_command_refuses_a_newer_apertrust_s_edit_and_leaves_it_as_it_is() {
    let directory =
        std::env::temp_dir().join(format!("apertrust-cli-newer-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let photo = directory.join("IMG.ARW");
    std::fs::write(&photo, b"not read").unwrap();
    // Sample's grain, and a tool of a newer Apertrust's that this build lacks.
    let mut grainy = Edit::default();
    grainy
        .set_control(
            &Sample,
            "grain",
            ControlValue::Number(40.0),
            &apertrust_tools::testing::image(),
        )
        .unwrap();
    let xml = sidecar::to_xml(&grainy, OPERATIONS, WITH_SAMPLE, "0.9.0").replacen(
        "<rdf:Seq>\n",
        "<rdf:Seq>\n<rdf:li><rdf:Description apertrust:tool=\"lens\" apertrust:toolVersion=\"1\"/></rdf:li>\n",
        1,
    );
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, &xml).unwrap();
    for (sets, clear) in [(&["sample.grain=10"][..], false), (&[], true), (&[], false)] {
        let refused = edit(
            &photo,
            EditArgs {
                flags: &flags(sets, &[]),
                note: None,
                resets: &[],
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear,
                order: FlagOrder::default(),
            },
            OPERATIONS,
            WITH_SAMPLE,
        )
        .unwrap_err();
        let view_only = refused
            .downcast_ref::<sidecar::ViewOnly>()
            .expect("refused as a newer Apertrust's");
        assert_eq!(view_only.build.as_deref(), Some("0.9.0"));
        assert!(
            format!("{refused:#}").contains("Apertrust 0.9.0"),
            "{refused:#}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), xml);
    }
    // Export and preview render what this build reads of it, as it was: no read clamp.
    let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE).unwrap();
    assert_eq!(saved, grainy);
    assert!(newer);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn output_extension_chooses_the_format_as_darktable_cli_does() {
    let defaults = Store::nowhere(&registries());
    let format = |output: &str| format_of(Path::new(output), &defaults).map_err(|e| e.to_string());
    let jpeg = Ok(Format::Jpeg(jpeg::Options::default()));
    assert_eq!(format("out.jpg"), jpeg);
    assert_eq!(format("folder.d/out.jpeg"), jpeg);
    assert_eq!(format("out.png"), Ok(Format::Png(png::Options::default())));
    // darktable-cli compares the extension as it is, so an upper-case one is unknown.
    for output in ["out.JPG", "out.tif", "out.webp"] {
        assert!(format(output).unwrap_err().starts_with("unknown extension"));
    }
    for output in ["out", "out.", "folder.d/out"] {
        assert!(
            format(output)
                .unwrap_err()
                .starts_with("no output file extension")
        );
    }
}

/// `-o` is a pattern over export.disk.path, as darktable-cli reads it: its extension
/// is the format and no part of the name, a folder that exists is `FOLDER/$(FILE_NAME)`
/// and an `-o` left out is the setting's.
#[test]
fn output_is_the_pattern_over_export_disk_path() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-dest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let conf = ["export.disk.path=~/shots/$(FILE_NAME)", "export.format=png"];
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let jpeg = Format::Jpeg(jpeg::Options::default());
    let png = Format::Png(png::Options::default());
    let destination = |output: Option<&Path>| destination(output, &store).expect("a pattern");

    assert_eq!(
        destination(Some(Path::new("$(FILE_NAME)_x.jpg"))),
        ("$(FILE_NAME)_x".to_owned(), jpeg)
    );
    assert_eq!(
        destination(Some(Path::new("out/a.b.png"))),
        ("out/a.b".to_owned(), png)
    );
    // Left out: the setting's pattern and format.
    assert_eq!(destination(None), ("~/shots/$(FILE_NAME)".to_owned(), png));
    // A folder that exists: its files by their names, in export.format's format.
    let text = folder.to_string_lossy().replace('\\', "/");
    let expected = (format!("{text}/$(FILE_NAME)"), png);
    assert_eq!(destination(Some(&folder)), expected);
    assert_eq!(destination(Some(&folder.join(""))), expected);
    std::fs::remove_dir_all(&folder).expect("removed");
    // A name with no extension that is no folder is an error, as darktable-cli's.
    assert!(
        crate::export::destination(Some(&folder), &store)
            .unwrap_err()
            .to_string()
            .starts_with("no output file extension")
    );
}

/// Several files, and `-o` left out, parse.
#[test]
fn export_takes_several_files_and_an_optional_output() {
    let parsed = |args: &[&str]| {
        let args = [&["apertrust-cli", "export"], args].concat();
        match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Export(export::Args { files, output, .. })) => Ok((files.len(), output)),
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        }
    };
    assert_eq!(
        parsed(&["a.ARW", "b.ARW", "-o", "out/$(FILE_NAME).jpg"]),
        Ok((2, Some(PathBuf::from("out/$(FILE_NAME).jpg"))))
    );
    assert_eq!(parsed(&["a.ARW"]), Ok((1, None)));
    assert!(parsed(&["-o", "out.jpg"]).is_err());
}

/// The format's options are the export settings', and `-o`'s extension comes over
/// `export.format` (decision 56); the settings file's are `tests/settings.rs`'.
#[test]
fn the_format_s_options_are_the_settings_and_its_kind_the_extension_s() {
    let conf = [
        "export.format=png",
        "export.jpeg.quality=80",
        "export.png.compression=9",
    ];
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let jpeg = jpeg::Options {
        quality: 80,
        ..jpeg::Options::default()
    };
    let format = |output: &str| format_of(Path::new(output), &store).expect("a format");
    assert_eq!(format("out.jpg"), Format::Jpeg(jpeg));
    let png = png::Options {
        compression: 9,
        ..png::Options::default()
    };
    assert_eq!(format("out.png"), Format::Png(png));
}

#[test]
fn preview_parses_zoom_and_at() {
    // `preview a.ARW` with `flags`, split at spaces.
    let zoom = |flags: &str| {
        let args = ["apertrust-cli", "preview", "a.ARW"]
            .into_iter()
            .chain(flags.split_whitespace());
        match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Preview(preview::Args {
                zoom,
                at,
                pans,
                pinch,
                ..
            })) => Ok((zoom, at, pans, pinch)),
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        }
    };
    assert_eq!(
        zoom("--zoom 1 --at 0.5,0.25"),
        Ok((Some(1.0), Some([0.5, 0.25]), 0, 0))
    );
    assert_eq!(
        zoom("--at=0.1,0.9 --zoom=2 --pans 50"),
        Ok((Some(2.0), Some([0.1, 0.9]), 50, 0))
    );
    assert_eq!(zoom("--zoom 0.5 --pinch 20"), Ok((Some(0.5), None, 0, 20)));
    // The centre left out is the photo's, which the run takes as 0.5,0.5; a factor below
    // 100%, between Fit and 1.
    assert_eq!(zoom("--zoom 4"), Ok((Some(4.0), None, 0, 0)));
    assert_eq!(zoom("--zoom 0.5"), Ok((Some(0.5), None, 0, 0)));
    assert_eq!(zoom(""), Ok((None, None, 0, 0)));
    // --at, --pans and --pinch need --zoom, --at two numbers, --pans and --pinch counts; --zoom times its
    // own changes.
    for flags in [
        "--at 0.5,0.5",
        "--pans 5",
        "--pinch 5",
        "--zoom 0.5 --pinch -1",
        "--zoom 1 --pans -1",
        "--zoom 1 --pans x",
        "--zoom 1 --at 0.5",
        "--zoom 1 --at x,0.5",
        "--zoom 1 --at nan,0.5",
        "--zoom 0",
        "--zoom -1",
        "--zoom inf",
        "--zoom 1 --join grain",
        "--zoom 1 --scopes",
        "--zoom 1 --beside-export 1",
    ] {
        assert!(zoom(flags).is_err(), "{flags}");
    }
}

#[test]
fn scopes_takes_its_graph_only_after_an_equals_sign() {
    let scopes = |args: &[&str]| match Cli::try_parse_from(args).map(|cli| cli.command) {
        Ok(Command::Preview(preview::Args { file, scopes, .. })) => {
            Ok((file, scopes.map(ScopesGraph::graphs)))
        }
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error.kind()),
    };
    let histogram = ScopesGraph::Histogram.graphs();
    // Bare, before the file: the histogram, and the file stays the file.
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "--scopes", "photo.CR2"]),
        Ok((PathBuf::from("photo.CR2"), Some(histogram)))
    );
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=waveform"]),
        Ok((
            PathBuf::from("photo.CR2"),
            Some(ScopesGraph::Waveform.graphs())
        ))
    );
    assert_eq!(
        scopes(&["apertrust-cli", "preview", "photo.CR2"]),
        Ok((PathBuf::from("photo.CR2"), None))
    );
    assert_eq!(
        scopes(&[
            "apertrust-cli",
            "preview",
            "photo.CR2",
            "--scopes=vectorscope"
        ]),
        Ok((
            PathBuf::from("photo.CR2"),
            Some(ScopesGraph::Vectorscope.graphs())
        ))
    );
    assert!(scopes(&["apertrust-cli", "preview", "photo.CR2", "--scopes=all"]).is_err());
}

/// darktable-cli's size flags and their defaults: no limit, high quality resampling,
/// no upscaling; `--hq` and `--upscale` take 0, 1, false or true in any case.
#[test]
fn export_takes_darktable_cli_s_size_flags() {
    let size = |args: &[&str]| {
        sizes(args).map(|sizes| {
            let request = sizes.request(None);
            assert!(!request.dialog && request.scale.is_none());
            let (width, height) = (request.width, request.height);
            (width, height, request.high_quality, request.upscale)
        })
    };
    assert_eq!(size(&[]), Ok((0, 0, true, false)));
    assert_eq!(
        size(&["--width", "2048", "--height", "1024", "--hq", "FALSE"]),
        Ok((2048, 1024, false, false))
    );
    assert_eq!(
        size(&["--hq", "0", "--upscale", "True"]),
        Ok((0, 0, false, true))
    );
    assert_eq!(size(&["--upscale", "1"]), Ok((0, 0, true, true)));
    assert!(size(&["--hq", "yes"]).is_err());
    assert!(size(&["--width", "-5"]).is_err());
}

/// `export`'s size flags as given after `args`.
fn sizes(args: &[&str]) -> Result<Sizes, clap::error::ErrorKind> {
    let args = [
        &["apertrust-cli", "export", "photo.CR2", "-o", "out.jpg"],
        args,
    ]
    .concat();
    match Cli::try_parse_from(args).map(|cli| cli.command) {
        Ok(Command::Export(export::Args {
            width,
            height,
            hq,
            upscale,
            ..
        })) => Ok(Sizes {
            width,
            height,
            hq,
            upscale,
        }),
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error.kind()),
    }
}

/// A store of the export settings with the Export preset `name` applied, as `export
/// --preset` applies it, the person's presets in `folder`.
fn with_preset(name: &str, folder: Option<&Path>) -> Result<Store> {
    let mut store = Store::nowhere(&registries());
    let settings = export_preset(name, folder)?;
    export_settings::apply_preset(&mut store, &settings);
    Ok(store)
}

/// `--preset for-sharing` exports a JPEG within 2048 × 2048 in sRGB, whatever the
/// settings held, the size flags given winning over the preset's; without a preset the
/// size is darktable-cli's flags' alone, never export.size's.
#[test]
fn a_preset_s_size_applies_and_the_size_flags_win_over_it() {
    let store = with_preset("for-sharing", None).unwrap();
    let request = sizes(&[]).unwrap().request(Some(&store));
    assert_eq!((request.width, request.height), (2048, 2048));
    assert_eq!(request.scale, None);
    assert!(!request.upscale && !request.high_quality && request.dialog);
    assert_eq!(store.get(&EXPORT_FORMAT), FileFormat::Jpeg);
    let profile = store.get(&export_settings::registry::EXPORT_PROFILE);
    assert_eq!(profile, export_settings::Profile::Srgb);
    let flags = sizes(&["--width", "1024", "--hq", "true"]).unwrap();
    let request = flags.request(Some(&store));
    assert_eq!((request.width, request.height), (1024, 2048));
    assert!(request.high_quality);
    let full = with_preset("Full size JPEG", None).unwrap();
    // A single limit given never upscales, the preset's other side left at 0.
    let one = sizes(&["--width", "8000", "--upscale", "true"]).unwrap();
    let request = one.request(Some(&full));
    assert_eq!((request.width, request.height), (8000, 0));
    assert!(request.upscale && !request.dialog);
    let request = sizes(&[]).unwrap().request(Some(&full));
    assert_eq!((request.width, request.height), (0, 0));
    // No preset: darktable-cli's flags, the settings' size left alone.
    let request = sizes(&[]).unwrap().request(None);
    assert_eq!((request.width, request.high_quality), (0, true));
}

/// `--preset NAME` takes a built-in by its id first, then the person's preset named
/// exactly NAME, then a built-in by its English name; none is an error naming the
/// presets there are, and one a newer Apertrust wrote is refused.
#[test]
fn a_preset_is_named_by_a_built_in_s_id_then_the_person_s_then_a_built_in_s_name() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let write = |name: &str, settings: &[(&str, &str)], version: u32| {
        let mut stored = presets::Stored::new(presets::Kind::Preset, name);
        stored.settings_tool = Some("export".to_owned());
        stored.settings = (settings.iter())
            .map(|(key, text)| (key.to_string(), text.to_string()))
            .collect();
        stored.version = version;
        let path = folder.join(format!("{}.appreset", presets::file_name(name)));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(path, stored.to_xml("0.1.0")).unwrap();
    };
    write("for-sharing", &[("export.size.width", "100")], 1);
    write("For sharing", &[("export.size.width", "300")], 1);
    write("Web", &[("export.format", "png")], 1);
    write("Later", &[], 2);
    let width = |name: &str| {
        let store = with_preset(name, Some(&folder)).unwrap();
        store.get(&export_settings::registry::EXPORT_SIZE_WIDTH)
    };
    // The id first, then the person's by exact name, before the built-in's name.
    assert_eq!(width("for-sharing"), 2048.0);
    assert_eq!(width("For sharing"), 300.0);
    assert_eq!(width("Full size JPEG"), 0.0);
    let web = with_preset("Web", Some(&folder)).unwrap();
    assert_eq!(web.get(&EXPORT_FORMAT), FileFormat::Png);
    let none = export_preset("web", Some(&folder)).unwrap_err().to_string();
    assert!(none.contains("for-sharing, full-size-jpeg"), "{none}");
    assert!(none.contains("Web"), "{none}");
    let later = export_preset("Later", Some(&folder))
        .unwrap_err()
        .to_string();
    assert!(later.contains("cannot apply"), "{later}");
    assert!(export_preset("Web", None).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// `--user-data-dir` and its aliases, apart or joined to the folder, before the command
/// or after it, the last given counting and named; a leading `~` is left to the folders,
/// which take it as the home folder in both forms.
#[test]
fn the_user_data_folder_is_named_by_any_of_its_flags_the_last_counting() {
    let parsed = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).expect("parsed");
        let flag = flag_named(&folders::FLAGS, args.iter().map(OsString::from));
        (cli.user_data_dir, flag)
    };
    for flag in folders::FLAGS {
        let joined = format!("{flag}=~/dev");
        for args in [
            ["apertrust-cli", flag, "~/dev", "gpu"].as_slice(),
            &["apertrust-cli", "gpu", &joined],
        ] {
            assert_eq!(
                parsed(args),
                (Some(PathBuf::from("~/dev")), flag),
                "{args:?}"
            );
        }
    }
    let last = [
        "apertrust-cli",
        "--configdir",
        "one",
        "gpu",
        "--user-data-dir=two",
    ];
    assert_eq!(parsed(&last), (Some("two".into()), "--user-data-dir"));
    let last = [
        "apertrust-cli",
        "--user-data-dir",
        "one",
        "--config-dir=two",
        "gpu",
    ];
    assert_eq!(parsed(&last), (Some("two".into()), "--config-dir"));
    // Past `--`, an argument names a file, never a flag.
    let past = [
        "apertrust-cli",
        "--configdir",
        "one",
        "info",
        "--",
        "--config-dir",
    ];
    assert_eq!(parsed(&past), (Some("one".into()), "--configdir"));
    // A flag without its folder is refused, so the platform's is never used for it.
    for args in [
        ["apertrust-cli", "gpu", "--user-data-dir"].as_slice(),
        &["apertrust-cli", "--configdir=", "gpu"],
    ] {
        assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
    }
    // None given: the variable's, then the platform's (`Folders::find`).
    assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
}

/// `--cache-dir` or darktable's `--cachedir`, apart or joined, before the command or
/// after it, the last counting and named; one without its folder is refused.
#[test]
fn the_cache_folder_is_named_by_its_flag_the_last_counting() {
    let parsed = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).expect("parsed");
        let flag = flag_named(&folders::CACHE_FLAGS, args.iter().map(OsString::from));
        (cli.cache_dir, flag)
    };
    let args = [
        "apertrust-cli",
        "--cache-dir",
        "one",
        "gpu",
        "--cachedir=two",
    ];
    assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cachedir"));
    let args = [
        "apertrust-cli",
        "--cachedir",
        "one",
        "gpu",
        "--cache-dir=two",
    ];
    assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cache-dir"));
    assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
    for args in [
        ["apertrust-cli", "gpu", "--cache-dir"].as_slice(),
        &["apertrust-cli", "--cachedir=", "gpu"],
    ] {
        assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
    }
}
