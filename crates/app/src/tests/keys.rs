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

//! Keys: what each reaches, and in which order.

use apertrust_ui::testing::harness;

use super::*;
use crate::testing::actions::registry;

#[test]
fn a_key_from_settings_runs_its_action_and_a_clashing_one_is_refused() {
    let settings = Settings {
        keys: BTreeMap::from([
            ("settings".to_owned(), vec!["Ctrl+K".to_owned()]),
            // Ctrl+Q quits.
            ("full-screen".to_owned(), vec!["Ctrl+Q".to_owned()]),
        ]),
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Windows, &settings);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(!harness.state().settings_open());
    let keymap = &harness.state().shell.keymap;
    let keys: Vec<_> = keymap
        .keys(ActionId::SETTINGS)
        .iter()
        .map(|k| k.text(OperatingSystem::Windows))
        .collect();
    assert_eq!(keys, ["Ctrl+K"]);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run();
    assert!(harness.state().settings_open());
    let keymap = &harness.state().shell.keymap;
    assert_eq!(
        keymap.keys(ActionId::FULL_SCREEN),
        Keymap::defaults(registry(), OperatingSystem::Windows).keys(ActionId::FULL_SCREEN)
    );
    // Both stay in settings as they were.
    assert_eq!(keymap.overrides(), &settings.keys);
}

/// The app's keys read first, as its frame reads them, then a point picker on the photo
/// (`docs/pickers.md`, On the photo), of the kinds it takes, and what each asked for.
struct Picking {
    shell: Shell,
    kind: PickerKind,
    pressed: Vec<ActionId>,
    sent: Vec<PhotoModeCommand>,
}

/// With the picker on the photo focused, its keys reach it before the app's actions,
/// as a focused slider's do: → and Space are Next Photo's, ← and Backspace Previous
/// Photo's, and here ↑ and Delete open Settings. Without the focus, the actions take
/// them and the picker hears none. Space switches only a picker that takes both kinds;
/// one that takes a point alone keeps it from Next Photo all the same (decision 105).
#[test]
fn the_focused_picker_takes_its_keys_before_the_app_s_actions() {
    use apertrust_engine::session::{PhotoModeRef, Region};
    let settings = Settings {
        keys: BTreeMap::from([(
            "settings".to_owned(),
            vec!["ArrowUp".to_owned(), "Delete".to_owned()],
        )]),
        ..Settings::default()
    };
    for kind in [PickerKind::PointArea, PickerKind::Point] {
        let mut harness = harness()
            .with_size(egui::vec2(800.0, 600.0))
            .with_context_setup(|ctx| {
                apertrust_ui::install(ctx, Theme::default());
                registry_keys_only(ctx);
            })
            .build_ui_state(
                |ui, picking: &mut Picking| {
                    let ctx = ui.ctx().clone();
                    let state = State {
                        photos: 2,
                        ..picking.shell.state(&ctx, true, false)
                    };
                    let keys = actions::read(&ctx, picking.shell.bound(), &state);
                    picking.pressed.extend(keys.pressed);
                    let photo = egui::Rect::from_min_size(
                        egui::pos2(100.0, 100.0),
                        egui::vec2(400.0, 300.0),
                    );
                    let on = pickers::OnPhoto {
                        picker: PhotoModeRef::ColourPicker,
                        kind: picking.kind,
                        area: photo,
                        photo,
                        fitted: photo.size(),
                        pixels: [400, 300],
                        region: Region::Point([0.5, 0.5]),
                        switched: Region::Area([0.02, 0.02, 0.98, 0.98]),
                        colour: egui::Color32::GRAY,
                        name: "",
                        label: "",
                        badge: apertrust_ui::Icon::Pick,
                        panning: false,
                    };
                    picking.sent.extend(pickers::on_photo(ui, &on).commands);
                },
                Picking {
                    shell: Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac),
                    kind,
                    pressed: Vec::new(),
                    sent: Vec::new(),
                },
            );
        harness.run();
        let keys = [
            Key::ArrowRight,
            Key::Space,
            Key::ArrowLeft,
            Key::Backspace,
            Key::ArrowUp,
            Key::Delete,
        ];
        for key in keys {
            harness.key_press(key);
            harness.run();
        }
        assert_eq!(
            harness.state().pressed,
            [ActionId::SETTINGS, ActionId::SETTINGS]
        );
        assert_eq!(harness.state().sent, []);

        harness.state_mut().pressed.clear();
        harness
            .get_by(|node| node.role() == Role::Group && node.value().is_some())
            .focus();
        harness.run();
        for key in keys.into_iter().chain([Key::Escape]) {
            harness.key_press(key);
            harness.run();
        }
        assert_eq!(harness.state().pressed, []);
        let point = |x: f32, y: f32| PhotoModeCommand::Point {
            at: [x, y],
            done: true,
            keys: Default::default(),
        };
        let switched = (kind == PickerKind::PointArea).then_some(PhotoModeCommand::Switch);
        let sent: Vec<_> = [
            Some(point(0.5 + 1.0 / 400.0, 0.5)),
            switched,
            Some(point(0.5 - 1.0 / 400.0, 0.5)),
            Some(PhotoModeCommand::Reset),
            Some(point(0.5, 0.5 - 1.0 / 300.0)),
            Some(PhotoModeCommand::Reset),
            Some(PhotoModeCommand::Off),
        ]
        .into_iter()
        .flatten()
        .collect();
        assert_eq!(harness.state().sent, sent, "{kind:?}");
    }
}

