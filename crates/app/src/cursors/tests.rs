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

/// The built-in registry: Select, then Pick with White Balance's cursor before
/// Exposure's two, Colour Calibration's and Colour Balance's four hue pickers', in
/// tone order, and the Tone Equalizer's Adjust on the photo, which reads, then
/// Crop with Crop's, and Geometry with Freehand rotation's and Straighten's.
#[test]
fn the_registry_holds_phase_2_s_groups_in_the_well_s_order() {
    let groups: Vec<(CursorGroup, Vec<Cursor>)> = (registry().groups().iter())
        .map(|g| (g.group, g.cursors.iter().map(|e| e.cursor).collect()))
        .collect();
    let tool = |tool, id| Cursor {
        owner: Owner::Tool(tool),
        id,
    };
    assert_eq!(
        groups,
        vec![
            (CursorGroup::Select, vec![Cursor::SELECT]),
            (
                CursorGroup::Pick,
                vec![
                    tool("white_balance", "spot"),
                    tool("exposure", "exposure"),
                    tool("exposure", "reference"),
                    tool("colour_calibration", "light"),
                    tool("colour_balance", "global_hue"),
                    tool("colour_balance", "shadows_hue"),
                    tool("colour_balance", "mid_tones_hue"),
                    tool("colour_balance", "highlights_hue"),
                    tool("tone_equalizer", "adjust_on_the_photo"),
                ]
            ),
            (CursorGroup::Crop, vec![tool("crop", "crop")]),
            (
                CursorGroup::Geometry,
                vec![
                    tool("rotate_and_perspective", "freehand_rotation"),
                    tool("rotate_and_perspective", "straighten"),
                    tool("orientation", "rotate_90_anticlockwise"),
                    tool("orientation", "rotate_90_clockwise"),
                    tool("orientation", "flip_horizontally"),
                    tool("orientation", "flip_vertically"),
                ]
            ),
        ]
    );
}

/// A cursor declared twice by one owner, a key on two cursors, also where the keys are one
/// press on a platform, and a group's settings declared twice are refused.
#[test]
fn the_registry_refuses_what_does_not_hold_together() {
    struct Twice;
    impl CursorOwner for Twice {
        fn cursors(&self) -> &'static [CursorDef] {
            &[SELECT]
        }
        fn ready(&self, _: &str, _: &Context) -> Result<(), String> {
            Ok(())
        }
    }
    let refused = Registry::new(&[&AppCursors, &Twice], &[]).err();
    assert_eq!(refused, Some(RegistryError::Duplicate(Cursor::SELECT)));
    struct OnK;
    impl CursorOwner for OnK {
        fn cursors(&self) -> &'static [CursorDef] {
            const K: CursorDef = CursorDef {
                id: "other",
                key: Some("K"),
                ..SELECT
            };
            &[K]
        }
        fn ready(&self, _: &str, _: &Context) -> Result<(), String> {
            Ok(())
        }
    }
    let refused = Registry::new(&[&OnK], apertrust_tools::TOOLS).err();
    assert_eq!(refused, Some(RegistryError::Key("K")));
    // Two keys that are one press on a platform are on two cursors: a Mac's Control+E and
    // Cmd+E, one key off the Mac.
    struct OnControlE;
    impl CursorOwner for OnControlE {
        fn cursors(&self) -> &'static [CursorDef] {
            const CONTROL: CursorDef = CursorDef {
                id: "control",
                key: Some("Meta+E"),
                ..SELECT
            };
            const COMMAND: CursorDef = CursorDef {
                id: "command",
                key: Some("Ctrl+E"),
                ..SELECT
            };
            &[CONTROL, COMMAND]
        }
        fn ready(&self, _: &str, _: &Context) -> Result<(), String> {
            Ok(())
        }
    }
    let refused = Registry::new(&[&OnControlE], &[]).err();
    assert_eq!(refused, Some(RegistryError::Key("Ctrl+E")));
    struct Settings;
    impl CursorOwner for Settings {
        fn cursors(&self) -> &'static [CursorDef] {
            &[]
        }
        fn groups(&self) -> &'static [CursorGroupDef] {
            &[CursorGroupDef {
                group: CursorGroup::Pick,
                settings: &[],
            }]
        }
        fn ready(&self, _: &str, _: &Context) -> Result<(), String> {
            Ok(())
        }
    }
    let refused = Registry::new(&[&Settings, &Settings], &[]).err();
    assert_eq!(refused, Some(RegistryError::Settings(CursorGroup::Pick)));
}

