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

use super::{about, enable_said};
use crate::actions;
use crate::mirror::pending::control;
use crate::testing::actions::{bound, registry};
use crate::testing::tool_panel::{Panel, VIGNETTING, panel, set, untouched, vignetting};
use crate::tool_panel::*;
use apertrust_engine::session::ToolState;
use apertrust_tools::about::WorksOn;
use apertrust_tools::processing::curves::{CAPTURED_LIGHT, Curves, FINAL_TONES, WORKS_ON};
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::input_colour_profile::InputColourProfile;
use apertrust_tools::processing::levels::Levels;
use apertrust_tools::processing::vignetting::Vignetting;
use apertrust_tools::testing::{LIFTING_BRIGHT, Lifting, Sample};
use apertrust_tools::{ProcessingTool, messages};
use apertrust_ui::{Locale, Theme, Translator, translator};
use egui::accesskit::{Role, Toggled};
use egui::{Key, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A header's tooltip says what the tool does and when to reach for it; a processing tool
/// has a tag for where it works, a utility none, and a tool with a page in the Guide has the
/// link.
#[test]
fn a_header_s_tooltip_has_a_tag_for_a_tool_and_none_for_a_utility() {
    let words = Translator::new(apertrust_ui::Locale::EnGb);
    let tag = |text: &str, tint| {
        Some(parts::AboutTag {
            text: text.to_owned(),
            tint,
        })
    };
    let scopes = about(&words, "scopes", None);
    assert_eq!(scopes.what, words.text("tool-scopes-description"));
    assert_eq!(scopes.when, words.text("tool-scopes-when"));
    assert_eq!((scopes.tag, scopes.guide), (None, true));
    // Every utility has its words, Collections' and Export's among them.
    for utility in apertrust_tools::utility::UTILITIES {
        let tooltip = about(&words, utility.tool.id, None);
        assert!(
            !tooltip.what.is_empty() && !tooltip.when.is_empty(),
            "{}",
            utility.tool.id
        );
        assert!(
            tooltip.guide && tooltip.tag.is_none(),
            "{}",
            utility.tool.id
        );
    }

    let exposure = Exposure.works_on(&Exposure.definition().defaults());
    let exposure = about(&words, "exposure", exposure);
    assert_eq!(exposure.what, words.text("tool-exposure-description"));
    assert_eq!(exposure.when, words.text("tool-exposure-when"));
    assert_eq!(exposure.tag, tag("Captured light", parts::Tint::Scene));
    let white_balance = about(&words, "white_balance", Some(WorksOn::Raw));
    assert_eq!(white_balance.tag, tag("Raw data", parts::Tint::Raw));
    let tints =
        WorksOn::ALL.map(|place| about(&words, "exposure", Some(place)).tag.map(|t| t.tint));
    assert_eq!(
        tints,
        [
            Some(parts::Tint::Raw),
            Some(parts::Tint::Scene),
            Some(parts::Tint::SceneToDisplay),
            Some(parts::Tint::Display)
        ]
    );

    // A tool that is not a Guide page's has no link.
    let sample = about(&words, "sample", None);
    assert_eq!(sample.what, words.text("tool-sample-description"));
    assert!(!sample.guide);
}

/// Curves' and Levels' headers tag what their Works on chooses, Captured light or Final
/// tones, in place of what darktable's facts would give (decision 151), and say the rest
/// alike.
#[test]
fn curves_and_levels_headers_tag_what_their_works_on_chooses() {
    let tools: [(&'static dyn ProcessingTool, &str); 2] =
        [(&Curves, "Curves"), (&Levels, "Levels")];
    for (tool, title) in tools {
        let said = |place: u32| {
            let mut state = untouched(tool);
            set(&mut state, WORKS_ON, ControlValue::Choice(place), None);
            let mut harness = panel(tool, state);
            harness.run();
            header_said(&harness, title)
        };
        let (captured, finished) = (said(CAPTURED_LIGHT), said(FINAL_TONES));
        let lines = |said: &str| -> Vec<String> { said.lines().map(str::to_owned).collect() };
        let (captured, finished) = (lines(&captured), lines(&finished));
        assert_eq!(captured.len(), 4, "{title}: {captured:?}");
        assert_eq!(captured[2], "Captured light", "{title}");
        assert_eq!(finished[2], "Final tones", "{title}");
        for at in [0, 1, 3] {
            assert_eq!(captured[at], finished[at], "{title}");
        }
        assert_eq!(captured[3], format!("{title} in the Guide"));
    }
}

#[test]
fn the_marker_keeps_and_the_header_resets_the_tool() {
    // The black level moved, so ↺ has the person's changes to undo (decision 115).
    let mut state = untouched(&Exposure);
    set(
        &mut state,
        "black_level_correction",
        ControlValue::Number(0.01),
        None,
    );
    let mut harness = panel(&Exposure, state);
    harness.run();
    harness.get_by_label("Keep Exposure").click();
    harness.run();
    harness.get_by_label("Reset Exposure").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [
            Change::Keep {
                tool: "exposure",
                control: "exposure",
                kept: true
            },
            Change::ResetTool { tool: "exposure" }
        ]
    );
}

/// A click on the header opens or closes the section, and says whether Shift was held,
/// which does the opposite of Open one processing tool at a time; Shift+Return or Shift+Space
/// on the focused header as Shift-click.
#[test]
fn the_header_s_toggle_says_whether_shift_was_held() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .click();
    harness.run();
    (harness.get_by_role_and_label(Role::Button, "Exposure"))
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run();
    let toggle = |shift| Change::Toggle {
        tool: "exposure",
        shift,
    };
    assert_eq!(
        harness.state().changes,
        [toggle(false), toggle(true), toggle(true)]
    );
}

/// With no presets folder given and no ⋯ entries, as with no user data folder, the
/// presets and options buttons are drawn disabled and do nothing; there is no Auto.
#[test]
fn without_a_presets_folder_or_options_both_are_disabled_and_there_is_no_auto() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.run();
    for name in ["Exposure presets", "Exposure options"] {
        let button = harness.get_by_label(name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
        button.click();
        harness.run();
    }
    assert!(harness.state().changes.is_empty());
    assert!(harness.query_by_label("Auto").is_none());
}

/// `tool`'s section with ⋯ holding what the shell gives it (`menus::options`), the
/// actions all able to run, and ⋯ opened.
fn options_opened(tool: &'static dyn ProcessingTool, state: ToolState) -> Harness<'static, Panel> {
    let mut harness = panel(tool, state);
    let ctx = harness.ctx.clone();
    let keymap = actions::Keymap::defaults(registry(), ctx.os());
    let id = tool.definition().tool.id;
    let state = crate::testing::actions::everything();
    harness.state_mut().options = crate::menus::options(&ctx, id, bound(&keymap), &state);
    harness.run();
    let title = translator(&ctx).text(&messages::title(id));
    (harness.get_by_role_and_label(Role::Button, &format!("{title} options"))).click();
    harness.run();
    harness
}

/// A processing tool's ⋯ (decision 91): the app's Reset first, enabled as ↺ is and
/// running as it does, then Copy Settings and Paste Settings, drawn disabled with
/// their tip until they are built.
#[test]
fn a_tool_s_options_hold_reset_then_copy_and_paste_settings() {
    let mut edited = untouched(&Exposure);
    set(&mut edited, "exposure", ControlValue::Number(1.0), None);
    let mut harness = options_opened(&Exposure, edited);
    let top = |h: &Harness<'_, Panel>, words: &str| {
        h.get_by_role_and_label(Role::MenuItem, words).rect().top()
    };
    assert!(top(&harness, "Reset") < top(&harness, "Copy Settings"));
    assert!(top(&harness, "Copy Settings") < top(&harness, "Paste Settings"));
    for words in ["Copy Settings", "Paste Settings"] {
        let item = harness.get_by_role_and_label(Role::MenuItem, words);
        assert!(item.accesskit_node().is_disabled(), "{words}");
        item.hover();
        // Past the tooltip's delay, at a sixtieth of a second a frame.
        harness.run_steps(60);
        harness.get_by_label("Coming in a later version");
        harness.get_by_role_and_label(Role::MenuItem, words).click();
        harness.run();
    }
    assert!(harness.state().changes.is_empty());
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(!reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ResetTool { tool: "exposure" }]
    );
    // A tool holding none of the person's changes has nothing to reset (decision 115),
    // a switched one off or one on by default at its defaults: ⋯'s Reset is disabled,
    // as ↺ is.
    let harness = options_opened(&Exposure, untouched(&Exposure));
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(reset.accesskit_node().is_disabled());
    let mut harness = options_opened(&Vignetting, untouched(&Vignetting));
    let header = harness.get_by_role_and_label(Role::Button, "Reset Vignetting");
    assert!(header.accesskit_node().is_disabled());
    let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset");
    assert!(reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert!(harness.state().changes.is_empty());
}

/// What screen readers hear of the rocker named `name`: its pressed state and its
/// description.
fn rocker_said(harness: &Harness<'_, Panel>, name: &str) -> (Option<Toggled>, String) {
    let node = harness.get_by_role_and_label(Role::Button, name);
    let node = node.accesskit_node();
    (node.toggled(), node.description().unwrap_or_default())
}

/// What screen readers hear of the header named `name`.
fn header_said(harness: &Harness<'_, Panel>, name: &str) -> String {
    let node = harness.get_by_role_and_label(Role::Button, name);
    node.accesskit_node().description().unwrap_or_default()
}

/// Whether the reset named `name` is drawn disabled.
fn reset_disabled(harness: &Harness<'_, Panel>, name: &str) -> bool {
    harness.get_by_label(name).accesskit_node().is_disabled()
}

/// Clicks at `at` with the pointer, as a person would where no node is.
fn click_at(harness: &mut Harness<'_, Panel>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

/// A switched tool off (decision 32) draws as it would on, at darktable's defaults,
/// but for its reset, unavailable, and its rocker, off, which screen readers hear as
/// "Not applied", the header no longer saying it (decision 115); a control's change
/// turns it on at once, the reset available, and the reset turns it off again.
#[test]
fn a_switched_tool_off_has_no_reset_and_its_rocker_says_not_applied() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.run();
    let reset = |harness: &Harness<'_, Panel>| reset_disabled(harness, "Reset Vignetting");
    let off = (Some(Toggled::False), "Not applied".to_owned());
    assert!(reset(&harness));
    assert_eq!(rocker_said(&harness, "Apply Vignetting"), off);
    assert!(!header_said(&harness, "Vignetting").starts_with("Not applied"));
    // Nothing else is drawn disabled.
    for (name, role) in VIGNETTING {
        let node = harness.get_by_role_and_label(role, name);
        assert!(!node.accesskit_node().is_disabled(), "{name}");
    }

    harness.get_by_label("Automatic ratio").click();
    harness.run();
    assert!(harness.state().state.enabled && harness.state().state.edited);
    assert!(!reset(&harness));
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (Some(Toggled::True), "Applied with your changes".to_owned())
    );

    harness.get_by_label("Reset Vignetting").click();
    harness.run();
    assert!(!harness.state().state.enabled);
    assert!(reset(&harness));
    assert_eq!(rocker_said(&harness, "Apply Vignetting"), off);
}