#[test]
fn a_press_a_window_move_was_handed_off_from_is_released_for_egui() {
    let ctx = egui::Context::default();
    let at = egui::pos2(300.0, 20.0);
    let press = egui::RawInput {
        events: vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    run_frame(&ctx, press, |_| {});
    assert!(ctx.input(|i| i.pointer.primary_down()));
    let mut next = egui::RawInput::default();
    release_after_drag(&ctx, &mut next);
    let releases = |input: &egui::RawInput| {
        input
            .events
            .iter()
            .filter(|e| matches!(e, egui::Event::PointerButton { pressed: false, .. }))
            .count()
    };
    assert_eq!(releases(&next), 1);
    run_frame(&ctx, next, |_| {});
    assert!(!ctx.input(|i| i.pointer.primary_down()));
    // Once released, nothing more is given.
    let mut after = egui::RawInput::default();
    release_after_drag(&ctx, &mut after);
    assert_eq!(releases(&after), 0);
}

/// The rating's keys (decision 110) on the active photo, here rejected with 2 stars
/// and the red label: 3 rates it 3 stars; R and a label go the way the photo lacks
/// them, R and F1 off, F4 on. With no photo that takes a rating they rest, and with a
/// slider focused its digits are the slider's, F1 still the label's.
#[test]
fn the_rating_keys_rate_the_active_photo_and_a_focused_slider_keeps_the_digits() {
    use apertrust_engine::session::{Rating, RatingChange};
    let rated = Rating {
        stars: 2,
        rejected: true,
        labels: 0b1,
    };
    // Each pressed and let go, so a second press is no repeat.
    let change = |harness: &mut Harness<'_, Bench>, key: Key| {
        press(harness, Modifiers::NONE, key, key);
        harness.event(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        harness.run();
        let sent = harness.state_mut().take_commands();
        sent.into_iter().find_map(|command| match command {
            Command::Rate { change, .. } => Some(change),
            _ => None,
        })
    };
    // The session tells the photo's rating, `photo`'s, through every command sent.
    let told = |harness: &mut Harness<'_, Bench>, photo: &str| {
        let through = harness.state().record.count();
        let photo = PathBuf::from(photo);
        let state = apertrust_engine::session::RatingState {
            through,
            photo,
            rating: rated,
        };
        harness.state().queue(Event::Rating(state));
        harness.run();
    };
    // As each press finds the photo: as the session told it.
    let rate = |harness: &mut Harness<'_, Bench>, key: Key| {
        told(harness, OPEN_PHOTO);
        change(harness, key)
    };
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    assert_eq!(rate(&mut harness, Key::Num3), Some(RatingChange::Stars(3)));
    assert_eq!(rate(&mut harness, Key::Num0), Some(RatingChange::Stars(0)));
    let unrejected = Some(RatingChange::Rejected(false));
    assert_eq!(rate(&mut harness, Key::R), unrejected);
    let red_off = Some(RatingChange::Label {
        label: 0,
        on: false,
    });
    assert_eq!(rate(&mut harness, Key::F1), red_off);
    let blue_on = Some(RatingChange::Label { label: 3, on: true });
    assert_eq!(rate(&mut harness, Key::F4), blue_on);
    // Another photo's rating told: the photo open takes none.
    told(&mut harness, "/photos/other.ARW");
    assert_eq!(change(&mut harness, Key::Num3), None);
    // Exposure's slider focused, its section open.
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.run();
    (harness.get_by_role_and_label(Role::Slider, "Exposure")).focus();
    harness.run();
    assert_eq!(rate(&mut harness, Key::Num3), None);
    assert_eq!(rate(&mut harness, Key::F1), red_off);
}

#[test]
fn ctrl_comma_opens_settings() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    assert!(harness.query_by_label("Close").is_none());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
    // In a modal window of the host's, with its Close button, as Windows and Linux
    // have it.
    let hosted = harness.state().host.0.borrow().shown;
    assert_eq!(hosted.map(|s| s.form), Some(dialog_host::Form::Modal));
    assert!(harness.state().host.0.borrow().settings[0].0.close_button);
    // While the dialog is open, Ctrl+, again changes nothing, and Ctrl+O opens no file
    // dialog over it: the window is modal.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
    assert_eq!(harness.state().host.0.borrow().settings.len(), 1);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    harness.run();
    assert!(harness.state().stand.person().asked.is_empty());
}

#[test]
fn a_double_click_on_about_s_item_or_back_leaves_about_open() {
    use about::Page;
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // Two clicks 0.12 s apart, within egui's 0.3 s for a double-click, with frames
    // between them as a window repaints, in which the dialog lays itself out and
    // shows: the first click opens it, the second lands on it or on the scrim.
    let double_click = |harness: &mut Harness<'_, Bench>, at: egui::Pos2| {
        harness.run_steps(30);
        let click = vec![
            egui::Event::PointerMoved(at),
            pointer(at, true),
            pointer(at, false),
        ];
        let frames = [click.clone(), Vec::new(), Vec::new(), Vec::new(), click];
        for events in frames {
            let now = harness.ctx.input(|i| i.time);
            harness.input_mut().time = Some(now + 0.03);
            frame(harness, events);
        }
        // The harness keeps a time it is given: back to its own steps.
        harness.input_mut().time = None;
        harness.run();
    };
    // Help › About Apertrust, in the menu button's menu.
    alt(&mut harness, Key::H, Some("h"));
    let item = harness
        .get_by_role_and_label(Role::MenuItem, "About Apertrust")
        .rect()
        .center();
    double_click(&mut harness, item);
    assert_eq!(harness.state().shell.about.page(), Some(Page::About));
    // Back's second click lands outside About, narrower than Credits.
    harness
        .get_by_role_and_label(Role::Button, "Credits")
        .click();
    harness.run();
    let back = harness
        .get_by_role_and_label(Role::Button, "Back")
        .rect()
        .center();
    double_click(&mut harness, back);
    assert_eq!(harness.state().shell.about.page(), Some(Page::About));
}