/// Select at start, each group's first active; a cursor chosen becomes its group's
/// active one and stays; A held pans over a picker and gives it the photo back on release.
#[test]
fn the_mode_starts_at_select_and_keeps_each_group_s_active_cursor() {
    let mut mode = Mode::new();
    assert_eq!(mode.chosen(), Cursor::SELECT);
    let exposure = Cursor {
        owner: Owner::Tool("exposure"),
        id: "exposure",
    };
    assert_eq!(mode.active(CursorGroup::Pick), Some(spot()));
    mode.follow(Some(EXPOSURE_PICKER), Some(1), None);
    assert_eq!(mode.chosen(), exposure);
    assert_eq!(mode.active(CursorGroup::Pick), Some(exposure));
    mode.choose(Cursor::SELECT);
    assert_eq!(mode.active(CursorGroup::Pick), Some(exposure));
    mode.hold_pan(true);
    let pick = Some(PhotoModeKind::Pick);
    assert!(matches!(mode.press(pick), Press::Pan));
    assert_eq!(mode.chosen(), Cursor::SELECT);
    mode.hold_pan(false);
    assert!(matches!(mode.press(pick), Press::Picker));
    // A cursor no owner declares changes nothing.
    mode.choose(Cursor {
        owner: Owner::App,
        id: "brush",
    });
    assert_eq!(mode.chosen(), Cursor::SELECT);
}

/// A picker cursor chosen, by its face, its list item or its key, asks for its picker
/// on, as its button's `On` does, once, and is chosen only as the picker turns on; one
/// whose picker is on already asks for nothing, which leaves it on; another cursor
/// chosen after it in the same frame asks for none.
#[test]
fn a_picker_cursor_chosen_asks_for_its_picker_on() {
    let mut mode = Mode::new();
    mode.choose(spot());
    assert_eq!(
        mode.chosen(),
        Cursor::SELECT,
        "chosen as its picker turns on"
    );
    assert!(!mode.ends(None));
    assert_eq!(mode.asked_mode(None), Some(SPOT_PICKER));
    assert_eq!(mode.asked_mode(None), None, "asked once");
    mode.follow(Some(SPOT_PICKER), Some(1), None);
    assert_eq!(mode.chosen(), spot());
    // Chosen again while its picker is on: left on.
    mode.choose(spot());
    assert_eq!(mode.asked_mode(Some(SPOT_PICKER)), None);
    assert!(!mode.ends(Some(SPOT_PICKER)));
    // Another picker's cursor, from White Balance's: that picker, its own `On` turning
    // White Balance's off in the session, so nothing ends it first.
    let exposure = Cursor {
        owner: Owner::Tool("exposure"),
        id: "exposure",
    };
    mode.choose(exposure);
    assert!(!mode.ends(Some(SPOT_PICKER)));
    assert_eq!(mode.asked_mode(Some(SPOT_PICKER)), Some(EXPOSURE_PICKER));
    // Select after it in the same frame: Select, ending the picker, and no picker turned on.
    mode.choose(exposure);
    mode.choose(Cursor::SELECT);
    assert_eq!(mode.asked_mode(Some(SPOT_PICKER)), None);
    assert!(mode.ends(Some(SPOT_PICKER)));
}