/// A click on the rocker (decision 115) turns the tool on, then off, as one `Enable`
/// each, shown at once, and never opens or closes its section; turned off, the tool
/// keeps its values, which its reset still clears.
#[test]
fn a_click_on_the_rocker_turns_the_tool_on_and_off_and_never_opens_it() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    let at = |harness: &Harness<'_, Panel>| {
        let rocker = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
        rocker.rect().center()
    };
    let enable = |on| Change::Enable {
        tool: "vignetting",
        on,
    };
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    assert!(!harness.state().open);
    assert!(harness.state().state.enabled);
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (Some(Toggled::True), "Applied at its defaults".to_owned())
    );
    // On at its defaults: nothing for ↺ to undo, the rocker turning it off.
    assert!(reset_disabled(&harness, "Reset Vignetting"));

    let brightness = ControlValue::Number(-0.2);
    set(
        &mut harness.state_mut().state,
        "brightness",
        brightness.clone(),
        Some(Mark::Kept),
    );
    harness.state_mut().changes.clear();
    harness.run();
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(false)]);
    assert!(!harness.state().open);
    let state = &harness.state().state;
    assert!(!state.enabled && state.edited);
    assert_eq!(control(state, "brightness").unwrap().value, brightness);
    assert_eq!(
        rocker_said(&harness, "Apply Vignetting"),
        (
            Some(Toggled::False),
            "Turned off; your changes are kept".to_owned()
        )
    );
    assert!(!reset_disabled(&harness, "Reset Vignetting"));
}

