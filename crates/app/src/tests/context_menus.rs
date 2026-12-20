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

//! The photo's and a thumbnail's right-click menus, and what they choose.

use super::*;
use crate::testing::actions::registry;
use apertrust_ui::Background;
use apertrust_ui::testing::harness;

/// A frame as the app's: the Viewer's menus read over the whole window, the
/// photo at `photo` if any, a picker on while `picking`, and the frame's popups drawn
/// after it. The photo is open with an edit Reset can take back.
struct Surround {
    shell: Shell,
    photo: Option<egui::Rect>,
    picking: bool,
    chosen: Vec<ActionId>,
}

/// [`Surround`] in a window of 600 × 400 points.
fn surround(photo: Option<egui::Rect>, picking: bool) -> Harness<'static, Surround> {
    harness()
        .with_size(egui::vec2(600.0, 400.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, surround: &mut Surround| {
                let ctx = ui.ctx().clone();
                let slot = ui.allocate_rect(ui.max_rect(), egui::Sense::click());
                let shell = &surround.shell;
                let (photo, picking) = (surround.photo, surround.picking);
                let state = State {
                    editable: photo.is_some(),
                    tool_actions: u64::MAX,
                    ..shell.state(&ctx, photo.is_some(), photo.is_some())
                };
                // At Fit the photo area is the whole photo.
                let photo = photo.map(|photo| (photo, photo));
                let chosen = viewer_menu(&ctx, &slot, photo, picking, shell.bound(), &state, None);
                surround.chosen.extend(chosen);
                popup::show(&ctx);
            },
            Surround {
                shell: Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix),
                photo,
                picking,
                chosen: Vec::new(),
            },
        )
}

#[test]
fn the_surround_s_drawn_menu_gives_the_background_chosen_in_it() {
    let mut harness = surround(None, false);
    right_click_at(&mut harness, egui::pos2(300.0, 200.0));
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "White")
        .click();
    harness.run();
    assert_eq!(harness.state().chosen, [ActionId::BACKGROUND[5]]);
}

/// Decision 91: a right-click on the photo opens the photo's menu, drawn: History's
/// Reset, which a choice runs, then Export… and Background ▸; round it, the surround's
/// Background menu, as before.
#[test]
fn a_right_click_on_the_photo_opens_its_menu_reset_export_background() {
    let photo = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 300.0));
    let mut harness = surround(Some(photo), false);
    right_click_at(&mut harness, photo.center());
    let menu = harness.get_by_role_and_label(Role::Menu, "Photo");
    let items: Vec<String> = menu
        .query_all(egui_kittest::kittest::by().predicate(|node| {
            matches!(
                node.role(),
                Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio
            )
        }))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(items, ["Reset", "Export…", "Background", "Orientation"]);
    harness.get_by_label("Reset").click();
    harness.run();
    assert_eq!(harness.state().chosen, [ActionId::RESET]);
    // Round the photo, the surround's.
    right_click_at(&mut harness, egui::pos2(50.0, 200.0));
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Photo")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Background")
            .is_some()
    );
}

/// Decision 91: Orientation ▸ in the photo's menu holds its buttons, and choosing one
/// chooses its registry action, which runs as the button does.
#[test]
fn the_photo_s_orientation_submenu_chooses_a_button_s_action() {
    let photo = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 300.0));
    let mut harness = surround(Some(photo), false);
    right_click_at(&mut harness, photo.center());
    harness.get_by_label("Orientation").click();
    harness.run();
    let submenu = harness.get_by_role_and_label(Role::Menu, "Orientation");
    let buttons: Vec<String> = submenu
        .query_all_by_role(Role::MenuItem)
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(
        buttons,
        [
            "Rotate 90° anticlockwise",
            "Rotate 90° clockwise",
            "Flip horizontally",
            "Flip vertically"
        ]
    );
    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    let rotate = registry()
        .named("tool-orientation-rotate_90_clockwise")
        .unwrap()
        .id;
    assert_eq!(harness.state().chosen, [rotate]);
}

