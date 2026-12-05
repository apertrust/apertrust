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

//! The start window: when it shows, where, and its keys.

use super::*;
use crate::testing::actions::registry;

/// What shows at the start (`docs/gui.md`, The start window): with nothing kept, or
/// Reopen what was open last off, the start window in place of the main window; with
/// what was kept reopening, a path from the command line, or Open With's files still
/// being looked at, the main window. A refusal of what was handed over is asked over the
/// main window, which becomes the start window once it is answered.
#[test]
fn the_start_window_shows_at_the_start_with_nothing_to_open() {
    let kept = last(None);
    let starts = |last: Option<&recents::Last>, on: bool| {
        let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
        reopen(last, on, &mut m, &mut sender(&mut sent));
        shows_start(opened(&m), false, false, false)
    };
    assert!(starts(None, true), "nothing kept");
    assert!(starts(Some(&kept), false), "reopen off");
    assert!(!starts(Some(&kept), true), "what was open last reopening");
    let mut m = crate::testing::mirror::mirror();
    let alone = vec![PathBuf::from("/photos/a.ARW")];
    open_alone(alone, &mut any_zoom(), &mut m, &mut sender(&mut Vec::new()));
    assert!(!shows_start(opened(&m), false, false, false));
    let mut m = crate::testing::mirror::mirror();
    open_folder(
        PathBuf::from("/photos"),
        &mut m,
        &mut sender(&mut Vec::new()),
    );
    assert!(!shows_start(opened(&m), false, false, false));
    // The command line's paths or Finder's files, looked at off this thread, then
    // refused.
    let nothing = opened(&crate::testing::mirror::mirror());
    assert!(!shows_start(nothing, true, false, false));
    assert!(!shows_start(nothing, false, true, false));
    assert!(shows_start(nothing, false, false, false));
    // Shown, it stays while a dialog or a drop asks over it.
    assert!(shows_start(nothing, true, true, true));
}

/// The start window's place: its size at the interface's scale, centred on the main
/// window's last normal placement, the main window's own kept as it was; with no place
/// kept, none, for the system to choose.
#[test]
fn the_start_window_stands_centred_where_the_main_window_was() {
    let main = settings::Window {
        size: Some([1400.0, 900.0]),
        position: Some(settings::Position {
            pixels: [200.0, 100.0],
            scale_factor: 2.0,
        }),
        maximized: true,
    };
    let start = start_placement(&main, 1.0);
    assert_eq!(start.size, Some([820.0, 520.0]));
    // (1400 - 820) / 2 = 290 points, 580 pixels at 2; (900 - 520) / 2 = 190, 380.
    let at = start.position.expect("a place");
    assert_eq!(at.pixels, [780.0, 480.0]);
    assert_eq!(at.scale_factor, 2.0);
    assert!(!start.maximized);
    let larger = start_placement(&main, 1.5);
    assert_eq!(larger.size, Some([1230.0, 780.0]));
    let first = settings::Window {
        size: None,
        position: None,
        maximized: false,
    };
    assert_eq!(start_placement(&first, 1.0).position, None);
}

/// The start window's menus and keys: as with a modeless dialog's window with the focus,
/// what needs something open or acts on the main window rests; the ways in, Settings and
/// Quit stay, and Close Window closes it, but under a modal dialog or alert.
#[test]
fn the_start_window_rests_what_acts_on_the_main_window() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let state = in_start(shell.state(&ctx, false, false));
    let enabled = |id, state: &State| registry().action(id).is_some_and(|a| a.enabled(state));
    for id in [
        ActionId::OPEN,
        ActionId::OPEN_FOLDER,
        ActionId::SETTINGS,
        ActionId::QUIT,
        ActionId::CLOSE_WINDOW,
    ] {
        assert!(enabled(id, &state), "{id:?}");
    }
    for id in [
        ActionId::CLOSE,
        ActionId::EXPORT,
        ActionId::FULL_SCREEN,
        ActionId::SHOW_COLLECTIONS,
        ActionId::PANEL_TABS[1],
    ] {
        assert!(!enabled(id, &state), "{id:?}");
    }
    let modal = State {
        modal: true,
        ..shell.state(&ctx, false, false)
    };
    let modal = in_start(modal);
    assert!(!enabled(ActionId::CLOSE_WINDOW, &modal));
    assert!(!enabled(ActionId::OPEN_FOLDER, &modal));
    assert!(enabled(ActionId::QUIT, &modal));
}

