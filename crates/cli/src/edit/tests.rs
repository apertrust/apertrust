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

use apertrust_engine::edit::EditError;
use apertrust_plugin::Value;
use apertrust_tools::testing::Sample;
use apertrust_tools::{Base, ControlValue};
use clap::{CommandFactory, FromArgMatches};

use apertrust_tools::processing::dynamic_range::Method;

use super::*;
use crate::sidecar_edit::saved_edit;
use crate::testing::{Card, WITH_SAMPLE, apply, apply_on, flags, refusal};
use crate::{Cli, Command, OPERATIONS, TOOLS};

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
    for id in ["grain", "exposure", "highlight_reconstruction"] {
        enable(&mut edit, tools, id, false).unwrap();
    }
    let off = describe(&edit, OPERATIONS, tools);
    let expected: Vec<String> = ["highlight_reconstruction: off".to_owned()]
        .into_iter()
        .chain(on.iter().map(|line| {
            let (id, values) = line.split_once(": ").unwrap();
            format!("{id}: off, {values}")
        }))
        .collect();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(off, expected);
    // On again: the values it kept; a switched tool off at its defaults is no setting.
    for id in ["grain", "exposure", "highlight_reconstruction"] {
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
        OPERATIONS,
        WITH_SAMPLE,
        "sample.brightness",
        (
            &ImageContext::full(0, 0),
            &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
        ),
    )
    .unwrap();
    reset_control(
        &mut edit,
        OPERATIONS,
        WITH_SAMPLE,
        "sample.size",
        (
            &ImageContext::full(0, 0),
            &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
        ),
    )
    .unwrap();
    assert!(edit.is_empty());
    assert!(
        reset_control(
            &mut edit,
            OPERATIONS,
            WITH_SAMPLE,
            "sample.contrast",
            (
                &ImageContext::full(0, 0),
                &Base::new(OPERATIONS, &ImageContext::full(0, 0))
            )
        )
        .is_err()
    );
}

/// `--set` and `--reset` bring back inside its range a number their move of a range
/// leaves outside, in the same change, kept (decision 30): AgX's pivot reaches from
/// black to white relative exposure.
#[test]
fn set_and_reset_clamp_what_a_moved_range_leaves_outside() {
    use apertrust_tools::processing::dynamic_range::PIVOT;
    let pivot = |edit: &Edit| {
        let values = edit.tool("dynamic_range").unwrap();
        (values.number(PIVOT), values.mark(PIVOT))
    };
    // Black raised past the pivot at −5 EV.
    let mut edit = Edit::default();
    let raised = flags(
        &[
            "dynamic_range.agx_subject_exposure=-5",
            "dynamic_range.agx_black_point=-4",
        ],
        &[],
    );
    apply(&mut edit, &raised, OPERATIONS, TOOLS).unwrap();
    assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
    // Black reset from −15 EV to its default of −10, past the pivot at −12.
    let mut edit = Edit::default();
    let lowered = flags(
        &[
            "dynamic_range.agx_black_point=-15",
            "dynamic_range.agx_subject_exposure=-12",
        ],
        &[],
    );
    apply(&mut edit, &lowered, OPERATIONS, TOOLS).unwrap();
    edit.keep(edit::tool(TOOLS, "dynamic_range").unwrap(), PIVOT, false)
        .unwrap();
    let image = ImageContext::full(0, 0);
    reset_control(
        &mut edit,
        OPERATIONS,
        TOOLS,
        "dynamic_range.agx_black_point",
        (&image, &Base::new(OPERATIONS, &image)),
    )
    .unwrap();
    assert_eq!(pivot(&edit), (Some(-10.0), Some(Mark::Kept)));
}