/// Decision 91 (and 79): while a picker is on, the photo's right-click is the picker's,
/// and no menu opens there; the surround keeps its own.
#[test]
fn a_picker_on_takes_the_photo_s_right_click() {
    let photo = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 300.0));
    let mut harness = surround(Some(photo), true);
    right_click_at(&mut harness, photo.center());
    assert!(!popup::any_open(&harness.ctx));
    right_click_at(&mut harness, egui::pos2(50.0, 200.0));
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Background")
            .is_some()
    );
}

/// Decision 91: a tool's own action from the registry runs as its button does: the
/// shell notes it, and the app sends the change its button's press makes, which writes
/// what the tool's action writes.
#[test]
fn a_tool_s_registry_action_runs_as_its_button_does() {
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    let rotate = registry()
        .named("tool-orientation-rotate_90_clockwise")
        .unwrap()
        .id;
    // Not while the photo takes no edits.
    let state = shell.state(&ctx, true, true);
    shell.run(rotate, &state, &ctx, &[]);
    assert!(shell.asked.is_empty(), "{:?}", shell.asked);
    let state = State {
        editable: true,
        tool_actions: u64::MAX,
        ..state
    };
    assert_eq!(shell.run(rotate, &state, &ctx, &[]), None);
    assert!(
        matches!(
            shell.asked[..],
            [Ask::ToolAction {
                tool: "orientation",
                action: "rotate_90_clockwise"
            }]
        ),
        "{:?}",
        shell.asked
    );
    let mirror = Mirror::new(apertrust_tools::TOOLS, jobs::Mirror::new(None));
    let change = tool_action_change(&mirror.values, "orientation", "rotate_90_clockwise");
    let Change::Action {
        tool,
        action,
        values,
    } = change
    else {
        panic!("not a button's press: {change:?}");
    };
    assert_eq!((tool, action), ("orientation", "rotate_90_clockwise"));
    let image = mirror.photo.image();
    let writes = tool_panel::line_rows::action_writes(
        mirror.tools(),
        &mirror.values.tools,
        tool,
        action,
        &values,
        &image,
        false,
    );
    let [("orientation", written)] = &writes[..] else {
        panic!("{writes:?}");
    };
    let written: Vec<&str> = written.iter().map(|(control, _)| control).collect();
    assert_eq!(written, ["transform"], "{writes:?}");
}

/// Decision 115: a tool's `tool-<tool>-enable` runs as its rocker's click does: the
/// shell notes it while the photo takes edits, and the app sends the rocker's `Enable`
/// from the on state shown, a completed change and so one history step: a switched
/// tool, Vignetting, turned on, then, its change shown, off again; one on by default,
/// Exposure, off, then on again. An always-on tool gets none.
#[test]
fn a_tool_s_enable_action_turns_it_on_and_off_as_its_rocker_does() {
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    let enable = registry().named("tool-vignetting-enable").unwrap().id;
    // Not while the photo takes no edits.
    let state = shell.state(&ctx, true, true);
    shell.run(enable, &state, &ctx, &[]);
    assert!(shell.asked.is_empty(), "{:?}", shell.asked);
    let state = State {
        editable: true,
        ..state
    };
    assert_eq!(shell.run(enable, &state, &ctx, &[]), None);
    let asked = &shell.asked;
    assert!(
        matches!(asked[..], [Ask::Enable("vignetting")]),
        "{asked:?}"
    );
    let exposure = registry().named("tool-exposure-enable").unwrap().id;
    assert_eq!(shell.run(exposure, &state, &ctx, &[]), None);
    let asked = &shell.asked;
    assert!(matches!(asked[..], [Ask::Enable("exposure")]), "{asked:?}");

    let mut mirror = Mirror::new(apertrust_tools::TOOLS, jobs::Mirror::new(None));
    let toggles = [
        (1, "vignetting", true),
        (2, "vignetting", false),
        (3, "exposure", false),
        (4, "exposure", true),
    ];
    for (number, tool, on) in toggles {
        let change = enable_change(&mirror.values, tool);
        let rocker = Change::Enable { tool, on };
        assert_eq!(change, Some(rocker.clone()), "{tool}");
        let (command, shown) = sent(rocker).unwrap();
        assert_eq!(
            command,
            Command::Enable {
                tool: tool.to_owned(),
                on
            }
        );
        assert!(completes(&command));
        for pending in shown {
            mirror.pend(number, pending);
        }
        let state = mirror.values.tools.iter().find(|t| t.tool == tool);
        assert_eq!(state.map(|t| t.enabled), Some(on), "{tool}");
    }
    assert_eq!(enable_change(&mirror.values, "demosaic"), None);
}

