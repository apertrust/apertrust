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

//! `apertrust-cli preview --change`, spike G1's drag, as a script runs it: the flag read
//! before anything else, a name it cannot move refused as a usage error. Its steps are
//! `drag`'s own tests'; rendering them needs a raw.

use std::process::{Command, Output};

/// `preview` with `args` on a raw that is not there, which fails before it needs a GPU,
/// in a user data folder of its own, removed after: its stderr and exit status.
fn preview(args: &[&str]) -> (String, Option<i32>) {
    let folder = std::env::temp_dir().join(format!(
        "apertrust-cli-drag-{}-{}",
        args.join("-").replace(['.', '/', '=', ':'], "_"),
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let Output { status, stderr, .. } = Command::new(env!("CARGO_BIN_EXE_apertrust-cli"))
        .args(["preview", "no-such-raw.ARW"])
        .args(args)
        .env_remove("RUST_LOG")
        .env("APERTRUST_USER_DATA_DIR", &folder)
        .output()
        .expect("the CLI runs");
    let _ = std::fs::remove_dir_all(&folder);
    (String::from_utf8_lossy(&stderr).into_owned(), status.code())
}

/// A change it can move is taken, and the run goes on to the raw, which is not there.
#[test]
fn change_takes_a_parameter_and_goes_on_to_the_raw() {
    for args in [
        &["--changes", "20", "--change", "ashift.rotation=0.5:3"][..],
        &[
            "--change=ashift.rotation=-3:3",
            "--change",
            "ashift.cl=0.05:0.05",
        ],
    ] {
        let (stderr, status) = preview(args);
        assert_eq!(status, Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains("no-such-raw.ARW"), "{args:?}: {stderr}");
        assert!(!stderr.contains("--change"), "{args:?}: {stderr}");
    }
}

/// A name that is no parameter it can move, or a value its schema refuses, stops the run
/// with clap's usage status, 2, naming the flag and why.
#[test]
fn change_refuses_an_unknown_name() {
    for (value, why) in [
        ("nothing.rotation=0:1", "no operation nothing"),
        ("ashift.nothing=0:1", "ashift has no parameter nothing"),
        ("ashift.rotation=0:200", "200"),
        ("ashift.rotation", "OPERATION.PARAM=FROM:TO"),
    ] {
        let (stderr, status) = preview(&["--change", value]);
        assert_eq!(status, Some(2), "{value}: {stderr}");
        assert!(stderr.contains("--change"), "{value}: {stderr}");
        assert!(stderr.contains(why), "{value}: {stderr}");
    }
}

/// The drag times in place of the modes that time something else, but the zoomed view's.
#[test]
fn change_conflicts_with_the_other_timings() {
    for other in [
        &["--png", "out.png"][..],
        &["--join", "grain"],
        &["--scopes"],
        &["--beside-export", "1"],
    ] {
        let mut args = vec!["--change", "ashift.rotation=0.5:3"];
        args.extend_from_slice(other);
        let (stderr, status) = preview(&args);
        assert_eq!(status, Some(2), "{other:?}: {stderr}");
        assert!(
            stderr.contains("cannot be used with"),
            "{other:?}: {stderr}"
        );
    }
}

/// --drags makes the drag again, so it needs one, a count of at least one, and no zoomed
/// view, whose drag is the session's.
#[test]
fn drags_takes_a_count_of_one_drag_at_fit() {
    let (stderr, status) = preview(&["--change", "ashift.rotation=0.5:3", "--drags", "2"]);
    assert_eq!(status, Some(1), "{stderr}");
    assert!(stderr.contains("no-such-raw.ARW"), "{stderr}");
    for (args, why) in [
        (&["--drags", "2"][..], "--change"),
        (&["--change", "ashift.rotation=0.5:3", "--drags", "0"], "0"),
        (
            &[
                "--change",
                "ashift.rotation=0.5:3",
                "--drags",
                "2",
                "--zoom",
                "1",
            ],
            "cannot be used with",
        ),
    ] {
        let (stderr, status) = preview(args);
        assert_eq!(status, Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains("--drags"), "{args:?}: {stderr}");
        assert!(stderr.contains(why), "{args:?}: {stderr}");
    }
}

/// With --zoom, a parameter no tool owns, or more than one drag, stops the
/// run before the photo is read, naming why.
#[test]
fn a_zoomed_change_takes_one_tool_control() {
    for (args, why) in [
        (&["--change", "bilat.detail=0:1"][..], "no tool owns it"),
        (
            &["--change", "exposure.exposure=0:0"],
            "FROM and TO are the same",
        ),
        (
            &[
                "--change",
                "ashift.rotation=0.5:3",
                "--change",
                "ashift.shear=0:0.1",
            ],
            "one with --zoom",
        ),
    ] {
        let mut args = args.to_vec();
        args.extend_from_slice(&["--zoom", "1"]);
        let (stderr, status) = preview(&args);
        assert_eq!(status, Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains(why), "{args:?}: {stderr}");
        assert!(!stderr.contains("no-such-raw"), "{args:?}: {stderr}");
    }
}
