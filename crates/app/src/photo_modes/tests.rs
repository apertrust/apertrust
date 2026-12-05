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

use apertrust_engine::session::{
    PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef, PickKeys,
};

use super::{Mirror, On, adjusts, kind};

const SPOT: PhotoModeRef = PhotoModeRef::Tool {
    tool: "temperature",
    mode: "spot",
};
const STRAIGHTEN: PhotoModeRef = PhotoModeRef::Tool {
    tool: "ashift",
    mode: "straighten",
};

fn told(mode: PhotoModeRef, kind: PhotoModeKind) -> Option<PhotoModeOn> {
    Some(PhotoModeOn {
        mode,
        kind,
        marks: Vec::new(),
    })
}

fn on(command: PhotoModeRef) -> PhotoModeCommand {
    PhotoModeCommand::On {
        mode: command,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    }
}

/// A photo mode's kind is its tool's declaration's: Straighten an Adjust photo mode, a
/// picker or anything the tools do not declare a picker.
#[test]
fn a_photo_mode_s_kind_is_its_declaration_s() {
    let tools = apertrust_tools::TOOLS;
    assert_eq!(kind(tools, STRAIGHTEN), PhotoModeKind::Adjust);
    assert_eq!(kind(tools, SPOT), PhotoModeKind::Pick);
    assert_eq!(kind(tools, PhotoModeRef::ColourPicker), PhotoModeKind::Pick);
    assert!(adjusts(tools, STRAIGHTEN));
    assert!(!adjusts(tools, SPOT));
}

/// What the app asked shows at once, until a fact through its command answers it, or it
/// is refused; the session's fact then shows, an older one dropped.
#[test]
fn what_the_app_asked_shows_until_the_session_answers() {
    let tools = apertrust_tools::TOOLS;
    let mut mirror = Mirror::default();
    assert_eq!(mirror.active(), None);
    mirror.sent(3, &on(STRAIGHTEN), tools);
    let straighten = On {
        mode: STRAIGHTEN,
        kind: PhotoModeKind::Adjust,
    };
    assert_eq!((mirror.on(), mirror.through()), (Some(straighten), Some(3)));
    // A fact through an earlier command leaves what was asked showing.
    mirror.apply(2, None);
    assert_eq!(mirror.on(), Some(straighten));
    mirror.apply(3, told(STRAIGHTEN, PhotoModeKind::Adjust));
    assert_eq!((mirror.on(), mirror.through()), (Some(straighten), Some(3)));
    // `Off` refused: the fact shows again.
    mirror.sent(4, &PhotoModeCommand::Off, tools);
    assert_eq!(mirror.active(), None);
    mirror.refused(4);
    assert_eq!(mirror.active(), Some(STRAIGHTEN));
    // A script's picker, then an older fact, dropped.
    mirror.apply(6, told(SPOT, PhotoModeKind::Pick));
    assert_eq!(mirror.active(), Some(SPOT));
    mirror.apply(5, None);
    assert_eq!((mirror.active(), mirror.through()), (Some(SPOT), Some(6)));
    // A picker's moves ask nothing of it.
    mirror.sent(7, &PhotoModeCommand::Reset, tools);
    assert_eq!(mirror.through(), Some(6));
}

/// Leaving the photo takes a picker on with it, asked or told, and leaves an Adjust
/// photo mode on (decision 124).
#[test]
fn leaving_the_photo_ends_a_picker_and_keeps_an_adjust_photo_mode() {
    let tools = apertrust_tools::TOOLS;
    let mut mirror = Mirror::default();
    mirror.apply(1, told(SPOT, PhotoModeKind::Pick));
    mirror.left_photo();
    assert_eq!(mirror.active(), None);
    mirror.sent(2, &on(SPOT), tools);
    mirror.left_photo();
    assert_eq!(mirror.active(), None);
    mirror.apply(3, told(STRAIGHTEN, PhotoModeKind::Adjust));
    mirror.left_photo();
    assert_eq!(mirror.active(), Some(STRAIGHTEN));
    mirror.sent(4, &on(STRAIGHTEN), tools);
    mirror.left_photo();
    assert_eq!(mirror.active(), Some(STRAIGHTEN));
}