/// A click at `at`: the pointer there, pressed and let go in one frame.
fn click_at(harness: &mut Harness<'_, Bench>, at: egui::Pos2) {
    harness.run_steps(30);
    frame(
        harness,
        [
            egui::Event::PointerMoved(at),
            pointer(at, true),
            pointer(at, false),
        ],
    );
    harness.run();
}

/// About chosen from the menu by Return, not a click, gives the focus back on closing to
/// the menu button that opened the menu, not to the menu's item, which is gone.
#[test]
fn about_chosen_by_return_gives_the_focus_back_to_the_menu_button() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Menu").focus();
    harness.run();
    alt(&mut harness, Key::H, Some("h"));
    // A letter moves to the next item starting with it, About Apertrust.
    alt_with(&mut harness, Modifiers::NONE, Key::A, Some("a"));
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().shell.about.page(), Some(about::Page::About));
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert_eq!(harness.state().shell.about.page(), None);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Menu")
            .is_focused()
    );
}

#[test]
fn help_opens_about_and_its_pages_go_one_step_in_and_back() {
    use about::Page;
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    let page = |harness: &Harness<'_, Bench>| harness.state().shell.about.page();
    // Help › About Apertrust, the menu opened by its keys with the menu button focused,
    // which gets the focus back as the menu closes.
    let open = |harness: &mut Harness<'_, Bench>| {
        harness.get_by_role_and_label(Role::Button, "Menu").focus();
        harness.run();
        alt(harness, Key::H, Some("h"));
        harness
            .get_by_role_and_label(Role::MenuItem, "About Apertrust")
            .click();
        harness.run();
    };
    let focused = |harness: &Harness<'_, Bench>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .is_focused()
    };
    // The item runs the action: About opens, named for screen readers, its version the
    // banner's, nothing focused, so no button is drawn highlighted.
    open(&mut harness);
    assert_eq!(page(&harness), Some(Page::About));
    harness.get_by_role_and_label(Role::Dialog, "About Apertrust");
    let version = apertrust_base::log::full_version(apertrust_base::program!());
    assert!(
        harness
            .query_by_label(&format!("Version {version}"))
            .is_some()
    );
    assert!(!focused(&harness, "Credits"));
    // Tab goes between the version line and its buttons alone: the dialog itself is no
    // Tab stop.
    let line = format!("Version {version}");
    for button in [line.as_str(), "Credits", "Licence", line.as_str()] {
        harness.key_press(Key::Tab);
        harness.run();
        assert!(focused(&harness, button), "{button}");
    }
    // While it is open, the view's keys rest.
    assert!(
        harness
            .state()
            .shell
            .state(&harness.ctx, true, false)
            .dialog
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(page(&harness), None);
    // Closed, it gives the focus back to what had it as it opened: the menu button the
    // menu gave it back to.
    assert!(focused(&harness, "Menu"));

    // A click outside it closes it, and so does a click on it off its buttons.
    open(&mut harness);
    click_at(&mut harness, egui::pos2(20.0, 580.0));
    assert_eq!(page(&harness), None);
    assert!(focused(&harness, "Menu"));
    open(&mut harness);
    let logo = harness
        .get_by_role_and_label(Role::Image, "Apertrust")
        .rect();
    click_at(&mut harness, logo.center());
    assert_eq!(page(&harness), None);
    assert!(focused(&harness, "Menu"));

    // Credits and Licence go one step in; a click there moves no focus, so no button is
    // drawn highlighted. A click inside stays, and Esc comes back, the button they were
    // opened from focused, since Esc is a key.
    for (button, title) in [("Credits", "Credits"), ("Licence", "Licence")] {
        open(&mut harness);
        harness.get_by_role_and_label(Role::Button, button).click();
        harness.run();
        let shown = if button == "Credits" {
            Page::Credits
        } else {
            Page::Licence
        };
        assert_eq!(page(&harness), Some(shown));
        assert!(!focused(&harness, "Back"));
        let heading = harness.get_by_label(title).rect();
        click_at(&mut harness, heading.center());
        assert_eq!(page(&harness), Some(shown));
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(page(&harness), Some(Page::About));
        assert!(focused(&harness, button));
        harness.get_by_role_and_label(Role::Button, button).click();
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Back").click();
        harness.run();
        assert_eq!(page(&harness), Some(Page::About));
        // From a page, a click outside closes the dialog.
        harness.get_by_role_and_label(Role::Button, button).click();
        harness.run();
        click_at(&mut harness, egui::pos2(20.0, 580.0));
        assert_eq!(page(&harness), None);
    }

    // Steps taken with the mouse move no focus, so no button is drawn highlighted:
    // into Credits and back again.
    open(&mut harness);
    let credits = harness
        .get_by_role_and_label(Role::Button, "Credits")
        .rect();
    click_at(&mut harness, credits.center());
    assert_eq!(page(&harness), Some(Page::Credits));
    assert!(!focused(&harness, "Back"));
    let back = harness.get_by_role_and_label(Role::Button, "Back").rect();
    click_at(&mut harness, back.center());
    assert_eq!(page(&harness), Some(Page::About));
    assert!(!focused(&harness, "Credits"));

    // By keyboard the focus follows: Tab past the version line to Credits, Enter goes
    // in with Back focused, Esc comes back with Credits focused.
    for _ in 0..2 {
        harness.key_press(Key::Tab);
        harness.run();
    }
    assert!(focused(&harness, "Credits"));
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(page(&harness), Some(Page::Credits));
    assert!(focused(&harness, "Back"));
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert_eq!(page(&harness), Some(Page::About));
    assert!(focused(&harness, "Credits"));
}

