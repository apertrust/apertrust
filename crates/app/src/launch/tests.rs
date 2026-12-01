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

use apertrust_ui::Builtin;

use super::*;
use crate::settings::{self, Keeper, Settings};

fn read(line: &[&str]) -> Result<Arguments, String> {
    arguments(line.iter().map(OsString::from))
}

/// `photo.ARW`, as the command line gives it: from the folder the app starts in.
fn photo_arw() -> Vec<PathBuf> {
    vec![std::path::absolute("photo.ARW").expect("absolute")]
}

/// Every path given, absolute, wherever it comes among the flags, which are read as
/// ever around them. The disk is never asked here: what each is, a folder, a raw, an
/// edit, a library's file or nothing there, is looked at once the window is up, as a
/// drop's is (`dropped::Drops::look_given`). With none, nothing is given.
#[test]
fn the_command_line_s_paths_are_kept_whole_and_the_disk_never_asked() {
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    assert_eq!(read(&["photo.ARW"]).expect("read").paths, photo_arw());
    let line = [
        "--conf",
        "scale=2",
        "Trips/Lisbon",
        "-d",
        "settings",
        "/a/IMG_2.CR3.apxmp",
        "--cache-dir=one",
        "/nowhere/Home.aplibrary",
    ];
    let given = read(&line).expect("read");
    assert_eq!(
        given.paths,
        [
            absolute("Trips/Lisbon"),
            absolute("/a/IMG_2.CR3.apxmp"),
            absolute("/nowhere/Home.aplibrary")
        ]
    );
    assert_eq!(given.conf, ["scale=2"]);
    assert_eq!(given.domains, ["settings"]);
    assert!(given.cache.is_some());
    assert!(read(&["-d", "gpu"]).expect("read").paths.is_empty());
}

/// `--in-folder`, which earlier nightly builds' registrations passed before the files,
/// is ignored wherever it comes, the files read as any path, and left out of the usage,
/// which names several files.
#[test]
fn in_folder_is_ignored_and_left_out_of_the_usage() {
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    let line = [
        "IMG_1.CR3",
        "--conf",
        "scale=2",
        "--in-folder",
        "/a/IMG_2.CR3",
    ];
    let given = read(&line).expect("read");
    assert_eq!(
        given.paths,
        [absolute("IMG_1.CR3"), absolute("/a/IMG_2.CR3")]
    );
    let flags: Vec<OsString> = vec!["--conf".into(), "scale=2".into()];
    assert_eq!(given.flags, flags);
    assert_eq!(read(&["--in-folder"]), Ok(Arguments::default()));
    assert!(!USAGE.contains(IN_FOLDER_FLAG));
    assert!(USAGE.contains("[FILE... | FOLDER]"));
}

#[test]
fn the_command_line_names_the_user_data_folder_by_any_of_its_flags() {
    let given = |flag, folder: &str| {
        let folder = PathBuf::from(folder);
        Some(Given { flag, folder })
    };
    assert_eq!(
        read(&["-d", "settings", "--user-data-dir", "dev", "photo.ARW"]),
        Ok(Arguments {
            paths: photo_arw(),
            domains: vec!["settings".to_owned()],
            user_data: given("--user-data-dir", "dev"),
            cache: None,
            conf: Vec::new(),
            safe_mode: false,
            reopen: None,
            flags: ["-d", "settings", "--user-data-dir"]
                .map(OsString::from)
                .into_iter()
                .chain([std::path::absolute("dev").expect("absolute").into()])
                .collect(),
        })
    );
    for flag in folders::FLAGS {
        let apart = read(&[flag, "dev"]).expect("read");
        assert_eq!(apart.user_data, given(flag, "dev"));
        assert_eq!(read(&[&format!("{flag}=dev")]), Ok(apart));
    }
    // A leading `~`, which the shell leaves after `=`, reaches the folders as given in
    // either form, and they take it for the home folder.
    let tilde = given("--user-data-dir", "~/dev");
    for line in [
        &["--user-data-dir=~/dev"][..],
        &["--user-data-dir", "~/dev"],
    ] {
        assert_eq!(read(line).expect("read").user_data, tilde);
    }
    // The last given, as darktable's --configdir.
    let last = read(&["--configdir", "one", "photo.ARW", "--user-data-dir=two"]);
    let last = last.expect("read");
    assert_eq!(last.user_data, given("--user-data-dir", "two"));
    assert_eq!(last.paths, photo_arw());
    // A flag without its folder stops the start, so the platform's is never used for it.
    assert_eq!(
        read(&["photo.ARW", "--config-dir"]),
        Err("--config-dir needs a folder".to_owned())
    );
    // None given: the variable's or the platform's.
    assert_eq!(read(&["photo.ARW"]).expect("read").user_data, None);
}