/// Close Window on the main window, and the Mac's close button there: on the Mac with
/// something open, what Close does, the start window taking its place; with nothing
/// open, under a modal dialog, with a dialog's own window focused, and on Windows and
/// Linux, itself, which ends the app.
#[test]
fn the_close_button_hides_the_start_window_on_the_mac_and_rests_under_a_modal() {
    let mac = OperatingSystem::Mac;
    // quitting, shown, modal, closes
    assert_eq!(
        close_button(mac, false, true, false, false),
        CloseButton::HideStart
    );
    assert_eq!(
        close_button(mac, false, false, false, true),
        CloseButton::Close
    );
    assert_eq!(
        close_button(mac, false, true, true, false),
        CloseButton::Rest
    );
    assert_eq!(
        close_button(mac, false, false, true, false),
        CloseButton::Rest
    );
    // Nothing open on the main window, and Quit's own close, end the app.
    assert_eq!(
        close_button(mac, false, false, false, false),
        CloseButton::Quit
    );
    assert_eq!(
        close_button(mac, true, true, false, false),
        CloseButton::Quit
    );
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(close_button(os, false, true, true, true), CloseButton::Quit);
    }
    assert_eq!(start_closes(mac), StartCloses::Hide);
    assert_eq!(start_closes(OperatingSystem::Nix), StartCloses::Quit);
    assert_eq!(start_closes(OperatingSystem::Windows), StartCloses::Quit);
}

/// With the start window hidden on the Mac, a menu's choice shows it again but for what
/// needs no window: Quit (whose alert shows it itself), Settings, the log and jobs
/// windows, Clear Menu and Close Window.
#[test]
fn a_menu_choice_shows_the_hidden_start_window_but_for_what_needs_none() {
    for id in [
        ActionId::OPEN,
        ActionId::OPEN_FOLDER,
        ActionId::OPEN_RECENT[0],
        ActionId::ABOUT,
    ] {
        assert!(reveals_for(&[id]), "{id:?}");
    }
    for id in OVER_NO_WINDOW {
        assert!(!reveals_for(&[id]), "{id:?}");
    }
    assert!(reveals_for(&[ActionId::SETTINGS, ActionId::OPEN]));
    assert!(!reveals_for(&[]));
}

/// As it becomes the start window, the window leaves full screen, then its maximised
/// state, then takes the start window's size centred where it was; as only the scale
/// changes, its size where it stands; nothing as the main window.
#[test]
fn the_window_leaves_full_screen_and_maximised_before_it_takes_the_start_size() {
    // wanted, reshape, changed, full screen, maximised
    let shape = start_shape;
    assert_eq!(shape(false, true, true, true, true), StartShape::Keep);
    assert_eq!(shape(true, false, false, true, true), StartShape::Keep);
    assert_eq!(
        shape(true, true, false, true, true),
        StartShape::LeaveFullScreen
    );
    assert_eq!(
        shape(true, true, false, false, true),
        StartShape::Unmaximise
    );
    let centred = StartShape::Resize { centred: true };
    assert_eq!(shape(true, true, false, false, false), centred);
    let in_place = StartShape::Resize { centred: false };
    assert_eq!(shape(true, false, true, false, false), in_place);
}

