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

//! The command line: paths, flags and the folders it names.

use super::*;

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