/// Who takes a press on the photo: A held pans, over a photo mode too; a picker on, or an
/// Adjust photo mode that takes a gesture, from every cursor; otherwise an action's cursor
/// chosen runs its action on a click, its drag panning, and with any other cursor a drag
/// pans.
#[test]
fn a_photo_mode_on_takes_the_photo_else_a_drag_pans() {
    let (pick, adjust) = (Some(PhotoModeKind::Pick), Some(PhotoModeKind::Adjust));
    let freehand_rotation = Cursor {
        owner: Owner::Tool("rotate_and_perspective"),
        id: "freehand_rotation",
    };
    let turn = Cursor {
        owner: Owner::Tool("orientation"),
        id: "rotate_90_clockwise",
    };
    let cases = [
        (Cursor::SELECT, false, None, "pan"),
        (turn, false, None, "action"),
        (turn, true, None, "pan"),
        (turn, false, pick, "picker"),
        (turn, false, adjust, "adjust"),
        (Cursor::SELECT, true, None, "pan"),
        (Cursor::SELECT, false, pick, "picker"),
        (spot(), false, pick, "picker"),
        (spot(), true, pick, "pan"),
        (freehand_rotation, false, adjust, "adjust"),
        (freehand_rotation, true, adjust, "pan"),
        (Cursor::SELECT, false, adjust, "adjust"),
    ];
    for (chosen, held, on, takes) in cases {
        let mut mode = Mode::new();
        mode.choose(chosen);
        if chosen == spot() {
            mode.follow(Some(SPOT_PICKER), Some(1), None);
        }
        if chosen == freehand_rotation {
            let on = PhotoModeRef::Tool {
                tool: "rotate_and_perspective",
                mode: "freehand_rotation",
            };
            mode.follow(Some(on), Some(1), None);
        }
        assert_eq!(mode.chosen(), chosen);
        mode.hold_pan(held);
        let press = mode.press(on);
        let found = match press {
            Press::Picker => "picker",
            Press::Adjust => "adjust",
            Press::Action {
                tool,
                action,
                cursor,
            } => {
                assert_eq!((tool, action, cursor), ("orientation", turn.id, turn));
                "action"
            }
            Press::Pan => "pan",
        };
        assert_eq!(found, takes, "{chosen:?}, A held {held}, {on:?} on");
        assert_eq!(
            press.pans(),
            matches!(takes, "pan" | "action"),
            "{chosen:?}"
        );
    }
}

/// A picker cursor is named, in the well, as its picker is on the photo's area or point
/// (`pickers::label`), in every language; Colour Balance's four hue pickers each by their
/// own, in tone order, and the Tone Equalizer's cursor, no picker's, by its tool.
#[test]
fn a_picker_cursor_is_named_as_its_picker_is_on_the_photo() {
    use apertrust_ui::Locale;
    let settings = ToolSettings::new();
    for locale in Locale::ALL {
        let words = Translator::new(locale);
        let cx = Context {
            why: None,
            hidden: None,
            refused: &[],
            settings: &settings,
            photo: None,
            words: &words,
            os: egui::os::OperatingSystem::Nix,
        };
        let mut pickers_named = 0;
        for entry in registry().entries() {
            let (Owner::Tool(tool), Some(mode)) = (entry.cursor.owner, entry.mode) else {
                continue;
            };
            let found = apertrust_tools::TOOLS
                .iter()
                .find(|t| t.definition().tool.id == tool);
            let definition = found.expect("a tool").definition();
            if definition.picker(mode).is_none() {
                // A Pick cursor that is no picker's, the Tone Equalizer's Adjust on the
                // photo, is its tool's title in the well; its page's button keeps its own.
                if entry.def.group == CursorGroup::Pick {
                    let (name, _) = words_of(entry, &cx, egui::os::OperatingSystem::Nix);
                    assert_eq!(name, words.text(&apertrust_tools::messages::title(tool)));
                    let button = apertrust_tools::messages::cursor(tool, entry.cursor.id);
                    assert_ne!(words.text(&button), name, "{locale:?} {tool}");
                }
                continue;
            }
            let (name, _) = words_of(entry, &cx, egui::os::OperatingSystem::Nix);
            assert_eq!(
                name,
                crate::pickers::label(&words, definition, mode),
                "{locale:?} {tool} {mode}"
            );
            pickers_named += 1;
        }
        assert_eq!(pickers_named, 8, "{locale:?}");
    }
    let words = Translator::new(Locale::EnGb);
    let cx = Context {
        why: None,
        hidden: None,
        refused: &[],
        settings: &settings,
        photo: None,
        words: &words,
        os: egui::os::OperatingSystem::Nix,
    };
    let names: Vec<String> = (registry().groups().iter())
        .flat_map(|group| group.cursors.iter())
        .map(|entry| words_of(entry, &cx, egui::os::OperatingSystem::Nix).0)
        .collect();
    let [
        _select,
        white_balance,
        exposure,
        reference,
        colour_calibration,
        global,
        shadows,
        mid_tones,
        highlights,
        tone_equalizer,
        ..,
    ] = &names[..]
    else {
        panic!("{names:?}");
    };
    // The button on the Tone Equalizer's page, named by the cursor's message, keeps it.
    assert_eq!(
        words.text(&apertrust_tools::messages::cursor(
            "tone_equalizer",
            "adjust_on_the_photo"
        )),
        "Adjust on the photo"
    );
    // Rotate and Perspective's and Crop's cursors keep their own messages.
    assert!(names.iter().any(|name| name == "Freehand rotation"));
    assert!(names.iter().any(|name| name == "Straighten"));
    assert!(names.iter().any(|name| name == "Crop"));
    assert_eq!(
        [
            white_balance,
            exposure,
            reference,
            colour_calibration,
            global,
            shadows,
            mid_tones,
            highlights,
            tone_equalizer,
        ],
        [
            "White Balance",
            "Exposure",
            "Exposure · Reference",
            "Colour Calibration · Light from an area",
            "Colour Balance · Global hue",
            "Colour Balance · Shadows hue",
            "Colour Balance · Mid-tones hue",
            "Colour Balance · Highlights hue",
            "Tone Equalizer",
        ]
    );
}