#[test]
fn ctrl_1_to_5_choose_the_tools_panel_s_tabs() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    let keys = [Key::Num2, Key::Num4, Key::Num5];
    let names = ["Adjust", "Geometry", "Effects"];
    for (tab, (key, name)) in [1, 3, 4].into_iter().zip(keys.into_iter().zip(names)) {
        harness.key_press_modifiers(Modifiers::COMMAND, key);
        harness.run();
        assert_eq!(harness.state().shell.workspace.panel_tab, tab);
        let node = harness.get_by_role_and_label(Role::Tab, name);
        let selected = node.accesskit_node().toggled();
        assert_eq!(selected, Some(egui::accesskit::Toggled::True), "{name}");
    }
    // Detail, with no tool built yet, is drawn disabled and its key does nothing.
    let detail = harness.get_by_role_and_label(Role::Tab, "Detail");
    assert!(detail.accesskit_node().is_disabled());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 4);
    // The Photos tab is the first: chosen by Ctrl+1, and not drawn disabled.
    let photos = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert!(!photos.accesskit_node().is_disabled());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
    // A click on a tab runs the same action.
    harness.get_by_role_and_label(Role::Tab, "Geometry").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 3);
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
}

/// Raw and History, the sixth and seventh tabs, have their actions, `panel-tab-6` and
/// `panel-tab-7`, with no default key: Ctrl+6 is Ctrl+− on French AZERTY keyboards, so
/// the keymap refuses it as scale-down's. A key Settings gives one chooses its tab, and
/// a click on the tab does, where it has room and from », where it folds.
#[test]
fn the_history_tab_is_chosen_by_its_action_its_click_and_a_key_given_it() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num6);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    // At the panel's usual width History folds into », whose item chooses it.
    harness.get_by_label("More tabs").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "History")
        .click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);
    // So does Raw, which folds with it.
    harness.get_by_label("More tabs").click();
    harness.run();
    harness.get_by_role_and_label(Role::MenuItem, "Raw").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 5);
    // Wide enough for every tab, a click on it.
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.state_mut().shell.panel_width = Some(560.0);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "History").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);

    let given = |key: &str| Settings {
        keys: BTreeMap::from([("panel-tab-7".to_owned(), vec![key.to_owned()])]),
        ..Settings::default()
    };
    let (_, warnings) = Keymap::load(registry(), OperatingSystem::Windows, &given("Ctrl+6").keys);
    assert_eq!(
        warnings,
        ["keys.panel-tab-7: Ctrl+6 clashes with zoom-out; default keys kept"]
    );
    let settings = given("Ctrl+Shift+Y");
    let (_, warnings) = Keymap::load(registry(), OperatingSystem::Windows, &settings.keys);
    assert_eq!(warnings, Vec::<String>::new());
    let mut harness = bench_with(OperatingSystem::Windows, &settings);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Y);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);
}

/// A section drawn as the Tools panel draws one, peeking while the keys the app's frame
/// reads hold Peek ([`actions::read`]), under a modal dialog where `dialog` says so. The
/// real frame cannot be read for it: it hands each section the same peek, which the
/// header shows only as its fill, which AccessKit does not carry, and neither the shell
/// nor the app keeps it; so the test reads the keys and the section's output here.
struct Peeking {
    shell: Shell,
    dialog: bool,
    held: Vec<ActionId>,
    peeking: bool,
}

#[test]
fn holding_h_still_peeks_but_not_while_typing_nor_in_a_dialog() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 300.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, peeking: &mut Peeking| {
                let ctx = ui.ctx().clone();
                let shown = (peeking.dialog).then_some(dialog_host::Shown {
                    form: dialog_host::Form::Modal,
                    focused: true,
                });
                let state = peeking.shell.state(&ctx, true, false);
                let state = with_dialogs(state, false, shown);
                let keys = actions::read(&ctx, peeking.shell.bound(), &state);
                peeking.held.clone_from(&keys.held);
                let out = Section::new("Exposure", true)
                    .edits()
                    .peek(keys.held.contains(&ActionId::PEEK))
                    .show(ui, |ui| {
                        SliderRow::new("Brightness", 0.0, -100.0..=100.0).show(ui);
                    });
                peeking.peeking = out.peeking;
            },
            Peeking {
                shell: Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Windows),
                dialog: false,
                held: Vec::new(),
                peeking: false,
            },
        );
    harness.run();
    let header = harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .rect();
    harness.hover_at(header.center());
    harness.key_down(Key::H);
    harness.run();
    assert_eq!(harness.state().held, vec![ActionId::PEEK]);
    assert!(harness.state().peeking);
    harness.key_up(Key::H);
    harness.run();
    assert!(!harness.state().peeking);

    // With the header in focus, the pointer elsewhere.
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.event(egui::Event::PointerGone);
    harness.key_down(Key::H);
    harness.run();
    assert!(harness.state().peeking);
    harness.key_up(Key::H);
    harness.run();

    // An H typed in a value field is typing: a digit typed on the slider opens its field.
    harness
        .get_by_role_and_label(Role::Slider, "Brightness")
        .focus();
    harness.run();
    harness.event(egui::Event::Text("1".to_owned()));
    harness.run();
    assert!(harness.query_by_label("Brightness: exact value").is_some());
    harness.hover_at(header.center());
    harness.key_down(Key::H);
    harness.run();
    assert!(harness.state().held.is_empty());
    assert!(!harness.state().peeking);
    harness.key_up(Key::H);
    harness.key_press(Key::Escape);
    harness.run();

    // Nor does the view's H reach behind a dialog.
    harness.state_mut().dialog = true;
    harness.run();
    harness.hover_at(header.center());
    harness.key_down(Key::H);
    harness.run();
    assert!(harness.state().held.is_empty());
    assert!(!harness.state().peeking);
}

