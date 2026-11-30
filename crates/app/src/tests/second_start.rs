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

//! A second start on the same user data folder (decision 89).

use super::*;

/// A second start's paths are taken from its own working folder, never the instance's
/// (decision 89); its absolute ones as they are.
#[test]
fn a_second_start_s_paths_are_taken_from_its_folder() {
    let folder = std::path::absolute("elsewhere").expect("absolute");
    let line = ["Trips/IMG_1.ARW", "-d", "gpu", "/a/IMG_2.CR3"].map(OsString::from);
    let given = arguments_in(line, Some(&folder)).expect("read");
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    assert_eq!(
        given.paths,
        [folder.join("Trips/IMG_1.ARW"), absolute("/a/IMG_2.CR3")]
    );
}

/// A second start whose working folder could not be read hands over none: its relative
/// paths are dropped rather than taken from the instance's folder, its absolute ones
/// taken.
#[test]
fn a_relative_path_with_no_sender_folder_is_dropped() {
    let absolute = std::path::absolute("IMG_2.CR3").expect("absolute");
    let line = [
        OsString::from("IMG_1.ARW"),
        absolute.clone().into_os_string(),
    ];
    let given = arguments_in(line, Some(Path::new(""))).expect("read");
    assert_eq!(given.paths, [absolute]);
}

/// A second start hands over its paths already absolute, from its own folder, with its
/// flags, so the instance reads the same command line wherever its own folder is; on
/// Windows a drive-relative path is the second start's drive's.
#[test]
fn a_second_start_hands_over_its_paths_absolute() {
    let line = [
        "-d",
        "gpu",
        "Trips/IMG_1.ARW",
        "--safe-mode",
        "--conf=scale=2",
    ];
    let given = read(&line).expect("read");
    let sent = handed(&given.flags, given.safe_mode, &given.paths);
    let elsewhere = std::path::absolute("elsewhere").expect("absolute");
    let taken = arguments_in(sent, Some(&elsewhere)).expect("read");
    assert_eq!(
        taken.paths,
        [std::path::absolute("Trips/IMG_1.ARW").expect("absolute")]
    );
    assert_eq!(
        (taken.domains, taken.conf, taken.safe_mode),
        (given.domains, given.conf, true)
    );
    #[cfg(windows)]
    {
        let drive = read(&["C:IMG_1.ARW"]).expect("read");
        let sent = handed(&drive.flags, drive.safe_mode, &drive.paths);
        let taken = arguments_in(sent, Some(Path::new(r"D:\elsewhere"))).expect("read");
        assert_eq!(taken.paths, drive.paths);
        assert!(taken.paths[0].is_absolute(), "{:?}", taken.paths);
    }
    let trailing = read(&["IMG_1.ARW", "-d"]).expect("read");
    let sent = handed(&trailing.flags, trailing.safe_mode, &trailing.paths);
    let taken = arguments_in(sent, Some(&elsewhere)).expect("read");
    assert_eq!(taken.paths, trailing.paths);
    assert!(taken.domains.is_empty(), "{:?}", taken.domains);
}

/// The flags for one run a second start hands over: `--safe-mode`, each domain and each
/// `--conf`, as typed; none for a start given only paths and folders.
#[test]
fn a_second_start_hands_over_its_flags_for_one_run() {
    let given = read(&[
        "--debug",
        "gpu",
        "photo.ARW",
        "--conf=scale=2",
        "--safe-mode",
        "--user-data-dir",
        "dev",
        "--cache-dir",
        "cache",
    ])
    .expect("read");
    let flags = one_run(&given.domains, &given.conf, given.safe_mode);
    assert_eq!(
        instance::flags_line(&flags),
        "--safe-mode -d gpu --conf scale=2"
    );
    let plain = read(&["photo.ARW", "--user-data-dir", "dev"]).expect("read");
    assert!(one_run(&plain.domains, &plain.conf, plain.safe_mode).is_empty());
}

/// The instance takes a second start's paths, from its working folder, and posts them
/// to the window with its token; one with flags for one run is refused, and the window
/// told, to raise its alert.
#[test]
fn the_instance_takes_a_second_start_or_refuses_it() {
    let (post, inbox) = instance::mailbox();
    let cache = PathBuf::from("/cache");
    let handler = hand_offs(post, cache.clone(), "/user-data".into(), Instant::now());
    let token = instance::Token {
        wayland: Some("token".into()),
        x11: None,
    };
    let taken = instance::HandOff {
        arguments: vec!["IMG_1.ARW".into()],
        folder: std::path::absolute("trip").expect("absolute"),
        token: token.clone(),
        cache: Some(cache),
        ..instance::HandOff::default()
    };
    assert_eq!(handler(taken.clone()), instance::Answer::Taken);
    let arrived = inbox.take();
    let [
        instance::Arrival::Open {
            paths,
            token: given,
            ..
        },
    ] = &arrived[..]
    else {
        panic!("not posted: {arrived:?}");
    };
    assert_eq!(paths, &[taken.folder.join("IMG_1.ARW")]);
    assert_eq!(given, &token);
    let refused = instance::HandOff {
        one_run: vec!["--safe-mode".into()],
        ..taken
    };
    let instance::Answer::Refused(why) = handler(refused) else {
        panic!("taken");
    };
    assert!(
        why.contains("/user-data") && why.contains("--safe-mode"),
        "{why}"
    );
    let arrived = inbox.take();
    let [instance::Arrival::Refused { flags, .. }] = &arrived[..] else {
        panic!("not posted: {arrived:?}");
    };
    assert_eq!(flags, &[OsString::from("--safe-mode")]);
    // Once the window's inbox has closed, as the app commits to quitting, or gone,
    // nothing is taken that cannot open.
    let _ = inbox.close();
    let late = instance::HandOff {
        arguments: vec!["IMG_2.ARW".into()],
        ..instance::HandOff::default()
    };
    let instance::Answer::Refused(why) = handler(late) else {
        panic!("taken with no window to open it");
    };
    assert!(why.contains("quitting"), "{why}");
}