/// A picker cursor cannot act, saying why, while the photo takes no pick, while its
/// tool is hidden from the view, for Exposure's, toward a reference with
/// none set, for its reference's, while `--conf` gives the reference, and for one its tool
/// refuses on the values shown; Select always can.
#[test]
fn a_picker_cursor_says_why_it_cannot_act() {
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let settings = ToolSettings::new();
    let cx = |why, hidden, settings| Context {
        why,
        hidden,
        refused: &[],
        settings,
        photo: None,
        words: &words,
        os: egui::os::OperatingSystem::Nix,
    };
    let entry = |id| *registry().entries().find(|e| e.cursor.id == id).unwrap();
    let (spot, exposure) = (entry("spot"), entry("exposure"));
    assert_eq!(ready(&spot, &cx(None, None, &settings)), Ok(()));
    assert_eq!(
        ready(&spot, &cx(Some("Opening IMG_2041…"), None, &settings)),
        Err("Opening IMG_2041…".to_owned())
    );
    assert_eq!(
        ready(&spot, &cx(None, Some("white_balance"), &settings)),
        Err("White Balance hidden".to_owned())
    );
    assert_eq!(
        ready(&exposure, &cx(None, Some("white_balance"), &settings)),
        Ok(())
    );
    // A picker its tool refuses on the values shown says why, the others unchanged.
    let refused = [(
        "white_balance",
        "spot",
        "Set in Colour Calibration".to_owned(),
    )];
    let refusing = Context {
        refused: &refused,
        ..cx(None, None, &settings)
    };
    assert_eq!(
        ready(&spot, &refusing),
        Err("Set in Colour Calibration".to_owned())
    );
    assert_eq!(ready(&exposure, &refusing), Ok(()));
    let mut reference = ToolSettings::new();
    let target = apertrust_tools::processing::exposure::PickerTarget::Reference;
    let at =
        <apertrust_tools::processing::exposure::PickerTarget as apertrust_base::settings::Choice>::OPTIONS
            .iter()
            .position(|(option, _)| *option == target)
            .unwrap();
    reference.set("exposure", "picker_target", ControlValue::Choice(at as u32));
    let why = ready(&exposure, &cx(None, None, &reference)).unwrap_err();
    assert_eq!(
        why,
        "Set a reference first, with the picker on the Reference row"
    );
    // The reference's own cursor can always turn its picker on, but where `--conf`
    // gives the reference, which keeps its row's button disabled for the run.
    let reference_cursor = entry("reference");
    assert_eq!(
        ready(&reference_cursor, &cx(None, None, &reference)),
        Ok(())
    );
    let given = vec!["tools.exposure.reference_lightness=60".to_owned()];
    let overrides = crate::settings::overrides(&given).expect("read");
    let folder = crate::testing::settings::Folder::new("reference-conf-cursor");
    let (_, kept) = crate::settings::Keeper::open_with(folder.storage(), &overrides);
    assert_eq!(
        ready(&reference_cursor, &cx(None, None, &kept.tool_settings)),
        Err("Set by --conf for this run".to_owned())
    );
    assert_eq!(
        ready(&exposure, &cx(None, None, &kept.tool_settings)),
        Ok(())
    );
    let entry = registry().entry(Cursor::SELECT).unwrap();
    assert_eq!(ready(entry, &cx(Some("Opening"), None, &settings)), Ok(()));
}

const SPOT_PICKER: PhotoModeRef = PhotoModeRef::Tool {
    tool: "white_balance",
    mode: "spot",
};
const EXPOSURE_PICKER: PhotoModeRef = PhotoModeRef::Tool {
    tool: "exposure",
    mode: "exposure",
};
const FREEHAND_ROTATION: PhotoModeRef = PhotoModeRef::Tool {
    tool: "rotate_and_perspective",
    mode: "freehand_rotation",
};
const REFERENCE_PICKER: PhotoModeRef = PhotoModeRef::Tool {
    tool: "exposure",
    mode: "reference",
};