/// A click on the header but its rocker and buttons opens the tool, and never turns it
/// on (decision 115).
#[test]
fn a_click_on_the_header_opens_the_tool_and_never_turns_it_on() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    let title = harness.get_by_role_and_label(Role::Button, "Vignetting");
    let title = title.rect().center();
    click_at(&mut harness, title);
    assert_eq!(
        harness.state().changes,
        [Change::Toggle {
            tool: "vignetting",
            shift: false
        }]
    );
    assert!(harness.state().open && !harness.state().state.enabled);
}

/// Space on the focused rocker turns the tool on, as a click does, its section left
/// as it is.
#[test]
fn space_on_the_focused_rocker_turns_the_tool_on() {
    let mut harness = vignetting(untouched(&Vignetting));
    harness.state_mut().open = false;
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Apply Vignetting")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Enable {
            tool: "vignetting",
            on: true
        }]
    );
    assert!(!harness.state().open);
}

/// Screen readers hear the rocker as a toggle button named "Apply <Tool>" whatever its
/// state, pressed while the tool is on, described by it (decision 115), in every
/// language, and ↺ is enabled exactly while the tool holds the person's changes.
#[test]
fn the_rocker_is_named_once_and_described_and_reset_follows_the_changes() {
    let mut harness = vignetting(untouched(&Vignetting));
    let cases = [
        (false, false, Toggled::False, "Not applied", true),
        (true, false, Toggled::True, "Applied at its defaults", true),
        (
            true,
            true,
            Toggled::True,
            "Applied with your changes",
            false,
        ),
        (
            false,
            true,
            Toggled::False,
            "Turned off; your changes are kept",
            false,
        ),
    ];
    for (enabled, edited, toggled, said, reset) in cases {
        let mut state = untouched(&Vignetting);
        state.enabled = enabled;
        if edited {
            set(&mut state, "brightness", ControlValue::Number(-0.2), None);
        }
        harness.state_mut().state = state;
        harness.run();
        assert_eq!(
            rocker_said(&harness, "Apply Vignetting"),
            (Some(toggled), said.to_owned()),
            "{said}"
        );
        assert_eq!(
            reset_disabled(&harness, "Reset Vignetting"),
            reset,
            "{said}"
        );
        assert!(!header_said(&harness, "Vignetting").starts_with("Not applied"));
    }
    for (locale, name) in [
        (Locale::EnGb, "Apply Vignetting"),
        (Locale::Uk, "Застосувати: Віньєтування"),
        (Locale::Pl, "Zastosuj: Winietowanie"),
    ] {
        apertrust_ui::set_locale(&harness.ctx, locale);
        harness.run();
        harness.get_by_role_and_label(Role::Button, name);
    }
}