/// A thumbnail's menu makes its cell's photo active first, unless it is already: the
/// menu never acts on another photo than the one it opened on.
#[test]
fn a_thumbnail_s_menu_makes_its_photo_active_first() {
    assert_eq!(made_active(3, Some(1)), Some(3));
    assert_eq!(made_active(3, None), Some(3));
    assert_eq!(made_active(3, Some(3)), None);
}

/// A popup service that takes every request and answers when told, as the Mac's
/// native menus do between frames.
struct Native;

impl popup::Service for Native {
    fn takes(&self, _: &popup::Request) -> bool {
        true
    }

    fn open(&self, _: egui::Id, _: popup::Request) {}
}

/// Decision 91: the Mac's native menu answers after it closes; its choice runs only
/// while the photo it opened on is still the one asked for, and is dropped once
/// another has become active meanwhile.
#[test]
fn a_native_menu_s_answer_is_dropped_once_another_photo_is_active() {
    for (other, chosen) in [(false, vec![ActionId::RESET]), (true, Vec::new())] {
        let mut harness = thumbnail(true);
        popup::install(&harness.ctx, std::sync::Arc::new(Native));
        right_click_at(&mut harness, egui::pos2(300.0, 200.0));
        let id = harness.state().menu.unwrap();
        assert!(popup::is_open(&harness.ctx, id));
        // Chosen and closed between frames, the photo changed or not meanwhile.
        if other {
            harness.state_mut().asked = PathBuf::from("b.ARW");
        }
        let answer = popup::Answer::Chosen(ActionId::RESET.0.to_owned());
        popup::answered(&harness.ctx, id, answer);
        harness.run();
        assert_eq!(harness.state().chosen, chosen, "another photo: {other}");
    }
}

/// Decision 91: a thumbnail's menu opened on a photo still opening shows Reset and
/// Export… disabled, waiting; once the photo is live they are enabled in the menu still
/// open, built again in place of itself, with no reopening.
#[test]
fn a_thumbnail_s_menu_enables_what_waited_once_its_photo_is_live() {
    let mut harness = thumbnail(false);
    right_click_at(&mut harness, egui::pos2(300.0, 200.0));
    let enabled = |harness: &Harness<'_, Thumbnail>, name: &str| {
        let menu = harness.get_by_role_and_label(Role::Menu, "Thumbnail");
        !menu.get_by_label(name).accesskit_node().is_disabled()
    };
    assert!(!enabled(&harness, "Reset") && !enabled(&harness, "Export…"));
    harness.state_mut().live = true;
    harness.run();
    assert!(enabled(&harness, "Reset") && enabled(&harness, "Export…"));
}

/// Decision 91: the menu acts on the photo it opened for. Another photo made active
/// while it is open, by a drop, Open… or an open asked for earlier, closes it with
/// nothing chosen.
#[test]
fn a_thumbnail_s_menu_closes_when_another_photo_becomes_active() {
    let mut harness = thumbnail(true);
    right_click_at(&mut harness, egui::pos2(300.0, 200.0));
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Thumbnail")
            .is_some()
    );
    // Still its photo: it stays open.
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Thumbnail")
            .is_some()
    );
    harness.state_mut().asked = PathBuf::from("b.ARW");
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Thumbnail")
            .is_none()
    );
    assert!(!popup::any_open(&harness.ctx));
    assert!(harness.state().chosen.is_empty());
}

/// The photo's menu takes the point under the pointer in the photo's coordinates, 0 to 1
/// across the photo as pickers take them.
#[test]
fn the_photo_s_menu_targets_the_point_right_clicked() {
    let photo = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 200.0));
    assert_eq!(photo_point(photo, egui::pos2(200.0, 200.0)), [0.25, 0.75]);
    assert_eq!(photo_point(photo, photo.min), [0.0, 0.0]);
}