fn spot() -> Cursor {
    Cursor {
        owner: Owner::Tool("white_balance"),
        id: "spot",
    }
}

/// The well follows the picker on, whichever door turned it on: its cursor chosen while
/// it is on, Select as it turns off; another picker's cursor as that one turns on, Select
/// for one with no cursor; a cursor the person chose stays as the picker turns off, and
/// it ends the picker, but its own cursor chosen again does not, nor the Colour picker's.
#[test]
fn the_mode_follows_the_picker_on() {
    let mut mode = Mode::new();
    mode.choose(Cursor::SELECT);
    assert!(!mode.ends(None), "no picker on");
    let turned = mode.follow(Some(SPOT_PICKER), Some(1), None);
    assert_eq!(
        turned,
        Some(Turned {
            on: Some(SPOT_PICKER),
            off: None
        })
    );
    assert_eq!(mode.chosen(), spot());
    assert_eq!(mode.active(CursorGroup::Pick), Some(spot()));
    assert!(mode.in_photo_mode());
    assert_eq!(
        mode.follow(Some(SPOT_PICKER), Some(1), None),
        None,
        "no turn"
    );
    // Its own key again leaves it on; its face again ends it.
    mode.choose(spot());
    assert!(!mode.ends(Some(SPOT_PICKER)));
    assert!(mode.again(spot(), Some(SPOT_PICKER)));
    assert!(!mode.again(Cursor::SELECT, Some(SPOT_PICKER)));
    mode.ending(9, Ended::Asked);
    let turned = mode.follow(None, Some(1), Some(9)).unwrap();
    assert_eq!(
        turned.off.map(|(f, why)| (f.mode, why)),
        Some((SPOT_PICKER, Some(Ended::Asked)))
    );
    assert_eq!(mode.chosen(), Cursor::SELECT);
    assert!(!mode.in_photo_mode());
    // Another picker's cursor, then one with none: Select.
    mode.follow(Some(SPOT_PICKER), Some(1), None);
    mode.follow(Some(EXPOSURE_PICKER), Some(1), None);
    let exposure = Cursor {
        owner: Owner::Tool("exposure"),
        id: "exposure",
    };
    assert_eq!(mode.chosen(), exposure);
    mode.follow(Some(REFERENCE_PICKER), Some(1), None);
    assert_eq!(mode.chosen().id, "reference");
    let agx = PhotoModeRef::Tool {
        tool: "dynamic_range",
        mode: "white",
    };
    mode.follow(Some(agx), Some(1), None);
    assert_eq!(mode.chosen(), Cursor::SELECT);
    // Select chosen by the person ends it, and stays as it turns off.
    mode.follow(Some(SPOT_PICKER), Some(1), None);
    mode.choose(Cursor::SELECT);
    assert!(mode.ends(Some(SPOT_PICKER)));
    assert!(!mode.ends(Some(SPOT_PICKER)), "asked once");
    mode.follow(None, Some(1), None);
    assert_eq!(mode.chosen(), Cursor::SELECT);
    // The Colour picker's stays on as built.
    mode.follow(Some(PhotoModeRef::ColourPicker), Some(1), None);
    mode.choose(Cursor::SELECT);
    assert!(!mode.ends(Some(PhotoModeRef::ColourPicker)));
    assert!(!mode.in_photo_mode());
}

