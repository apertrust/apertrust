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

//! A tool's ↺ ends the cursor on, whichever tool owns it (decision 124; `docs/cursors.md`,
//! What ends one): Crop's frame, Freehand rotation and White Balance's picker, each ended by
//! its own tool's reset and by another tool's, Select chosen; a reset of one of an Adjust
//! photo mode's own controls keeps it on.

use apertrust_tools::processing::crop::CROP;

use super::*;
use crate::crop::FRAME;

/// A cursor on, and the tool that owns it.
struct Case {
    /// What the case is, said by a failing assertion.
    name: &'static str,
    /// The tool that owns the photo mode.
    tool: &'static str,
    /// The photo mode.
    mode: PhotoModeRef,
    /// Its kind: Adjust or Pick.
    kind: PhotoModeKind,
    /// One of its tool's controls, for a control's reset.
    control: &'static str,
}

/// Crop's frame, Freehand rotation and White Balance's picker.
const CASES: [Case; 3] = [
    Case {
        name: "Crop's frame",
        tool: CROP,
        mode: FRAME,
        kind: PhotoModeKind::Adjust,
        control: "left",
    },
    Case {
        name: "Freehand rotation",
        tool: "rotate_and_perspective",
        mode: FREEHAND_ROTATION,
        kind: PhotoModeKind::Adjust,
        control: "rotation",
    },
    Case {
        name: "White Balance's picker",
        tool: "white_balance",
        mode: SPOT_PICKER,
        kind: PhotoModeKind::Pick,
        control: "temperature",
    },
];

/// The bench with a live photo and `case`'s photo mode on, as the session tells it for an
/// Adjust one and as its button turns it on for a picker, what the app sent so far looked
/// at.
fn on(case: &Case) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    harness.run();
    match case.kind {
        PhotoModeKind::Pick => spot_on(&mut harness),
        PhotoModeKind::Adjust => told(&mut harness, Some((case.mode, case.kind))),
    }
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_ne!(chosen, cursors::Cursor::SELECT, "{}: on", case.name);
    harness.state_mut().forget_sent();
    harness
}

/// `change` made as the Tools panel makes it, a frame drawn after it, and what it sent.
fn made(harness: &mut Harness<'static, Bench>, change: Change) -> Vec<Command> {
    let ctx = harness.ctx.clone();
    harness.state_mut().change(change, &ctx);
    harness.run();
    harness.state_mut().take_commands()
}

/// Whether `sent` turns the photo mode off before it resets `tool`.
fn off_before_reset(sent: &[Command], tool: &str) -> bool {
    let off = Command::PhotoMode(PhotoModeCommand::Off);
    let at = |wanted: &dyn Fn(&Command) -> bool| sent.iter().position(wanted);
    let off_at = at(&|c| *c == off);
    let reset_at = at(&|c| matches!(c, Command::ResetTool { tool: t } if t == tool));
    matches!((off_at, reset_at), (Some(off_at), Some(reset_at)) if off_at < reset_at)
}

/// The tool's own ↺ ends its cursor and chooses Select: the app sends `Off` before the
/// reset for an Adjust photo mode, as it does for another tool's write. A picker the session
/// turns off as its tool changes (held by the session's tests, `session/tests/pickers.rs`):
/// here the app, told so, says why its tool's reset ended it and chooses Select.
#[test]
fn a_tool_s_reset_ends_its_own_cursor() {
    for case in &CASES {
        let mut harness = on(case);
        let sent = made(&mut harness, Change::ResetTool { tool: case.tool });
        match case.kind {
            PhotoModeKind::Adjust => {
                assert!(
                    off_before_reset(&sent, case.tool),
                    "{}: {sent:?}",
                    case.name
                );
            }
            PhotoModeKind::Pick => {
                // The session's answer: the picker off through the reset.
                told(&mut harness, None);
                let turned = harness.state().shell.cursors.mode.turned().to_owned();
                assert_eq!(turned, "White Balance off: White Balance changed");
            }
        }
        let chosen = harness.state().shell.cursors.mode.chosen();
        assert_eq!(chosen, cursors::Cursor::SELECT, "{}", case.name);
    }
}

/// A reset of one of its own controls, as a double-click on its slider, keeps an Adjust
/// photo mode on: only the tool's ↺ ends it.
#[test]
fn a_reset_of_one_of_its_own_controls_keeps_an_adjust_photo_mode_on() {
    for case in CASES.iter().filter(|c| c.kind == PhotoModeKind::Adjust) {
        let mut harness = on(case);
        let reset = Change::Reset {
            tool: case.tool,
            control: case.control,
        };
        let sent = made(&mut harness, reset);
        let off = Command::PhotoMode(PhotoModeCommand::Off);
        assert!(!sent.contains(&off), "{}: {sent:?}", case.name);
        let reset =
            |c: &Command| matches!(c, Command::ResetControl { tool, .. } if tool == case.tool);
        assert!(sent.iter().any(reset), "{}: {sent:?}", case.name);
        let chosen = harness.state().shell.cursors.mode.chosen();
        assert_ne!(chosen, cursors::Cursor::SELECT, "{}", case.name);
    }
}

/// Another tool's ↺ still ends the cursor on, the app sending `Off` before the reset,
/// and chooses Select.
#[test]
fn another_tool_s_reset_ends_the_cursor_on() {
    for case in &CASES {
        let mut harness = on(case);
        let sent = made(&mut harness, Change::ResetTool { tool: "exposure" });
        assert!(
            off_before_reset(&sent, "exposure"),
            "{}: {sent:?}",
            case.name
        );
        let chosen = harness.state().shell.cursors.mode.chosen();
        assert_eq!(chosen, cursors::Cursor::SELECT, "{}", case.name);
    }
}