/// An always-on tool has a fixed rocker (decision 115): no button, out of the tree and
/// taking no click, a click on it opening the section as the header's; the header says
/// "Always applied". Where the photo does not run it, its rocker is off and still no
/// button, the header saying "Not applied". ↺ follows its values.
#[test]
fn an_always_on_tool_has_a_fixed_rocker_that_takes_no_click() {
    let mut harness = panel(&InputColourProfile, untouched(&InputColourProfile));
    harness.state_mut().open = false;
    harness.run();
    let (name, rocker, reset) = (
        "Input Colour Profile",
        "Apply Input Colour Profile",
        "Reset Input Colour Profile",
    );
    assert!(harness.query_by_label(rocker).is_none());
    assert!(header_said(&harness, name).starts_with("Always applied\n"));
    assert!(reset_disabled(&harness, reset));
    // The slot's middle, 16 points from the section's edge, under the header's toggle.
    let header = harness.get_by_role_and_label(Role::Button, name).rect();
    click_at(&mut harness, pos2(header.left() + 14.0, header.center().y));
    assert_eq!(
        harness.state().changes,
        [Change::Toggle {
            tool: "input_colour_profile",
            shift: false
        }]
    );

    harness.state_mut().state.edited = true;
    harness.run();
    assert!(!reset_disabled(&harness, reset));

    harness.state_mut().state.enabled = false;
    harness.run();
    assert!(harness.query_by_label(rocker).is_none());
    assert!(header_said(&harness, name).starts_with("Not applied\n"));
}