/// `--set` and `--reset` run the tool's follow writes, as the session's `SetControl` and
/// `ResetControl` do (decision 27): Rotate and Perspective's rotation refits the margins
/// its crop fit gives, which its reset makes full again, each change one step of the tool.
#[test]
fn set_and_reset_run_the_tool_s_follow_writes() {
    use apertrust_engine::history::{Change, Wrote};
    use apertrust_tools::processing::rotate_and_perspective::{
        MARGINS, ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
    };

    let image = apertrust_tools::testing::image();
    let mut edit = Edit::default();
    let rotated = flags(&["rotate_and_perspective.rotation=2"], &[]);
    apply_on(&mut edit, &rotated, OPERATIONS, TOOLS, &image).unwrap();
    let values = edit.tool(ROTATE_AND_PERSPECTIVE).unwrap();
    let margins = MARGINS.map(|id| values.number(id).unwrap_or(f32::NAN));
    let mut every = RotateAndPerspective.defaults(&image, &Base::new(OPERATIONS, &image));
    every.set("rotation", ControlValue::Number(2.0));
    let fit = RotateAndPerspective.follow("rotation", &every, &image);
    assert_eq!(margins, MARGINS.map(|id| fit.number(id)), "{margins:?}");
    assert!(margins[0] > 0.0 && margins[1] < 1.0, "{margins:?}");
    assert!(MARGINS.iter().all(|id| values.mark(id) == Some(Mark::Kept)));
    let wrote = [Wrote::Tool(ROTATE_AND_PERSPECTIVE.to_owned())];
    assert_eq!(Change::between(&Edit::default(), &edit, &wrote).len(), 1);

    let set = edit.clone();
    reset_control(
        &mut edit,
        OPERATIONS,
        TOOLS,
        "rotate_and_perspective.rotation",
        (&image, &Base::new(OPERATIONS, &image)),
    )
    .unwrap();
    // The fit of no rotation, full but for float error, as the session's reset leaves it.
    let values = edit.tool(ROTATE_AND_PERSPECTIVE).unwrap();
    assert_eq!(values.get("rotation"), None);
    let full = MARGINS.map(|id| (values.number(id)).is_none_or(|m| m < 1e-6 || m > 1.0 - 1e-6));
    assert_eq!(full, [true; 4], "{values:?}");
    assert_eq!(Change::between(&set, &edit, &wrote).len(), 1);
}

/// `--set crop.left=10` writes the left margin, kept, turning Crop on; at −1:−1, freehand,
/// no follow write moves another; and an export plans the window it keeps, its left edge
/// a tenth of the way in, the photo 90 % as wide.
#[test]
fn set_crop_s_left_margin_writes_it_and_the_export_keeps_the_window() {
    use apertrust_tools::processing::crop::CROP;
    let image = apertrust_tools::testing::image();
    let mut edit = Edit::default();
    let left = flags(&["crop.left=10"], &[]);
    apply_on(&mut edit, &left, OPERATIONS, TOOLS, &image).unwrap();
    let values = edit.tool(CROP).unwrap();
    assert_eq!(values.number("left"), Some(10.0));
    assert_eq!(values.mark("left"), Some(Mark::Kept));
    assert_eq!(values.values().count(), 1, "{values:?}");
    let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap();
    let crop = instances.iter().find(|i| i.operation.manifest().id == CROP);
    let params = &crop.expect("crop planned").params;
    assert_eq!(params.get("cx"), Some(Value::Float(0.1)));
    let extent = apertrust_engine::pipeline::extent(&instances, &image).unwrap();
    let width = (image.width as f32 * 0.9) as u32;
    assert_eq!(extent, [width, image.height]);
}

