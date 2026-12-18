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

use std::ffi::OsString;

use super::*;

/// `--user-data-dir` and its aliases, apart or joined to the folder, before the command
/// or after it, the last given counting and named; a leading `~` is left to the folders,
/// which take it as the home folder in both forms.
#[test]
fn the_user_data_folder_is_named_by_any_of_its_flags_the_last_counting() {
    let parsed = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).expect("parsed");
        let flag = folders::flag_named(&folders::FLAGS, args.iter().map(OsString::from));
        (cli.user_data_dir, flag)
    };
    for flag in folders::FLAGS {
        let joined = format!("{flag}=~/dev");
        for args in [
            ["apertrust-cli", flag, "~/dev", "gpu"].as_slice(),
            &["apertrust-cli", "gpu", &joined],
        ] {
            assert_eq!(
                parsed(args),
                (Some(PathBuf::from("~/dev")), flag),
                "{args:?}"
            );
        }
    }
    let last = [
        "apertrust-cli",
        "--configdir",
        "one",
        "gpu",
        "--user-data-dir=two",
    ];
    assert_eq!(parsed(&last), (Some("two".into()), "--user-data-dir"));
    let last = [
        "apertrust-cli",
        "--user-data-dir",
        "one",
        "--config-dir=two",
        "gpu",
    ];
    assert_eq!(parsed(&last), (Some("two".into()), "--config-dir"));
    // Past `--`, an argument names a file, never a flag.
    let past = [
        "apertrust-cli",
        "--configdir",
        "one",
        "info",
        "--",
        "--config-dir",
    ];
    assert_eq!(parsed(&past), (Some("one".into()), "--configdir"));
    // A flag without its folder is refused, so the platform's is never used for it.
    for args in [
        ["apertrust-cli", "gpu", "--user-data-dir"].as_slice(),
        &["apertrust-cli", "--configdir=", "gpu"],
    ] {
        assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
    }
    // None given: the variable's, then the platform's (`Folders::find`).
    assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
}

/// `--cache-dir` or darktable's `--cachedir`, apart or joined, before the command or
/// after it, the last counting and named; one without its folder is refused.
#[test]
fn the_cache_folder_is_named_by_its_flag_the_last_counting() {
    let parsed = |args: &[&str]| {
        let cli = Cli::try_parse_from(args).expect("parsed");
        let flag = folders::flag_named(&folders::CACHE_FLAGS, args.iter().map(OsString::from));
        (cli.cache_dir, flag)
    };
    let args = [
        "apertrust-cli",
        "--cache-dir",
        "one",
        "gpu",
        "--cachedir=two",
    ];
    assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cachedir"));
    let args = [
        "apertrust-cli",
        "--cachedir",
        "one",
        "gpu",
        "--cache-dir=two",
    ];
    assert_eq!(parsed(&args), (Some(PathBuf::from("two")), "--cache-dir"));
    assert_eq!(parsed(&["apertrust-cli", "gpu"]).0, None);
    for args in [
        ["apertrust-cli", "gpu", "--cache-dir"].as_slice(),
        &["apertrust-cli", "--cachedir=", "gpu"],
    ] {
        assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
    }
}