/// A tool on by default (decision 115) has a rocker like a switched tool's: On at
/// first, a click turning it off with its values kept, and on again; ↺ disabled while
/// it is off at its defaults. Where the history's end leaves it not applied (decision
/// 78), not `enabled` but not `off`, its rocker is Off and a button, a click turning it
/// on.
#[test]
fn exposure_s_rocker_turns_it_off_and_on() {
    let mut harness = panel(&Exposure, untouched(&Exposure));
    harness.state_mut().open = false;
    harness.run();
    assert!(!header_said(&harness, "Exposure").starts_with("Always applied"));
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::True), "Applied at its defaults".to_owned())
    );
    let enable = |on| Change::Enable {
        tool: "exposure",
        on,
    };
    let at = |harness: &Harness<'_, Panel>| {
        let rocker = harness.get_by_role_and_label(Role::Button, "Apply Exposure");
        rocker.rect().center()
    };
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(false)]);
    assert!(!harness.state().open);
    let state = &harness.state().state;
    assert!(!state.enabled && state.off && !state.edited);
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::False), "Not applied".to_owned())
    );
    assert!(reset_disabled(&harness, "Reset Exposure"));
    harness.state_mut().changes.clear();
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    let state = &harness.state().state;
    assert!(state.enabled && !state.off);

    // The history's end before its default step.
    let mut state = untouched(&Exposure);
    (state.enabled, state.off) = (false, false);
    let mut harness = panel(&Exposure, state);
    harness.run();
    assert_eq!(
        rocker_said(&harness, "Apply Exposure"),
        (Some(Toggled::False), "Not applied".to_owned())
    );
    assert!(!header_said(&harness, "Exposure").starts_with("Not applied"));
    let rocker = at(&harness);
    click_at(&mut harness, rocker);
    assert_eq!(harness.state().changes, [enable(true)]);
    assert!(harness.state().state.enabled);
}

/// While the photo takes no edits the rocker shows its state and takes no click.
#[test]
fn the_rocker_takes_no_click_while_the_photo_takes_no_edits() {
    let mut state = untouched(&Vignetting);
    state.enabled = true;
    let mut harness = vignetting(state);
    harness.state_mut().editable = false;
    harness.run();
    let rocker = harness.get_by_role_and_label(Role::Button, "Apply Vignetting");
    assert!(rocker.accesskit_node().is_disabled());
    assert_eq!(rocker.accesskit_node().toggled(), Some(Toggled::True));
    let rocker = rocker.rect().center();
    click_at(&mut harness, rocker);
    assert!(harness.state().changes.is_empty());
    assert!(harness.state().state.enabled);
}