#[test]
fn the_background_follows_the_theme_until_chosen_and_is_kept() {
    let folder = crate::testing::settings::Folder::new("background-kept");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    prepare(&ctx, &shell, 1.0);
    let state = shell.state(&ctx, false, false);
    let checked = |state: &State, id| registry().action(id).and_then(|a| a.checked(state));
    // The dark theme's own surround is Dark, checked with nothing chosen.
    assert_eq!(state.background, Some(Background::Dark));
    assert_eq!(checked(&state, ActionId::BACKGROUND[2]), Some(true));
    // Light's is Medium.
    set_in_settings(&mut shell, &mut keeper, "theme", "light", &ctx);
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.background, Some(Background::Medium));
    // Chosen with no photo open, it stays through a change of theme.
    shell.run(ActionId::BACKGROUND[5], &state, &ctx, &[]);
    assert_eq!(theme(&ctx).colors.photo_surround, egui::Color32::WHITE);
    set_in_settings(&mut shell, &mut keeper, "theme", "dark", &ctx);
    let state = shell.state(&ctx, false, false);
    assert_eq!(checked(&state, ActionId::BACKGROUND[5]), Some(true));
    assert_eq!(checked(&state, ActionId::BACKGROUND[2]), Some(false));
    // The caption turns dark on it.
    assert_eq!(theme(&ctx).colors.text_on_surround(), egui::Color32::BLACK);
    keeper.frame(std::time::Instant::now(), &shell.to_settings(&ctx));
    keeper.flush();
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.viewer.background, Some(Background::White));
}

/// Decision 92: Guides turns the guides on and off with a photo live, a type chosen
/// turns them on, a flip waits for a type that takes one, and the type and flip are
/// kept, darktable's rules of thirds unflipped until then; nothing runs with no photo.
#[test]
fn a_guide_type_turns_the_guides_on_and_is_kept_with_its_flip() {
    use apertrust_ui::guides::{Guide, GuideFlip};
    let folder = crate::testing::settings::Folder::new("guides-kept");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    prepare(&ctx, &shell, 1.0);
    let checked = |state: &State, id| registry().action(id).and_then(|a| a.checked(state));
    let state = shell.state(&ctx, true, false);
    let guides = state.checked.contains(ActionId::GUIDES);
    assert_eq!((guides, state.guide), (false, Guide::RulesOfThirds));
    assert_eq!(checked(&state, ActionId::GUIDE_TYPES[1]), Some(true));
    // With no photo, nothing.
    let none = shell.state(&ctx, false, false);
    shell.run(ActionId::GUIDES, &none, &ctx, &[]);
    shell.run(ActionId::GUIDE_TYPES[7], &none, &ctx, &[]);
    assert!(!shell.guides);
    assert_eq!(shell.guide.kind, Guide::RulesOfThirds);
    // Guides on and off.
    shell.run(ActionId::GUIDES, &state, &ctx, &[]);
    assert!(shell.guides);
    let state = shell.state(&ctx, true, false);
    assert_eq!(checked(&state, ActionId::GUIDES), Some(true));
    shell.run(ActionId::GUIDES, &state, &ctx, &[]);
    assert!(!shell.guides);
    // Rules of thirds takes no flip.
    let state = shell.state(&ctx, true, false);
    let flip = registry().action(ActionId::GUIDE_FLIPS[3]).expect("Both");
    assert!(!flip.enabled(&state));
    assert_eq!(
        actions::why_unavailable(ActionId::GUIDE_FLIPS[3], &state),
        Some("guides-flip-unavailable")
    );
    // The golden spiral, chosen, turns them on and takes one.
    shell.run(ActionId::GUIDE_TYPES[7], &state, &ctx, &[]);
    assert!(shell.guides);
    let state = shell.state(&ctx, true, false);
    assert_eq!(checked(&state, ActionId::GUIDE_TYPES[7]), Some(true));
    assert_eq!(checked(&state, ActionId::GUIDE_TYPES[1]), Some(false));
    shell.run(ActionId::GUIDE_FLIPS[3], &state, &ctx, &[]);
    let state = shell.state(&ctx, true, false);
    assert_eq!(checked(&state, ActionId::GUIDE_FLIPS[3]), Some(true));
    keeper.frame(std::time::Instant::now(), &shell.to_settings(&ctx));
    keeper.flush();
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.guides.kind, Guide::GoldenSpiral);
    assert_eq!(settings.guides.flip, GuideFlip::Both);
}