#[test]
fn a_tooltip_carries_its_key_in_the_platform_s_spelling() {
    for (os, keys) in [
        (OperatingSystem::Windows, "Ctrl+Shift+C"),
        (OperatingSystem::Nix, "Ctrl+Shift+C"),
        (OperatingSystem::Mac, "Shift+Cmd+C"),
    ] {
        let mut harness = bench(os);
        harness.run();
        let copy = harness.get_by_role_and_label(Role::Button, "Copy edit");
        assert_eq!(copy.accesskit_node().data().keyboard_shortcut(), Some(keys));
        copy.hover();
        harness.run();
        let tip = format!("Copy edit ({keys})");
        assert!(harness.query_by_label(&tip).is_some(), "{tip}");
    }
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let geometry = harness.get_by_role_and_label(Role::Tab, "Geometry");
    assert_eq!(
        geometry.accesskit_node().data().keyboard_shortcut(),
        Some("Cmd+4")
    );
    geometry.hover();
    harness.run();
    assert!(harness.query_by_label("Geometry (Cmd+4)").is_some());
    // The Photos tab is the first.
    let photos = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert_eq!(
        photos.accesskit_node().data().keyboard_shortcut(),
        Some("Cmd+1")
    );
    photos.hover();
    harness.run();
    assert!(harness.query_by_label("Photos (Cmd+1)").is_some());
    // Reset has no key by default, as darktable's discard history, so its tooltip is
    // its name alone.
    let reset = harness.get_by_role_and_label(Role::Button, "Reset");
    assert_eq!(reset.accesskit_node().data().keyboard_shortcut(), None);
}

/// This restates egui-winit's substitution rather than testing it: egui has no Й, so
/// egui-winit sends Ctrl+Й on a Ukrainian keyboard with the key it sits on, Q, in the
/// logical key's place, the same event as a Latin Ctrl+Q. The registry needs nothing
/// more for Ctrl shortcuts, which type no text.
#[test]
fn ctrl_with_a_ukrainian_letter_arrives_as_the_latin_key_it_sits_on() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    press_in_frame(&mut harness, Modifiers::COMMAND, Key::Q);
    assert!(commanded(&harness, &egui::ViewportCommand::Close), "Quit");
    // Ctrl+Б, on the comma's key, in an app that has not quit.
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    press(&harness, Modifiers::COMMAND, Key::Comma, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
}

/// A plain L in one frame, as egui-winit sends it: the press, what it typed, the release.
fn type_l(harness: &mut Harness<'_, Bench>, typed: &str) {
    let key = |pressed| egui::Event::Key {
        key: Key::L,
        physical_key: Some(Key::L),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = &mut harness.input_mut().events;
    events.extend([key(true), egui::Event::Text(typed.to_owned()), key(false)]);
    harness.run();
}

#[test]
fn a_plain_letter_runs_unless_its_press_typed_another_key_s_character() {
    let mut harness = bench(OperatingSystem::Windows);
    // L chooses Collections' tab from another.
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.run();
    // AltGr+L types ł on a Polish keyboard, and arrives as L.
    type_l(&mut harness, "ł");
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    // Д is the Ukrainian layout's own letter on the L key.
    type_l(&mut harness, "д");
    assert_eq!(harness.state().shell.workspace.panel_tab, COLLECTIONS);
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    type_l(&mut harness, "l");
    assert_eq!(harness.state().shell.workspace.panel_tab, COLLECTIONS);
}

#[test]
fn a_digit_under_a_symbol_still_chooses_its_tab_but_a_letter_under_one_does_not_quit() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // French AZERTY types ' on the 4 key.
    press(&harness, Modifiers::COMMAND, Key::Quote, Key::Num4);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 3);
    // Dvorak types ' where QWERTY has Q: Ctrl+' is not Ctrl+Q.
    press(&harness, Modifiers::COMMAND, Key::Quote, Key::Q);
    harness.step();
    assert!(!commanded(&harness, &egui::ViewportCommand::Close));
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 3);
    // Czech types + on the 1 key: the digit comes before Ctrl++, so the press is the
    // Photos tab's, and never zooms.
    press(&harness, Modifiers::COMMAND, Key::Plus, Key::Num1);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
}

#[test]
fn a_disabled_action_s_key_does_nothing() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // The photo zoomed in as far as it goes, by Ctrl+=: for the bench's small photo,
    // Fill.
    for _ in 0..12 {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
        harness.run();
    }
    let largest = harness.state().shell.zoom.zoomed;
    assert_eq!(largest.scale, zoom::Scale::Fill);
    harness.state_mut().forget_sent();
    for (modifiers, key) in [
        // Nothing to undo or redo yet, nor any edit to copy, nor a next photo.
        (Modifiers::COMMAND, Key::Z),
        (Modifiers::COMMAND, Key::Y),
        (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::C),
        (Modifiers::NONE, Key::Space),
        // Can't run now: Edit is showing, the photo is at the largest scale yet.
        (Modifiers::NONE, Key::E),
        (Modifiers::COMMAND, Key::Equals),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
    }
    assert!(harness.state().commands().is_empty());
    assert_eq!(harness.state().shell.zoom.zoomed, largest);
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
    // And their buttons are drawn disabled.
    for name in ["Undo", "Reset"] {
        let node = harness.get_by_role_and_label(Role::Button, name);
        assert!(node.accesskit_node().is_disabled(), "{name}");
    }
}