/// Refused starts' alerts come one at a time, in order: one that finds an alert up waits
/// for the next turn rather than being lost; one that cannot be shown is done.
#[test]
fn refused_starts_alerts_wait_their_turn() {
    use dialog_host::Ask;
    let mut waiting = VecDeque::from(["first", "second", "third"]);
    let mut asked = Vec::new();
    let mut up = false;
    raise_in_turn(&mut waiting, |flags| {
        if up {
            return Ask::Busy;
        }
        asked.push(*flags);
        up = true;
        Ask::Shown
    });
    assert_eq!(asked, ["first"]);
    assert_eq!(waiting, ["second", "third"]);
    // The first answered: the second is shown, the third failing is done with.
    let mut answers = vec![Ask::Shown, Ask::Failed].into_iter();
    raise_in_turn(&mut waiting, |_| answers.next().unwrap());
    assert!(waiting.is_empty());
}

/// The window comes forward with the latest token handed over while it started, one
/// with none never taking its place.
#[test]
fn the_latest_token_brings_the_window_forward() {
    let wayland = |token: &str| instance::Token {
        wayland: Some(token.into()),
        x11: None,
    };
    let mut kept = None;
    keep_forward(&mut kept, instance::Token::default());
    assert_eq!(kept, Some(instance::Token::default()));
    keep_forward(&mut kept, wayland("first"));
    keep_forward(&mut kept, instance::Token::default());
    assert_eq!(kept, Some(wayland("first")));
    keep_forward(&mut kept, wayland("second"));
    assert_eq!(kept, Some(wayland("second")));
}

/// The alert a refused start raises names its flags, in every language.
#[test]
fn the_running_alert_names_the_flags() {
    let ctx = egui::Context::default();
    for locale in Locale::ALL {
        apertrust_ui::set_locale(&ctx, locale);
        let request = alerts::running_request(&ctx, "--safe-mode");
        assert!(request.message.contains("--safe-mode"), "{locale:?}");
        assert!(request.check().is_ok(), "{locale:?}");
    }
}

/// Another user data folder's name ends the window's title; the platform's, however
/// it is written, shows none (decision 89).
#[test]
fn another_user_data_folder_names_the_window() {
    let folder = crate::testing::settings::Folder::new("window-title");
    let (work, default) = (folder.0.join("work"), folder.0.join("default"));
    for made in [&work, &default] {
        std::fs::create_dir(made).expect("a folder");
    }
    let named = format!("{APP_NAME} — work");
    assert_eq!(window_title(Some(&work), Some(&default)), named);
    assert_eq!(window_title(Some(&work), None), named);
    let roundabout = work.join("..").join("default");
    assert_eq!(window_title(Some(&roundabout), Some(&default)), APP_NAME);
    assert_eq!(window_title(None, Some(&default)), APP_NAME);
}

/// Each hand-off taken is one `control` line with when it arrived, for the switch test.
#[test]
fn a_hand_off_taken_is_logged_with_its_arrival() {
    let after = Duration::from_micros(3_210_400);
    assert_eq!(
        taken_line(1, after),
        "hand-off taken: 1 path, arrived: 3.2104 s"
    );
    assert_eq!(
        taken_line(3, after),
        "hand-off taken: 3 paths, arrived: 3.2104 s"
    );
}

/// `--safe-mode` and the hidden `--reopen-last` are read anywhere; the flags a restart
/// starts with again are the rest but what was opened, each with its value as given, a
/// folder's made absolute but for a leading `~`. `--help` asks for the usage, which
/// names `--safe-mode`.
#[test]
fn a_restart_keeps_the_flags_but_what_was_opened() {
    let absolute = |path: &str| OsString::from(std::path::absolute(path).expect("absolute"));
    let line = [
        "-d",
        "gpu",
        "--safe-mode",
        "--conf",
        "scale=2",
        "--conf=log.keep=true",
        "--user-data-dir",
        "dev",
        "--cache-dir=~/cache",
        "photo.ARW",
        "--reopen-last",
    ];
    let given = read(&line).expect("read");
    assert!(given.safe_mode);
    assert_eq!(given.reopen, Some(true));
    assert_eq!(given.paths, photo_arw());
    let kept: Vec<OsString> = vec![
        "-d".into(),
        "gpu".into(),
        "--conf".into(),
        "scale=2".into(),
        "--conf=log.keep=true".into(),
        "--user-data-dir".into(),
        absolute("dev"),
        "--cache-dir".into(),
        "~/cache".into(),
    ];
    assert_eq!(given.flags, kept);
    let line = ["--in-folder", "/a/IMG_2.CR3", "--debug", "settings"];
    let given = read(&line).expect("read");
    let debug: Vec<OsString> = vec!["--debug".into(), "settings".into()];
    assert_eq!(
        (given.flags, given.safe_mode, given.reopen),
        (debug, false, None)
    );
    let asks = |line: &[&str]| help_asked(line.iter().map(OsString::from));
    assert!(asks(&["-d", "gpu", "--help"]) && asks(&["-h"]));
    assert!(!asks(&["-d", "gpu", "photo.ARW"]));
    assert!(USAGE.contains(restart::SAFE_MODE_FLAG));
    assert!(!USAGE.contains(restart::REOPEN_FLAG));
    assert_eq!(
        read(&["--no-reopen-last"]).expect("read").reopen,
        Some(false)
    );
}