/// What screen readers hear as a picker turns on and off: its name and on; off with
/// why where the person did not ask, another photo and the photo closed read from the
/// open, its tool turned off from the values, the rest from what the app sent; nothing
/// where the person asked.
#[test]
fn a_picker_turning_on_and_off_is_said_with_why() {
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let tools = apertrust_tools::TOOLS;
    let mut values = crate::testing::mirror::mirror().values;
    let on = Turned {
        on: Some(SPOT_PICKER),
        off: None,
    };
    assert_eq!(
        turned_words(&words, tools, &on, Some(1), &values),
        "White Balance on"
    );
    let reference = Turned {
        on: Some(REFERENCE_PICKER),
        off: None,
    };
    assert_eq!(
        turned_words(&words, tools, &reference, Some(1), &values),
        "Exposure · Reference on"
    );
    // A picker with no cursor: its tool's title and its own name.
    let agx = Turned {
        on: Some(PhotoModeRef::Tool {
            tool: "dynamic_range",
            mode: "white",
        }),
        off: None,
    };
    let said = turned_words(&words, tools, &agx, Some(1), &values);
    assert!(said.starts_with("Dynamic Range · "), "{said}");
    let off = |why: Option<Ended>| Turned {
        on: None,
        off: Some((
            Following {
                mode: SPOT_PICKER,
                cursor: Some(spot()),
                open: Some(1),
            },
            why,
        )),
    };
    let said = |why, open, values: &Values| turned_words(&words, tools, &off(why), open, values);
    let control = Ended::Control {
        tool: "white_balance".to_owned(),
        control: "temperature".to_owned(),
    };
    let cases = [
        (Some(Ended::Asked), Some(1), ""),
        (None, Some(1), "White Balance off"),
        (None, Some(2), "White Balance off: another photo"),
        (
            Some(control.clone()),
            None,
            "White Balance off: photo closed",
        ),
        (
            Some(control),
            Some(1),
            "White Balance off: Temperature changed",
        ),
        (
            Some(Ended::Tool("exposure".to_owned())),
            Some(1),
            "White Balance off: Exposure changed",
        ),
        (
            Some(Ended::Closed("white_balance".to_owned())),
            Some(1),
            "White Balance off: White Balance closed",
        ),
        (
            Some(Ended::History),
            Some(1),
            "White Balance off: history changed",
        ),
        (Some(Ended::Reset), Some(1), "White Balance off: edit reset"),
    ];
    for (why, open, text) in cases {
        assert_eq!(said(why.clone(), open, &values), text, "{why:?}, {open:?}");
    }
    for state in &mut values.tools {
        state.enabled &= state.tool != "white_balance";
    }
    assert_eq!(
        said(Some(Ended::History), Some(1), &values),
        "White Balance off: White Balance turned off"
    );
    // Another picker replacing it: both said in one announcement; where the person
    // ended it, the new one alone.
    let both = |why| Turned {
        on: Some(EXPOSURE_PICKER),
        ..off(why)
    };
    assert_eq!(
        turned_words(&words, tools, &both(None), Some(1), &values),
        "White Balance off: another picker turned on. Exposure on"
    );
    assert_eq!(
        turned_words(&words, tools, &both(Some(Ended::Asked)), Some(1), &values),
        "Exposure on"
    );
}

/// Freehand rotation, an Adjust photo mode, said as it turns on, replacing a picker in one
/// announcement, and as a script's `Off` ends it: never with a picker's reasons, another
/// photo, the photo closed or its tool turned off, which leave it on (decision 124).
#[test]
fn freehand_rotation_turning_on_and_off_is_said_without_a_picker_s_reasons() {
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let tools = apertrust_tools::TOOLS;
    let mut values = crate::testing::mirror::mirror().values;
    let on = Turned {
        on: Some(FREEHAND_ROTATION),
        off: None,
    };
    let said = turned_words(&words, tools, &on, Some(1), &values);
    assert_eq!(said, "Freehand rotation on");
    let picker = Following {
        mode: SPOT_PICKER,
        cursor: Some(spot()),
        open: Some(1),
    };
    let replacing = Turned {
        on: Some(FREEHAND_ROTATION),
        off: Some((picker, None)),
    };
    assert_eq!(
        turned_words(&words, tools, &replacing, Some(1), &values),
        "White Balance off. Freehand rotation on"
    );
    let off = Turned {
        on: None,
        off: Some((
            Following {
                mode: FREEHAND_ROTATION,
                cursor: Some(Cursor {
                    owner: Owner::Tool("rotate_and_perspective"),
                    id: "freehand_rotation",
                }),
                open: Some(1),
            },
            None,
        )),
    };
    for state in &mut values.tools {
        state.enabled &= state.tool != "rotate_and_perspective";
    }
    for open in [Some(1), Some(2), None] {
        let said = turned_words(&words, tools, &off, open, &values);
        assert_eq!(said, "Freehand rotation off", "{open:?}");
    }
}