#[test]
fn ctrl_minus_equals_0_and_z_zoom_the_photo_in_order_of_scale() {
    for os in [OperatingSystem::Windows, OperatingSystem::Mac] {
        let mut harness = bench(os);
        // A 6000 × 4000 photo, which the Viewer fits below 50%.
        harness.state().open_sized([6000, 4000]);
        harness.run();
        let zoom = |harness: &Harness<'_, Bench>| harness.state().shell.zoom.zoomed.scale;
        let command = Modifiers::COMMAND;
        for (modifiers, key, scale) in [
            (command, Key::Minus, zoom::Scale::Small),
            (command, Key::Equals, zoom::Scale::Fit),
            (command, Key::Minus, zoom::Scale::Small),
            (command, Key::Num0, zoom::Scale::Fit),
            // With Shift, every photo, which with one is the same; Ctrl++ on a US
            // keyboard is Ctrl+Shift+=.
            (
                command.plus(Modifiers::SHIFT),
                Key::Minus,
                zoom::Scale::Small,
            ),
            (command.plus(Modifiers::SHIFT), Key::Plus, zoom::Scale::Fit),
            // Up from Fit to Fill, the Viewer's room not the photo's shape, then 50%,
            // then Z to 100% and back to Fit.
            (command, Key::Equals, zoom::Scale::Fill),
            (command, Key::Equals, zoom::Scale::Factor(0.5)),
            (Modifiers::NONE, Key::Z, zoom::Scale::Factor(1.0)),
            (Modifiers::NONE, Key::Z, zoom::Scale::Fit),
        ] {
            harness.key_press_modifiers(modifiers, key);
            harness.run();
            assert_eq!(zoom(&harness), scale, "{os:?}: {modifiers:?} {key:?}");
        }
        // The interface keeps its size.
        assert_eq!(harness.ctx.zoom_factor(), 1.0, "{os:?}");
    }
}

#[test]
fn z_at_the_pointer_zooms_there() {
    let mut harness = bench(OperatingSystem::Windows);
    // A photo of the Viewer's room's shape, eight times its size, fitted at 12.5%, the
    // pointer over it 300 physical pixels right of its middle.
    harness.state().open_sized([6000, 4000]);
    harness.run();
    let room = harness.state().shell.zoom.room.expect("the photo live");
    let (width, height) = (room.bounds.0 * 8, room.bounds.1 * 8);
    harness.state().open_sized([width, height]);
    harness.run();
    let (width, fit) = (width as f32, 0.125);
    // The photo's area, as the Viewer says the pointer is over it, from the window's
    // middle, which the photo covers.
    harness.hover_at(egui::pos2(500.0, 330.0));
    harness.run();
    let area = harness
        .state()
        .shell
        .zoom
        .pointed
        .expect("the pointer over the photo");
    let pointer = area.center() + egui::vec2(300.0, 0.0);
    harness.hover_at(pointer);
    harness.run();
    harness.key_press(Key::Z);
    harness.run();
    // At 100%, the photo's point that was under it, 0.5 + 300 / (width × fit) across,
    // still is.
    let zoomed = harness.state().shell.zoom.zoomed;
    assert_eq!(zoomed.scale, zoom::Scale::Factor(1.0));
    let under = zoomed.centre[0] + 300.0 / width;
    let fitted = width * fit;
    assert!((under - (0.5 + 300.0 / fitted)).abs() < 1e-5, "{zoomed:?}");
    assert_eq!(zoomed.centre[1], 0.5);
    // Ctrl+= steps about it too: from Fit to 50%.
    let fit = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Num0);
        harness.run();
        assert_eq!(harness.state().shell.zoom.zoomed, zoom::Zoomed::FIT);
    };
    fit(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
    harness.run();
    let zoomed = harness.state().shell.zoom.zoomed;
    assert_eq!(zoomed.scale, zoom::Scale::Factor(0.5));
    let under = zoomed.centre[0] + 300.0 / (width * 0.5);
    assert!((under - (0.5 + 300.0 / fitted)).abs() < 1e-5, "{zoomed:?}");
    // With the pointer elsewhere, about the view's centre.
    fit(&mut harness);
    harness.hover_at(egui::pos2(5.0, 5.0));
    harness.run();
    harness.key_press(Key::Z);
    harness.run();
    let centred = zoom::Zoomed {
        scale: zoom::Scale::Factor(1.0),
        centre: [0.5, 0.5],
    };
    assert_eq!(harness.state().shell.zoom.zoomed, centred);
    // A menu's choice zooms about the view's centre, wherever the pointer is.
    fit(&mut harness);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 600.0));
    harness.state_mut().shell.zoom.pointed = Some(window);
    alt(&mut harness, Key::V, Some("v"));
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Zoom to 100%")
        .click();
    harness.run();
    assert_eq!(harness.state().shell.zoom.zoomed, centred);
}

#[test]
fn interface_size_keeps_its_menu_items_without_keys() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    alt(&mut harness, Key::V, Some("v"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Interface Size")
        .click();
    harness.run();
    assert!(menu_open(&harness, "Interface Size"));
    let item = Role::MenuItem;
    assert_eq!(
        menu_line(&harness, item, "Larger Interface"),
        (true, None, None)
    );
    assert_eq!(
        menu_line(&harness, item, "Smaller Interface"),
        (true, None, None)
    );
    // At its normal size already.
    assert_eq!(
        menu_line(&harness, item, "Normal Interface Size"),
        (false, None, None)
    );
    harness
        .get_by_role_and_label(item, "Larger Interface")
        .click();
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), 1.1);
}

#[test]
fn f6_moves_the_focus_from_region_to_region() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // Each region by the control F6 gives the focus to there: the Toolbar's menu button,
    // the viewer bar's first, the Tools panel's tab bar and the Browser's edge.
    let regions = ["Menu", "Proof margin", "Photos", "Browser width"];
    let region_of_focus = |harness: &Harness<'_, Bench>| {
        let name = focused_name(harness);
        regions.iter().position(|first| *first == name)
    };
    // Into the Toolbar, on its first control: the menu button; then each region in turn,
    // and round to the Toolbar again.
    for region in [0, 1, 2, 3, 0] {
        harness.key_press(Key::F6);
        harness.run();
        assert_eq!(region_of_focus(&harness), Some(region));
    }
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Menu")
            .is_focused()
    );
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F6);
    harness.run();
    assert_eq!(region_of_focus(&harness), Some(3));
    // On the Mac, with no menu button and no mark, on the first action that can run.
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.key_press(Key::F6);
    harness.run();
    let bar = toolbar(&harness);
    let first = harness
        .get_all_by_role(Role::Button)
        .filter(|b| bar.contains(b.rect().center()) && !b.accesskit_node().is_disabled())
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .expect("an action");
    assert!(first.is_focused());
    assert_eq!(focused_name(&harness), "Browser");
}