/// `--set` and `--reset` of a control of each tool with follow writes write the control,
/// then its follow writes, then bring the numbers inside their ranges, the order the
/// session's `SetControl` and `ResetControl` take.
#[test]
fn set_and_reset_write_the_control_then_its_follows_then_clamp() {
    let image = apertrust_tools::testing::image();
    // `Engine::apply_command`'s `SetControl` and `ResetControl` arms, on the tool's image
    // as the session hands it, with `change_holding`'s clamp: write, follow, clamp.
    let session = |edit: &mut Edit, set: Option<ControlValue>, tool: &str, control: &str| {
        let tool = edit::tool(TOOLS, tool).unwrap();
        let staged = &apertrust_engine::session::for_tool(
            tool,
            edit,
            TOOLS,
            OPERATIONS,
            &image,
            &Base::new(OPERATIONS, &image),
        );
        let before = edit.clone();
        match set {
            Some(value) => edit
                .set_control(tool, control, value, staged, &Base::new(OPERATIONS, staged))
                .unwrap(),
            None => edit.reset_control(tool, control).unwrap(),
        }
        edit.follow(
            &before,
            tool,
            edit::written(tool, control),
            staged,
            &Base::new(OPERATIONS, staged),
        )
        .unwrap();
        edit.clamp(&before, TOOLS, &image, &Base::new(OPERATIONS, &image))
            .unwrap();
    };
    let number = ControlValue::Number;
    for (flag, value) in [
        ("rotate_and_perspective.rotation=2", number(2.0)),
        (
            "rotate_and_perspective.lens_shift_vertical=0.3",
            number(0.3),
        ),
        ("white_balance.red=1.5", number(1.5)),
        ("colour_calibration.light=tungsten", ControlValue::Choice(1)),
        (
            "colour_calibration.light=black_body",
            ControlValue::Choice(6),
        ),
        ("colour_calibration.x=0.35", number(0.35)),
    ] {
        let (target, _) = flag.split_once('=').unwrap();
        let (tool, control) = target.split_once('.').unwrap();
        let mut cli = Edit::default();
        apply_on(&mut cli, &flags(&[flag], &[]), OPERATIONS, TOOLS, &image).unwrap();
        let mut expected = Edit::default();
        session(&mut expected, Some(value), tool, control);
        assert_eq!(cli, expected, "--set {flag}");
        // A follow wrote another control too.
        assert!(cli.tool(tool).unwrap().values().count() > 1, "--set {flag}");
        reset_control(
            &mut cli,
            OPERATIONS,
            TOOLS,
            target,
            (&image, &Base::new(OPERATIONS, &image)),
        )
        .unwrap();
        session(&mut expected, None, tool, control);
        assert_eq!(cli, expected, "--reset {target}");
    }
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
        OPERATIONS,
        TOOLS,
        "exposure.exposure",
        (
            &ImageContext::full(0, 0),
            &Base::new(OPERATIONS, &ImageContext::full(0, 0)),
        ),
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
                tone_mapper: Method::Agx,
            },
            OPERATIONS,
            WITH_SAMPLE,
        )
    };
    run(&["sample.grain=40"], &["exposure.black=0.01"], &[], false).unwrap();
    // A choice's options are the photo's (decision 30), so setting one reads the raw's
    // metadata, which this file has not: refused, the saved edit as it was.
    let refused = run(&["sample.size=fine"], &[], &[], false).unwrap_err();
    assert!(
        format!("{refused:#}").contains("for its options"),
        "{refused:#}"
    );
    run(&["sample.brightness=0.5"], &[], &[], false).unwrap();
    let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE, Method::Agx).unwrap();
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
        saved_edit(&photo, OPERATIONS, WITH_SAMPLE, Method::Agx)
            .unwrap()
            .0
            .tool("sample")
            .unwrap()
            .get("grain")
            .is_none()
    );
    run(&[], &[], &[], true).unwrap();
    assert!(
        saved_edit(&photo, OPERATIONS, WITH_SAMPLE, Method::Agx)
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
        tone_mapper: Method::Agx,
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
        tone_mapper: Method::Agx,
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

/// A photo on a camera card is refused whatever the flags, saying so, and nothing is
/// written beside it (decision 85).
#[test]
fn the_edit_command_refuses_a_photo_on_a_camera_card_and_writes_nothing() {
    let card = Card::new("edit");
    let before = card.files();
    for (sets, clear) in [(&["sample.grain=10"][..], false), (&[], true)] {
        let refused = edit(
            &card.photo(),
            EditArgs {
                flags: &flags(sets, &[]),
                note: None,
                resets: &[],
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear,
                order: FlagOrder::default(),
                tone_mapper: Method::Agx,
            },
            OPERATIONS,
            WITH_SAMPLE,
        )
        .unwrap_err();
        let view_only = refused
            .downcast_ref::<sidecar::ViewOnly>()
            .expect("refused as on a card");
        assert_eq!(
            view_only.reason,
            sidecar::Reason::Card("EOS_DIGITAL".to_owned())
        );
        assert!(
            format!("{refused:#}").contains("EOS_DIGITAL is a camera card"),
            "{refused:#}"
        );
        assert_eq!(card.files(), before);
    }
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
            &Base::new(OPERATIONS, &apertrust_tools::testing::image()),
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
                tone_mapper: Method::Agx,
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
    let (saved, newer) = saved_edit(&photo, OPERATIONS, WITH_SAMPLE, Method::Agx).unwrap();
    assert_eq!(saved, grainy);
    assert!(newer);
    std::fs::remove_dir_all(&directory).unwrap();
}

/// The first `edit` of a photo with no `.apxmp` copies in darktable's rating and colour
/// labels from its `.xmp`, each with a clock, as the app's first write does (decisions 51
/// and 110); once the photo has an `.apxmp`, the `.xmp` is never read again.
#[test]
fn the_edit_command_s_first_write_copies_darktable_s_rating_and_labels_in() {
    use apertrust_library::Rating;
    let directory =
        std::env::temp_dir().join(format!("apertrust-cli-darktable-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let photo = directory.join("IMG.ARW");
    std::fs::write(&photo, b"not read").unwrap();
    // darktable's own sidecar, its rating and its labels by darktable's numbers.
    let darktable = |rating: i32, labels: &[u8]| {
        let items: String = (labels.iter())
            .map(|label| format!("<rdf:li>{label}</rdf:li>"))
            .collect();
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:darktable="http://darktable.sf.net/" xmp:Rating="{rating}"><darktable:colorlabels><rdf:Seq>{items}</rdf:Seq></darktable:colorlabels></rdf:Description></rdf:RDF></x:xmpmeta>"#
        )
    };
    let xmp = apertrust_library::darktable::path_for(&photo);
    // Three stars, red and blue.
    std::fs::write(&xmp, darktable(3, &[0, 3])).unwrap();
    let run = |set: &str| {
        edit(
            &photo,
            EditArgs {
                flags: &flags(&[set], &[]),
                note: None,
                resets: &[],
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear: false,
                order: FlagOrder::default(),
                tone_mapper: Method::Agx,
            },
            OPERATIONS,
            WITH_SAMPLE,
        )
        .unwrap();
    };
    let fields = || {
        let path = sidecar::path_for(&photo);
        let loaded = sidecar::read(&path, OPERATIONS, WITH_SAMPLE, &[]).unwrap();
        loaded.file.copies.first().unwrap().fields.clone()
    };
    run("sample.grain=40");
    let first = fields();
    let three_red_and_blue = Rating {
        stars: 3,
        rejected: false,
        labels: 0b1001,
    };
    assert_eq!(Rating::of(&first), three_red_and_blue);
    assert!(first.iter().all(|entry| entry.clock.is_some()), "{first:?}");
    // darktable's sidecar changed since, a reject in yellow: the next write keeps the
    // `.apxmp`'s own.
    std::fs::write(&xmp, darktable(-1, &[1])).unwrap();
    run("sample.grain=50");
    assert_eq!(fields(), first);
    std::fs::remove_dir_all(&directory).unwrap();
}

/// `--clear` goes back to a new photo's edit on the Default tone mapper's method, AgX's or
/// Sigmoid's, whatever method the saved edit held, as the session's Reset does.
#[test]
fn clear_starts_on_the_default_tone_mapper_s_method() {
    use apertrust_tools::processing::dynamic_range::{DYNAMIC_RANGE, DynamicRange, METHOD, chosen};
    let tools: &[&dyn ProcessingTool] = &[&Sample, &DynamicRange];
    let directory =
        std::env::temp_dir().join(format!("apertrust-cli-edit-clear-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let settings = [
        (Method::Agx, Method::Sigmoid, "agx"),
        (Method::Sigmoid, Method::Agx, "sigmoid"),
    ];
    for (setting, held, id) in settings {
        let photo = directory.join(format!("IMG-{id}.ARW"));
        std::fs::write(&photo, b"not read").unwrap();
        let run = |sets: &[&str], clear, tone_mapper| {
            edit(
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
                    tone_mapper,
                },
                OPERATIONS,
                tools,
            )
            .unwrap();
        };
        let method = || {
            let (saved, _) = saved_edit(&photo, OPERATIONS, tools, setting).unwrap();
            chosen(saved.tool(DYNAMIC_RANGE).and_then(|v| v.choice(METHOD)))
        };
        // Edited on the other method, then cleared under the setting.
        run(&["sample.grain=40"], false, held);
        assert_ne!(method(), id);
        run(&[], true, setting);
        assert_eq!(method(), id);
        // Cleared twice, the second time under the other method, which moves Dynamic Range
        // alone: still one Reset step first, as the session's Reset makes.
        let photo = directory.join(format!("IMG-{id}-twice.ARW"));
        std::fs::write(&photo, b"not read").unwrap();
        let clear = |sets: &[&str], clear, tone_mapper| {
            let args = EditArgs {
                flags: &flags(sets, &[]),
                note: None,
                resets: &[],
                param_resets: &[],
                enables: &[],
                disables: &[],
                clear,
                order: FlagOrder::default(),
                tone_mapper,
            };
            edit(&photo, args, OPERATIONS, TOOLS).unwrap();
        };
        let path = sidecar::path_for(&photo);
        let read = || sidecar::read(&path, OPERATIONS, TOOLS, &[]).unwrap().log;
        clear(&["exposure.exposure=1"], false, held);
        clear(&[], true, held);
        let before = read().steps().len();
        clear(&[], true, setting);
        let log = read();
        assert!(log.steps().len() > before);
        assert_eq!(log.steps()[before].note, Some(Note::reset()));
    }
    std::fs::remove_dir_all(&directory).unwrap();
}