/// A reason noted for a command that left the picker on, as a change to a keep-active
/// picker's tool does, is dropped once the session answers it, so a later turn-off says
/// no reason of its; one noted for a later command stays until it is answered, and a
/// picker turned on starts with none.
#[test]
fn a_reason_lasts_only_until_its_command_is_answered() {
    let mut mode = Mode::new();
    mode.follow(Some(SPOT_PICKER), Some(1), None);
    mode.ending(4, Ended::History);
    mode.answered(3);
    assert_eq!(mode.follow(Some(SPOT_PICKER), Some(1), None), None);
    mode.answered(4);
    let turned = mode.follow(None, Some(1), None).unwrap();
    assert_eq!(turned.off.map(|(_, why)| why), Some(None));
    mode.ending(7, Ended::Reset);
    mode.answered(6);
    let turned = mode.follow(Some(SPOT_PICKER), Some(1), None).unwrap();
    assert_eq!(turned.off, None);
    let turned = mode.follow(None, Some(1), None).unwrap();
    assert_eq!(
        turned.off.map(|(_, why)| why),
        Some(None),
        "not the earlier one's"
    );
}

/// Two commands that may end the picker sent before the session's report of the first:
/// each keeps its reason, and the turn-off says that of the command the report is
/// through, at which the session ended it; the reasons go with the turn, so the next
/// picker starts with none.
#[test]
fn two_commands_ending_a_picker_say_the_first() {
    let mut mode = Mode::new();
    mode.follow(Some(EXPOSURE_PICKER), Some(1), None);
    let control = Ended::Control {
        tool: "exposure".to_owned(),
        control: "black".to_owned(),
    };
    mode.ending(4, control.clone());
    mode.ending(5, Ended::History);
    mode.answered(3);
    let turned = mode.follow(None, Some(1), Some(4)).unwrap();
    assert_eq!(turned.off.map(|(_, why)| why), Some(Some(control)));
    mode.follow(Some(EXPOSURE_PICKER), Some(1), Some(6));
    let turned = mode.follow(None, Some(1), Some(7)).unwrap();
    assert_eq!(
        turned.off.map(|(_, why)| why),
        Some(None),
        "not the second's"
    );
}

/// A keep-active picker's own control changed, then Undo, in one round trip: the change
/// leaves it on and Undo ends it, so the turn-off says Undo's reason, the command the
/// report is through, not the control's before it.
#[test]
fn a_keep_active_picker_ended_by_undo_after_its_control_says_undo() {
    let mut mode = Mode::new();
    mode.follow(Some(SPOT_PICKER), Some(1), Some(2));
    let control = Ended::Control {
        tool: "white_balance".to_owned(),
        control: "temperature".to_owned(),
    };
    mode.ending(3, control);
    mode.ending(4, Ended::History);
    mode.answered(2);
    let turned = mode.follow(None, Some(1), Some(4)).unwrap();
    assert_eq!(turned.off.map(|(_, why)| why), Some(Some(Ended::History)));
}

/// Clear Reference while Exposure picks toward the reference turns its picker off in the
/// session, said with why; never the reference's own picker, one picking toward
/// another target, nor another tool's.
#[test]
fn clearing_the_reference_ends_a_picker_toward_it() {
    let tools = apertrust_tools::TOOLS;
    let target = apertrust_tools::processing::exposure::PickerTarget::Reference;
    let at =
        <apertrust_tools::processing::exposure::PickerTarget as apertrust_base::settings::Choice>::OPTIONS
            .iter()
            .position(|(option, _)| *option == target)
            .unwrap();
    let cleared = [("picker_target", ControlValue::Choice(at as u32))];
    assert_eq!(
        cleared_by(tools, "exposure", &cleared, Some(EXPOSURE_PICKER)),
        Some(Ended::ReferenceCleared)
    );
    assert_eq!(
        cleared_by(tools, "exposure", &cleared, Some(REFERENCE_PICKER)),
        None
    );
    assert_eq!(
        cleared_by(tools, "exposure", &[], Some(EXPOSURE_PICKER)),
        None
    );
    assert_eq!(
        cleared_by(tools, "exposure", &cleared, Some(SPOT_PICKER)),
        None
    );
    assert_eq!(cleared_by(tools, "exposure", &cleared, None), None);
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let values = crate::testing::mirror::mirror().values;
    let off = Turned {
        on: None,
        off: Some((
            Following {
                mode: EXPOSURE_PICKER,
                cursor: cursor_of(EXPOSURE_PICKER),
                open: Some(1),
            },
            Some(Ended::ReferenceCleared),
        )),
    };
    assert_eq!(
        turned_words(&words, tools, &off, Some(1), &values),
        "Exposure off: reference cleared"
    );
}