/// The region `rect`'s centre is in, as F6 and Tab go through them: 0 the Toolbar, 1 the
/// Viewer, its bar and the photo, 2 the Tools panel and 3 the Browser, told apart by the
/// Toolbar's bottom and the panels' edges, the Browser a column at the window's left.
fn region_in(harness: &Harness<'_, Bench>, rect: egui::Rect) -> usize {
    let edge = |name| harness.get_by_label(name).rect().center().x;
    let at = rect.center();
    if at.y <= toolbar(harness).bottom() {
        0
    } else if at.x <= edge("Browser width") {
        3
    } else if at.x >= edge("Tools panel width") {
        2
    } else {
        1
    }
}

/// What has the focus at each press of Tab with `modifiers`, from the widget that has it
/// round to it again.
fn tab_round(
    harness: &mut Harness<'_, Bench>,
    modifiers: Modifiers,
) -> Vec<(egui::Id, egui::Rect, String)> {
    let start = focused(harness).expect("a widget with the focus");
    let mut round = Vec::new();
    for _ in 0..200 {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        let id = focused(harness).expect("a widget with the focus");
        let rect = harness.get_by(|node| node.is_focused()).rect();
        round.push((id, rect, focused_name(harness)));
        if id == start {
            return round;
        }
    }
    panic!("Tab never came round: {round:?}");
}

/// Tab goes through the regions in F6's order (`docs/gui.md`, Keyboard and actions): from
/// the Toolbar's last control to the viewer bar's first, from the viewer bar's last to
/// the photo while it is zoomed past Fit, else to the Tools panel's first tab, from the
/// Tools panel's last to the Browser's first and from the Browser's last round to the
/// Toolbar's first, each region entered where F6 enters it. Shift+Tab goes the same way
/// back.
#[test]
fn tab_goes_through_the_regions_as_f6_does() {
    for zoomed in [false, true] {
        let mut harness = bench(OperatingSystem::Windows);
        harness.state().open_sized([6000, 4000]);
        harness.run();
        if zoomed {
            let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
            harness.state_mut().shell.zoom.zoomed = hundred;
            harness.run();
        }
        // From the Toolbar's first control, the menu button.
        harness.key_press(Key::F6);
        harness.run();
        assert_eq!(focused_name(&harness), "Menu");
        let forward = tab_round(&mut harness, Modifiers::NONE);
        let regions: Vec<usize> = (forward.iter())
            .map(|(_, rect, _)| region_in(&harness, *rect))
            .collect();
        // Each region once, in order, then the Toolbar's first again.
        let (last, through) = regions.split_last().expect("a round");
        let names: Vec<&str> = forward.iter().map(|(.., name)| name.as_str()).collect();
        assert!(through.is_sorted(), "{zoomed}: {names:?}");
        assert_eq!(*last, 0);
        let entered: Vec<&str> = (forward.windows(2).zip(regions.windows(2)))
            .filter(|(_, r)| r[0] != r[1])
            .map(|(w, _)| w[1].2.as_str())
            .collect();
        assert_eq!(entered, ["Proof margin", "Photos", "Browser width", "Menu"]);
        // The photo right after the viewer bar's last control while zoomed, and only then.
        let photo = (forward.iter()).position(|(id, ..)| *id == zoom::photo_view_id());
        let zoom_button = (forward.iter()).position(|(.., name)| name == "Zoom");
        assert_eq!(photo, zoom_button.filter(|_| zoomed).map(|at| at + 1));
        // Shift+Tab: the same round backwards.
        let back = tab_round(&mut harness, Modifiers::SHIFT);
        let ids = |round: &[(egui::Id, egui::Rect, String)]| -> Vec<egui::Id> {
            round.iter().map(|(id, ..)| *id).collect()
        };
        let mut expected = ids(&forward);
        let start = expected.pop().expect("the menu button");
        expected.reverse();
        expected.push(start);
        assert_eq!(ids(&back), expected);
    }
}

/// The Viewer's background takes clicks but no focus (#1056), and so does an Adjust photo
/// mode's press area while Freehand rotation is on: no stop Tab meets in the Viewer is unnamed,
/// and from the viewer bar's last control, Zoom, Tab goes straight to the Tools panel's
/// first tab at Fit, and to the photo, the Viewer's one stop past its bar, while zoomed.
#[test]
fn tab_meets_no_unnamed_stop_in_the_viewer() {
    for (zoomed, freehand_rotation) in [(false, false), (true, false), (false, true), (true, true)]
    {
        let mut harness = bench(OperatingSystem::Windows);
        harness.state().open_sized([6000, 4000]);
        harness.run();
        if freehand_rotation {
            told_on(&mut harness);
        }
        if zoomed {
            let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
            harness.state_mut().shell.zoom.zoomed = hundred;
            harness.run();
        }
        harness.key_press(Key::F6);
        harness.run();
        let round = tab_round(&mut harness, Modifiers::NONE);
        let names: Vec<&str> = round.iter().map(|(.., name)| name.as_str()).collect();
        let unnamed = (round.iter())
            .any(|(_, rect, name)| name.is_empty() && region_in(&harness, *rect) == 1);
        assert!(!unnamed, "{zoomed} {freehand_rotation}: {names:?}");
        let zoom_button = names.iter().position(|name| *name == "Zoom");
        let photos = names.iter().position(|name| *name == "Photos");
        let (Some(zoom_button), Some(photos)) = (zoom_button, photos) else {
            panic!("{zoomed} {freehand_rotation}: {names:?}");
        };
        let between: Vec<egui::Id> = (round[zoom_button + 1..photos].iter())
            .map(|(id, ..)| *id)
            .collect();
        let photo = zoomed.then(zoom::photo_view_id);
        assert_eq!(
            between,
            Vec::from_iter(photo),
            "{zoomed} {freehand_rotation}: {names:?}"
        );
    }
}