/// File › Close with a picker on: the start window shows, and the picker's turning off
/// is still followed and said there, as `App::logic` follows it before any frame and
/// `App::start_frame` draws its live region (decision 104).
#[test]
fn a_picker_ending_as_the_photo_closes_is_said_in_the_start_window() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let mut harness = bench(OperatingSystem::Mac);
    spot_on(&mut harness);
    assert_eq!(chosen(&harness), SPOT);
    harness.state_mut().close();
    harness.run();
    assert!(harness.state().start.shown);
    harness.get_by(|node| {
        node.role() == Role::Status
            && node.label().as_deref() == Some("White balance picker off: photo closed")
    });
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// A picker the engine refuses before its first reading, within one round trip: seen
/// on before what the engine reported and off after it, as `App::logic` follows it on
/// either side of `drain`, so its cursor is chosen and given back, and the turn-off is
/// what the frame then draws for screen readers (decision 104).
#[test]
fn a_picker_refused_before_the_next_frame_is_followed_on_and_off() {
    let words = Translator::new(Locale::EnGb);
    let mut mirror = crate::testing::mirror::mirror();
    mirror.apply(Event::Opened(crate::testing::mirror::photo(1)));
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let picker = PhotoModeRef::Tool {
        tool: "temperature",
        mode: "spot",
    };
    mirror.pickers.asked(5, Some((picker, true)));
    let kind = apertrust_engine::session::PhotoModeKind::Pick;
    let on = crate::photo_modes::On { mode: picker, kind };
    mirror.photo_modes.asked(5, Some(on));
    shell.follow_photo_mode(&mirror, &words);
    assert_eq!(shell.cursors.mode.chosen(), SPOT);
    mirror.apply(Event::Failed(SessionError::Refused {
        command: 5,
        error: Box::new(SessionError::NotLive),
    }));
    shell.follow_photo_mode(&mirror, &words);
    assert_eq!(shell.cursors.mode.chosen(), cursors::Cursor::SELECT);
    assert_eq!(shell.cursors.mode.turned(), "White balance picker off");
}

/// The start window's keys after the app's: the keymap takes Cmd+O and leaves ↓, Enter
/// and Escape to the list, as the app reads its keys before the window is drawn.
#[test]
fn the_start_window_s_keys_reach_the_list_after_the_app_s() {
    // The start window, Lisbon and Kraków its recent folders, Lisbon the newer.
    let photos = crate::testing::settings::Folder::new("start-keys");
    let (lisbon, krakow) = (photos.0.join("Lisbon"), photos.0.join("Kraków"));
    let start = || {
        let mut harness = bench(OperatingSystem::Mac);
        let kept = &mut harness.state_mut().shell.recents;
        for folder in [&krakow, &lisbon] {
            std::fs::create_dir_all(folder).expect("made");
            kept.opened(recents::OpenKind::Folder, folder.clone());
        }
        harness.state_mut().close();
        harness.run();
        assert!(harness.state().start.shown);
        harness.state_mut().forget_sent();
        harness
    };
    // ↓ and Enter: the list's, opening the second.
    let mut harness = start();
    for key in [Key::ArrowDown, Key::Enter] {
        harness.key_press(key);
        harness.run();
    }
    let open = Command::Library(LibraryCommand::Open(Source::Folder(krakow.clone())));
    let sent = harness.state().commands();
    assert!(sent.contains(&open), "{sent:?}");
    assert!(harness.state().stand.person().picks.is_empty());
    // Escape: the list's, closing the window, which the Mac hides.
    let mut harness = start();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().start.hidden);
    // Cmd+O: the keymap's Open…, its dialog asked.
    let mut harness = start();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    harness.run();
    assert_eq!(harness.state().stand.person().picks.len(), 1);
    assert!(!harness.state().start.hidden);
}

#[test]
fn close_window_on_the_mac_s_main_window_does_what_close_does() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let mut open = shell.state(&ctx, true, false);
    open.can.set(ActionId::CLOSE, true);
    let mac = OperatingSystem::Mac;
    assert_eq!(close_window_runs(registry(), mac, &open), ActionId::CLOSE);
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(
            close_window_runs(registry(), os, &open),
            ActionId::CLOSE_WINDOW
        );
    }
    let nothing = shell.state(&ctx, false, false);
    assert_eq!(
        close_window_runs(registry(), mac, &nothing),
        ActionId::CLOSE_WINDOW
    );
    let modal = State {
        modal: true,
        ..open
    };
    assert_eq!(
        close_window_runs(registry(), mac, &modal),
        ActionId::CLOSE_WINDOW
    );
    let settings = State {
        dialog: true,
        dialog_window: true,
        ..open
    };
    assert_eq!(
        close_window_runs(registry(), mac, &settings),
        ActionId::CLOSE_WINDOW
    );
}
