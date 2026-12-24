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

//! The second start's tests' fixtures (decision 89), which the instance's tests and its
//! platforms' share: a user data folder of a test's own, the handlers, a hand-off, and the
//! instance in a process of its own, the test executable itself.

use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;

use crate::instance::{Answer, HandOff, Handler, Start, refused, refused_words, start};

/// A test's own user data folder, removed as it drops.
pub(crate) struct Fixture {
    pub(crate) root: PathBuf,
    pub(crate) user_data: PathBuf,
}

impl Fixture {
    pub(crate) fn new(name: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!("ai-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let user_data = root.join("u");
        std::fs::create_dir_all(&user_data).unwrap();
        Fixture { root, user_data }
    }

    pub(crate) fn canonical(&self) -> PathBuf {
        std::fs::canonicalize(&self.user_data).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A handler as the app's decides, with the user data folder's `cache` folder as the
/// instance's: what it takes printed on stdout, for a test in another process.
pub(crate) fn printing(cache: PathBuf, folder: PathBuf) -> Handler {
    Arc::new(move |hand_off| {
        if let Some(flags) = refused(&hand_off, &cache) {
            return Answer::Refused(refused_words(&folder, &flags));
        }
        println!("got {:?} in {:?}", hand_off.arguments, hand_off.folder);
        Answer::Taken
    })
}

pub(crate) fn taking() -> Handler {
    Arc::new(|_| Answer::Taken)
}

pub(crate) fn photo() -> HandOff {
    HandOff {
        arguments: vec!["IMG_2041.ARW".into()],
        folder: PathBuf::from("/photos"),
        ..HandOff::default()
    }
}

pub(crate) const ROLE: &str = "APERTRUST_INSTANCE_TEST_ROLE";
pub(crate) const ROOT: &str = "APERTRUST_INSTANCE_TEST_ROOT";

/// The test executable itself, as `instance::tests::instance_process` in `role` on
/// `fixture`, once it has said it is ready: its stdout, to read what it took.
pub(crate) fn spawn(role: &str, fixture: &Fixture) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "instance::tests::instance_process",
            "--nocapture",
        ])
        .args(["--test-threads", "1", "-q"])
        .env(ROLE, role)
        .env(ROOT, &fixture.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let ready = line(&mut out, "ready");
    assert_eq!(ready, "ready");
    (child, out)
}

/// The next line of `out` that starts with `start`.
pub(crate) fn line(out: &mut BufReader<ChildStdout>, start: &str) -> String {
    loop {
        let mut line = String::new();
        assert_ne!(
            out.read_line(&mut line).unwrap(),
            0,
            "ended before {start:?}"
        );
        if let Some(found) = line.trim_end().find(start) {
            return line.trim_end()[found..].to_owned();
        }
    }
}

/// Ends a process [`spawn`] started, its stdin closed.
pub(crate) fn end(mut child: Child) {
    drop(child.stdin.take());
    child.wait().unwrap();
}

pub(crate) fn second(fixture: &Fixture, hand_off: HandOff) -> Start {
    start(&fixture.user_data, || hand_off, taking())
}