/// A control scrolled out of the Tools panel's list above it, under the Toolbar, is still
/// the Tools panel's: Tab from the Toolbar's last control goes to the viewer bar's first.
#[test]
fn tab_leaves_the_toolbar_for_the_viewer_bar_past_a_scrolled_tools_panel() {
    let mut harness = bench(OperatingSystem::Windows);
    for tool in [
        "white_balance",
        "exposure",
        "dynamic_range",
        "colour_balance",
    ] {
        harness.state_mut().shell.set_section_open(tool, true);
    }
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .hover();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -270.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(8);
    // White Balance's header, scrolled out of sight, lies under the Toolbar.
    let header = harness.get_by_role_and_label(Role::Button, "White Balance");
    assert!(toolbar(&harness).contains(header.rect().center()));
    // Tools, the Toolbar's last control.
    super::benches::toolbar_tools(&harness).focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness), "Proof margin");
}

/// A notice over the window is the Viewer's, which Tab reaches after the viewer bar's
/// controls, before the Tools panel's first tab, though at Fit nothing focusable lies
/// under it: the batch notice's Undo, and the start notice's Close, drawn at the frame's
/// end.
#[test]
fn tab_reaches_the_notices_over_the_window() {
    for button in ["Undo", "Close"] {
        let mut harness = bench(OperatingSystem::Windows);
        harness.run();
        if button == "Undo" {
            let time = harness.ctx.input(|i| i.time);
            let batch = Some(apertrust_engine::session::BatchId(1));
            harness.state_mut().batch_notice =
                Some(("Applied to 3 photos".to_owned(), batch, time));
        } else {
            harness.state_mut().notice = Some(recovery::Notice::AutomaticAgain);
        }
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Zoom").focus();
        harness.run();
        let mut names = Vec::new();
        for _ in 0..2 {
            harness.key_press(Key::Tab);
            harness.run();
            names.push(focused_name(&harness));
        }
        assert_eq!(names, [button, "Photos"]);
    }
}

/// Zoomed past Fit, a notice over the photo comes right after the photo's stop it lies
/// over, before the Tools panel's first tab.
#[test]
fn tab_reaches_a_notice_after_the_zoomed_photo() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.state().open_sized([6000, 4000]);
    harness.run();
    let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    harness.state_mut().shell.zoom.zoomed = hundred;
    let time = harness.ctx.input(|i| i.time);
    let batch = Some(apertrust_engine::session::BatchId(1));
    harness.state_mut().batch_notice = Some(("Applied to 3 photos".to_owned(), batch, time));
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Zoom").focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused(&harness), Some(zoom::photo_view_id()));
    let mut names = Vec::new();
    for _ in 0..2 {
        harness.key_press(Key::Tab);
        harness.run();
        names.push(focused_name(&harness));
    }
    assert_eq!(names, ["Undo", "Photos"]);
}

/// About keeps its own Tab, the window's regions resting under it: Tab and Shift+Tab stay
/// inside it from its opening, with nothing focused, on.
#[test]
fn tab_stays_inside_about() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        for _ in 0..4 {
            harness.key_press_modifiers(modifiers, Key::Tab);
            harness.run();
            assert!(
                focus_in_dialog(&harness, "About Apertrust"),
                "{modifiers:?}"
            );
        }
    }
}

/// Presses and releases a key in a frame of its own, and says whether that frame asked
/// to close the window.
fn closes(harness: &mut Harness<'_, Bench>, modifiers: Modifiers, key: Key) -> bool {
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        });
    }
    harness.step();
    harness
        .output()
        .viewport_output
        .values()
        .any(|v| v.commands.contains(&egui::ViewportCommand::Close))
}

#[test]
fn only_the_registry_s_quit_key_closes_the_window() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // egui's own Ctrl+Q would take these too.
    let ctrl = Modifiers::CTRL.plus(Modifiers::COMMAND);
    assert!(!closes(&mut harness, ctrl.plus(Modifiers::SHIFT), Key::Q));
    assert!(!closes(&mut harness, ctrl.plus(Modifiers::ALT), Key::Q));
    assert!(closes(&mut harness, ctrl, Key::Q));
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let cmd = Modifiers::MAC_CMD.plus(Modifiers::COMMAND);
    assert!(!closes(&mut harness, cmd.plus(Modifiers::ALT), Key::Q));
    assert!(closes(&mut harness, cmd, Key::Q));
}

#[test]
fn full_screen_and_quit_have_their_platform_s_keys() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let control_command = Modifiers::CTRL
        .plus(Modifiers::MAC_CMD)
        .plus(Modifiers::COMMAND);
    let full_screen = egui::ViewportCommand::Fullscreen(true);
    press_in_frame(&mut harness, control_command, Key::F);
    assert!(commanded(&harness, &full_screen), "Full Screen");
    harness.run();
    press_in_frame(
        &mut harness,
        Modifiers::MAC_CMD.plus(Modifiers::COMMAND),
        Key::Q,
    );
    assert!(commanded(&harness, &egui::ViewportCommand::Close), "Quit");
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::F11);
    assert!(commanded(&harness, &full_screen), "Full Screen");
}