/// Why a command turns a tool's picker off in the session, and why a change of the
/// Tools panel's turns it off in the app: another tool's control or wand, its own section
/// closed; never its own tool's change, which the session ends, nor the Colour picker's.
#[test]
fn what_ends_a_picker_is_named() {
    let set = |tool: &str| Command::SetControl {
        tool: tool.to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(1.0),
        done: true,
    };
    assert_eq!(
        ending_of(&set("exposure"), "exposure"),
        Some(Ended::Control {
            tool: "exposure".to_owned(),
            control: "exposure".to_owned()
        })
    );
    assert_eq!(ending_of(&set("white_balance"), "exposure"), None);
    assert_eq!(ending_of(&Command::Undo, "exposure"), Some(Ended::History));
    assert_eq!(ending_of(&Command::Reset, "exposure"), Some(Ended::Reset));
    let step = Command::Step {
        source: apertrust_engine::history::StepSource::You,
        note: None,
        commands: vec![set("exposure")],
    };
    assert!(matches!(
        ending_of(&step, "exposure"),
        Some(Ended::Control { .. })
    ));
    // A preset applied, its whole values set inside a step, ends it too.
    let preset = crate::presets::apply("exposure", "Bright", Default::default());
    assert_eq!(
        ending_of(&preset, "exposure"),
        Some(Ended::Tool("exposure".to_owned()))
    );
    assert_eq!(ending_of(&preset, "white_balance"), None);

    use crate::tool_panel::Change;
    let change = |tool| Change::Reset {
        tool,
        control: "exposure",
    };
    let open = |_: &str| true;
    assert_eq!(
        ended_by(&change("exposure"), Some(SPOT_PICKER), open),
        Some(Ended::Tool("exposure".to_owned()))
    );
    assert_eq!(
        ended_by(&change("white_balance"), Some(SPOT_PICKER), open),
        None
    );
    assert_eq!(
        ended_by(&change("exposure"), Some(PhotoModeRef::ColourPicker), open),
        None
    );
    assert_eq!(ended_by(&change("exposure"), None, open), None);
    // Another tool's wand, whose run turns the picker off first.
    let wand = Change::AutoAdjust { tool: "exposure" };
    assert_eq!(
        ended_by(&wand, Some(SPOT_PICKER), open),
        Some(Ended::Tool("exposure".to_owned()))
    );
    let toggle = |tool| Change::Toggle { tool, shift: false };
    assert_eq!(
        ended_by(&toggle("white_balance"), Some(SPOT_PICKER), open),
        Some(Ended::Closed("white_balance".to_owned()))
    );
    assert_eq!(
        ended_by(&toggle("white_balance"), Some(SPOT_PICKER), |_| false),
        None
    );
    assert_eq!(ended_by(&toggle("exposure"), Some(SPOT_PICKER), open), None);
}

/// A cursor's icon name no icon has is a typo, refused in debug builds and tests instead of
/// drawing the plain pipette.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "no icon is named \"pick-exposur\"")]
fn an_icon_name_no_icon_has_is_refused_in_debug_builds() {
    icon("pick-exposur");
}

/// Every cursor of the registry, and every picker's badge, names an icon the design system
/// has, so none falls back to the plain pipette by a typo.
#[test]
fn every_cursor_names_an_icon_the_design_system_has() {
    for group in registry().groups() {
        for entry in &group.cursors {
            let name = entry.def.icon;
            assert!(
                Icon::ALL.iter().any(|icon| icon.name() == name),
                "{:?} names no icon: {name:?}",
                entry.cursor
            );
        }
    }
}

/// A cursor whose photo mode is not built yet, Straighten's, is never ready, whatever the
/// photo and the tool's state: it says what it will do and that it comes in a later
/// version, and a built one beside it is ready.
#[test]
fn a_cursor_of_a_photo_mode_not_built_yet_is_never_ready() {
    let settings = ToolSettings::new();
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let cx = |why| Context {
        why,
        hidden: None,
        refused: &[],
        settings: &settings,
        photo: None,
        words: &words,
        os: egui::os::OperatingSystem::Nix,
    };
    let entry = |id| {
        let found = registry().entries().find(|e| e.cursor.id == id);
        *found.expect(id)
    };
    let (freehand, straighten) = (entry("freehand_rotation"), entry("straighten"));
    assert!(straighten.unported && !freehand.unported);
    let later = "Straightens the photo automatically. Coming in a later version.";
    for why in [None, Some("Opening IMG_2041…")] {
        assert_eq!(ready(&straighten, &cx(why)), Err(later.to_owned()));
    }
    assert_eq!(ready(&freehand, &cx(None)), Ok(()));
}
