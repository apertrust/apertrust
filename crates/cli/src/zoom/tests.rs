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

use super::*;

/// The drag's start is skipped only where its tool is on and its control at FROM: a tool
/// that is off holds FROM and renders nothing of it.
#[test]
fn the_drags_start_is_skipped_only_for_a_tool_on_at_from() {
    for (on, value, from, skipped) in [
        (true, Some(0.5), 0.5, true),
        (false, Some(0.5), 0.5, false),
        (true, Some(0.0), 0.5, false),
        (false, Some(0.0), 0.5, false),
        (true, None, 0.5, false),
        (false, None, 0.5, false),
    ] {
        assert_eq!(
            starts_at_from(on, value, from),
            skipped,
            "on {on}, at {value:?}, FROM {from}"
        );
    }
}

/// A drag that narrows the photo carries a zoom that started past Fit below it: what the
/// view renders follows the extent, the detail's scale above Fit and none at or below it,
/// and a drag that widens it again goes back.
#[test]
fn the_expected_render_follows_the_extent_across_fit() {
    let bounds = (1600, 1600);
    let view = View {
        scale: ViewScale::Factor(0.35),
        centre: [0.5, 0.5],
    };
    for (extent, expected) in [
        // The fitted scale, 1600 / 6720, is below 0.35: the detail at 0.35.
        ([6720, 4480], Some(0.35_f32)),
        // 0.35 is still above the fitted scale, 1600 / 5000.
        ([5000, 3333], Some(0.35_f32)),
        // Narrowed to 3360, whose fitted scale 0.476 is past 0.35: the fitted frame.
        ([3360, 2240], None),
        ([6720, 4480], Some(0.35_f32)),
    ] {
        assert_eq!(
            render_at(extent, bounds, &view),
            expected.map(f64::from),
            "{extent:?}"
        );
    }
}

/// `--change OPERATION.PARAM` with `--zoom` drags the one number control that sets the
/// parameter, of the tool that owns it, whatever the control's id; it refuses a parameter
/// no tool owns, one no number control or several set, and steps that change nothing.
#[test]
fn a_zoomed_drag_finds_the_control_that_sets_the_parameter() {
    for (change, found) in [
        (
            "ashift.rotation=0.5:3",
            Ok(("rotate_and_perspective", "rotation")),
        ),
        (
            "ashift.lensshift_v=0:0.5",
            Ok(("rotate_and_perspective", "lens_shift_vertical")),
        ),
        (
            "colorequal.white_level=0:1",
            Ok(("colour_equalizer", "white_point")),
        ),
        ("exposure.exposure=0:1", Ok(("exposure", "exposure"))),
        (
            "filmicrgb.contrast=1:2",
            Err("filmicrgb.contrast: no tool owns it"),
        ),
        (
            "ashift.orthocorr=0:50",
            Err("ashift.orthocorr: no number control of rotate_and_perspective sets it"),
        ),
        (
            "agx.curve_pivot_x=0.1:0.5",
            Err("agx.curve_pivot_x: 3 controls of dynamic_range set it"),
        ),
        ("ashift.rotation=1:1", Err("FROM and TO are the same")),
    ] {
        let drag = Drag::of(&drag::change(change).unwrap());
        match (drag, found) {
            (Ok(drag), Ok((tool, control))) => {
                assert_eq!((drag.tool.as_str(), drag.control.as_str()), (tool, control))
            }
            (Err(error), Err(said)) => {
                assert!(format!("{error:#}").contains(said), "{change}: {error:#}")
            }
            (drag, found) => panic!("{change}: {:?} for {found:?}", drag.err()),
        }
    }
}

/// The frame `--png` writes waits past one an operation's setup left pending (decision
/// 179): on a session whose operation defers its setup to a job that takes a while, the
/// photo's first frame is pending, and the frame taken is the exact one after it, which
/// the job's end brings with no command.
#[test]
fn the_settled_frame_waits_for_an_operation_s_setup() {
    use apertrust_engine::gpu::{GpuContext, GpuOptions};
    use apertrust_engine::session::testing::{self, Deferring};

    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return;
    };
    let deferring = Deferring::new();
    deferring.taking(Duration::from_millis(300));
    let (woken, wakes) = mpsc::channel();
    let operations = deferring.among(OPERATIONS);
    let session = testing::start(gpu, operations, TOOLS, "0.1.0", move || {
        let _ = woken.send(());
    });
    let mut client = Client {
        session,
        wakes,
        frame: None,
        frames: Vec::new(),
        exposure: None,
        dragged: None,
        enabled: std::collections::HashMap::new(),
        opened: false,
        view_only: false,
        viewed: 0,
        told: 0,
        file: PathBuf::from("a.ARW"),
        warned: notes::Warned::default(),
    };
    let folder = std::env::temp_dir().join(format!("apertrust-cli-settled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // The session's raws are synthetic, whatever the file holds.
    let photo = folder.join("a.ARW");
    std::fs::write(&photo, b"synthetic").unwrap();
    client.session.send(Command::Open(photo));
    let resize = client.session.send(Command::Resize {
        width: 400,
        height: 300,
    });
    let (settled, _) = client.settled(resize).unwrap();
    assert!(!settled.setup_pending);
    assert!(
        client
            .frames
            .first()
            .is_some_and(|(first, _)| first.setup_pending),
        "the first frame pending"
    );
    assert_eq!(deferring.runs(), 1);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}