/// `--cache-dir` or darktable's `--cachedir`, in either form, the last given, beside the
/// user data folder's flags; one without its folder stops the start.
#[test]
fn the_command_line_names_the_cache_folder() {
    let given = |flag, folder: &str| {
        let folder = PathBuf::from(folder);
        Some(Given { flag, folder })
    };
    let line = ["--cache-dir", "one", "--configdir=dev", "photo.ARW"];
    let read_ = read(&line).expect("read");
    assert_eq!(read_.cache, given("--cache-dir", "one"));
    assert_eq!(read_.user_data.map(|given| given.flag), Some("--configdir"));
    assert_eq!(read_.paths, photo_arw());
    for flag in folders::CACHE_FLAGS {
        let apart = read(&[flag, "dev"]).expect("read");
        assert_eq!(apart.cache, given(flag, "dev"));
        assert_eq!(read(&[&format!("{flag}=dev")]), Ok(apart));
    }
    let last = read(&["--cache-dir", "one", "photo.ARW", "--cachedir=~/two"]);
    assert_eq!(last.expect("read").cache, given("--cachedir", "~/two"));
    assert_eq!(
        read(&["photo.ARW", "--cachedir"]),
        Err("--cachedir needs a folder".to_owned())
    );
    assert_eq!(read(&["photo.ARW"]).expect("read").cache, None);
}

/// `--conf KEY=VALUE` in either form, each kept in order for the settings to read, the
/// last for one key counting there; one without its setting stops the start.
#[test]
fn the_command_line_sets_settings_for_the_run_with_conf() {
    let line = [
        "--conf",
        "scale=1.5",
        "photo.ARW",
        "--conf=theme=light",
        "--conf",
        "scale=2",
    ];
    let read_ = read(&line).expect("read");
    assert_eq!(read_.conf, ["scale=1.5", "theme=light", "scale=2"]);
    assert_eq!(read_.paths, photo_arw());
    // A value with `=` in it, as a table's, keeps it.
    let table = read(&["--conf=keys={ undo = [\"Ctrl+K\"] }"]).expect("read");
    assert_eq!(table.conf, ["keys={ undo = [\"Ctrl+K\"] }"]);
    assert_eq!(
        read(&["photo.ARW", "--conf"]),
        Err("--conf needs KEY=VALUE".to_owned())
    );
    // `--configdir` is a folder's flag, not `--conf`'s.
    let folder = read(&["--configdir=dev"]).expect("read");
    assert!(folder.conf.is_empty() && folder.user_data.is_some());
    // Not UTF-8, in either form: the flag named once.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let not_utf8 = |arg: &[u8]| OsString::from_vec(arg.to_vec());
        let error = Err("--conf edit.tab=\u{FFFD}: not UTF-8".to_owned());
        assert_eq!(arguments([not_utf8(b"--conf=edit.tab=\xff")]), error);
        let apart = ["--conf".into(), not_utf8(b"edit.tab=\xff")];
        assert_eq!(arguments(apart), error);
    }
}

/// From the command line to the file: the settings are read from, and written to, the
/// user data folder it names, created as the app starts.
#[test]
fn the_settings_are_kept_in_the_user_data_folder_the_command_line_names() {
    let scratch = crate::testing::settings::Folder::new("user-data");
    let folder = scratch.0.join("dev");
    let line = [
        "--user-data-dir".into(),
        folder.clone().into(),
        "photo.ARW".into(),
    ];
    let given = arguments(line).expect("read").user_data;
    let folders = Folders::find(given, None, false)
        .expect("usable")
        .expect("a folder");
    assert_eq!(folders.user_data(), folder);
    assert!(folder.is_dir());
    // Its cache with it, unless the variable names another, chosen and not yet made.
    if std::env::var_os(folders::CACHE_VARIABLE).is_none() {
        assert_eq!(folders.cache(), folder.join("cache"));
        assert!(!folders.cache().exists());
    }
    let none = settings::overrides(&[]).expect("none");
    let (mut keeper, settings) = Keeper::open_in(Some(&folders), &none);
    assert_eq!(settings, Settings::default());
    let light = Settings {
        theme: Builtin::Light,
        ..settings
    };
    keeper.frame(Instant::now(), &light);
    keeper.flush();
    let text = std::fs::read_to_string(folder.join("settings.toml")).expect("written there");
    assert!(text.contains("theme = \"light\""), "{text}");
    // And read from there on the next start.
    let (_, settings) = Keeper::open_in(Some(&folders), &none);
    assert_eq!(settings.theme, Builtin::Light);
}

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