/// A rocker's click is said politely, the tool named.
#[test]
fn a_rocker_s_click_is_said_with_its_tool() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let words = translator(&ctx);
    assert_eq!(
        enable_said(&words, "vignetting", true),
        "Vignetting applied"
    );
    assert_eq!(
        enable_said(&words, "vignetting", false),
        "Vignetting turned off"
    );
}

/// The wand named as `testing::Lifting`'s, whose words are their message ids.
const WAND: &str = "Auto adjust tool-lifting-title";

/// A tool with an auto adjust has a wand, left of ↺, its tooltip what it sets, its click
/// the tool's auto adjust (decision 143); a tool with none has no wand.
#[test]
fn a_tool_with_an_auto_adjust_has_a_wand_before_reset_running_it() {
    let mut harness = panel(&Lifting, untouched(&Lifting));
    harness.run();
    let wand = harness.get_by_role_and_label(Role::Button, WAND);
    assert!(!wand.accesskit_node().is_disabled());
    let tip = wand.accesskit_node().description().unwrap_or_default();
    assert_eq!(tip, messages::auto_adjust("lifting"));
    let reset = harness.get_by_role_and_label(Role::Button, "Reset tool-lifting-title");
    assert!(wand.rect().right() <= reset.rect().left());
    wand.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::AutoAdjust { tool: "lifting" }]
    );
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    assert!(
        harness
            .query_by_label("Auto adjust tool-sample-title")
            .is_none()
    );
}

/// The wand is drawn disabled, taking no click, with why in its tooltip: where the tool
/// gives a reason for the values shown, and while the photo takes no edits, as the
/// pickers say.
#[test]
fn the_wand_is_disabled_with_its_reason() {
    let mut bright = untouched(&Lifting);
    set(&mut bright, "brightness", ControlValue::Number(2.5), None);
    let mut harness = panel(&Lifting, bright);
    harness.run();
    let wand = harness.get_by_role_and_label(Role::Button, WAND);
    assert!(wand.accesskit_node().is_disabled());
    let tip = wand.accesskit_node().description().unwrap_or_default();
    assert_eq!(tip, LIFTING_BRIGHT);
    wand.click();
    harness.run();
    assert!(harness.state().changes.is_empty());

    let why = "Opening IMG_2041…";
    let mut harness = panel(&Lifting, untouched(&Lifting));
    harness.state_mut().why = Some(why);
    harness.state_mut().editable = false;
    harness.run();
    let wand = harness.get_by_role_and_label(Role::Button, WAND);
    assert!(wand.accesskit_node().is_disabled());
    assert_eq!(wand.accesskit_node().description().as_deref(), Some(why));
    wand.click();
    harness.run();
    assert!(harness.state().changes.is_empty());
}

/// The photos of the header tooltips (decision 180) are the processing tools' and no other:
/// each tool has a photo or is listed as having none, each table of the photos' manifest and
/// each tool listed without one names a processing tool, and a tool's tooltip carries its
/// photo.
#[test]
fn every_processing_tool_has_a_tooltip_photo_or_is_listed_as_having_none() {
    let ids: Vec<&str> = apertrust_tools::TOOLS
        .iter()
        .map(|tool| tool.definition().tool.id)
        .collect();
    let (photos, without) = apertrust_ui::tool_photos::listed();
    for id in &ids {
        assert!(
            photos.contains(id) != without.contains(id),
            "{id} has a photo or is listed as having none, not both and not neither"
        );
    }
    for id in photos.iter().chain(&without) {
        assert!(ids.contains(id), "{id} is no processing tool");
    }
    let words = Translator::new(Locale::EnGb);
    for id in &ids {
        assert_eq!(
            about(&words, id, None).photo.is_some(),
            photos.contains(id),
            "{id}"
        );
    }
    assert!(about(&words, "scopes", None).photo.is_none());
}
