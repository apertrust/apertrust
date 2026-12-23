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

//! What only the Unix platforms (macOS, Linux and Android) do: the macOS app's installer,
//! which needs `/usr/bin/tar` and a user id to own a file by, run on fake bundles
//! (`testing::update`) in temporary folders with packages made here, through the frame
//! too, Update and Restart's install and quit; its helper run with `/bin/sh`; a command
//! line whose bytes are not UTF-8; hand-offs that never wait to join, and the channel's
//! name through a link.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, io};

use apertrust_engine::session::Command;
use eframe::egui::os::OperatingSystem;

use crate::actions::ActionId;
use crate::dialog_host;
use crate::instance::Join;
use crate::instance::channel::hash;
use crate::launch::arguments;
use crate::restart::{self, Relaunch, Updated};
use crate::testing::instance::Fixture;
use crate::testing::update::{NIGHTLY, build, fake_app, running};
use crate::tests::benches::{answer_alert, closing, press_action};
use crate::tests::update_check::{
    answered, buttons, checking, downloaded, newer_app, told, update_and_restart,
};
use crate::update::helper::{OPEN, launcher_with, launchers};
use crate::update::install::{Blocked, Bundle, Error, TAR, install_with, replaceable};
use crate::update::installing::Installing;
use crate::update::{Target, Way};

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

/// Apertrust's.
const RELEASE: &str = "org.apertrust.Apertrust";

/// The package of `bundle`, a gzipped tarball of `entries` of the folder `source`, where
/// Update and Restart downloads it.
fn package(bundle: &Bundle, source: &Path, entries: &[&str]) {
    fs::create_dir_all(bundle.staging()).unwrap();
    let made = std::process::Command::new(crate::update::install::TAR)
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(bundle.package())
        .arg("-C")
        .arg(source)
        .args(entries)
        .status()
        .unwrap();
    assert!(made.success());
}

/// Apertrust Nightly's build 400 packaged for `bundle`, as a nightly release holds it.
fn nightly_package(bundle: &Bundle, root: &Path) {
    let source = root.join("source");
    fake_app(&source.join("Apertrust Nightly.app"), NIGHTLY, "app", "400");
    package(bundle, &source, &["Apertrust Nightly.app"]);
}

/// The running bundle as it was: build 392 in its place, nothing aside, no staging folder.
fn untouched(bundle: &Bundle) {
    assert_eq!(build(bundle.path()), "392");
    assert!(!bundle.aside().exists(), "nothing aside");
    assert!(!bundle.staging().exists(), "the staging folder deleted");
}

/// A package that is this app alone takes the running bundle's place, keeping the name the
/// person gave it; the running one goes aside for the helper to delete.
#[test]
fn a_good_package_takes_the_running_bundle_s_place_and_the_old_one_goes_aside() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    nightly_package(&bundle, root.path());
    install_with(&bundle, Path::new(TAR), &mut rename).expect("installed");
    assert_eq!(build(bundle.path()), "400", "the new app in place");
    assert_eq!(build(&bundle.aside()), "392", "the old app aside");
    assert!(!bundle.staging().exists(), "the staging folder deleted");
    assert!(
        !root
            .path()
            .join("Applications/Apertrust Nightly.app")
            .exists()
    );
}

/// A package that is not this app alone is refused before anything is moved, the staging
/// folder deleted and the running bundle as it was.
#[test]
fn a_package_that_is_not_this_app_alone_is_refused_and_changes_nothing() {
    /// An app in the package: its name, its identifier and its package kind.
    type App = (&'static str, &'static str, &'static str);
    type Refused = fn(&Error) -> bool;
    let cases: [(&str, &[App], &[&str], Refused); 6] = [
        (
            "two apps",
            &[("A.app", NIGHTLY, "app"), ("B.app", NIGHTLY, "app")],
            &["A.app", "B.app"],
            |e| matches!(e, Error::NotOneApp { apps: 2, others: 0 }),
        ),
        (
            "no app",
            &[("Apertrust", NIGHTLY, "app")],
            &["Apertrust"],
            |e| matches!(e, Error::NotOneApp { apps: 0, others: 1 }),
        ),
        (
            "an app and a file beside it",
            &[("A.app", NIGHTLY, "app"), ("README", NIGHTLY, "app")],
            &["A.app", "README"],
            |e| matches!(e, Error::NotOneApp { apps: 1, others: 1 }),
        ),
        (
            "the release's app",
            &[("Apertrust.app", RELEASE, "app")],
            &["Apertrust.app"],
            |e| matches!(e, Error::OtherApp { found, .. } if found == RELEASE),
        ),
        (
            "another package kind",
            &[("Apertrust Nightly.app", NIGHTLY, "nsis")],
            &["Apertrust Nightly.app"],
            |e| matches!(e, Error::Kind { found } if found == "nsis"),
        ),
        ("not a tarball", &[], &[], |e| matches!(e, Error::Unpack(_))),
    ];
    for (case, apps, entries, refused) in cases {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        let source = root.path().join("source");
        fs::create_dir_all(&source).unwrap();
        for (name, identifier, kind) in apps {
            fake_app(&source.join(name), identifier, kind, "400");
        }
        if entries.is_empty() {
            fs::create_dir_all(bundle.staging()).unwrap();
            fs::write(bundle.package(), "not a tarball").unwrap();
        } else {
            package(&bundle, &source, entries);
        }
        let error = install_with(&bundle, Path::new(TAR), &mut rename).expect_err(case);
        assert!(refused(&error), "{case}: {error}");
        untouched(&bundle);
    }
}

/// A rename that fails putting the new bundle in place puts the running one back, and one
/// that fails moving the running one aside moves nothing.
#[test]
fn a_failed_swap_puts_the_running_bundle_back() {
    for failing in [1, 2] {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        nightly_package(&bundle, root.path());
        let mut renames = 0;
        let mut failing_rename = |from: &Path, to: &Path| {
            renames += 1;
            if renames == failing {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            fs::rename(from, to)
        };
        let error =
            install_with(&bundle, Path::new(TAR), &mut failing_rename).expect_err("the swap fails");
        assert!(matches!(error, Error::Swap(_)), "{failing}: {error}");
        untouched(&bundle);
    }
}

/// A swap that can put neither app in place keeps the staging folder, the new bundle in
/// it, the running one aside: both are there for the person to put back.
#[test]
fn a_swap_that_cannot_put_the_running_bundle_back_keeps_the_new_one() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    nightly_package(&bundle, root.path());
    let mut renames = 0;
    let mut failing_rename = |from: &Path, to: &Path| {
        renames += 1;
        if renames > 1 {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        fs::rename(from, to)
    };
    let error =
        install_with(&bundle, Path::new(TAR), &mut failing_rename).expect_err("the swap fails");
    let Error::Restore { aside, staged, .. } = &error else {
        panic!("not put back: {error}");
    };
    assert_eq!(aside, &bundle.aside());
    assert_eq!(build(aside), "392", "the running app aside");
    assert!(staged.starts_with(bundle.staging()), "{}", staged.display());
    assert_eq!(build(staged), "400", "the new app kept");
    assert!(!bundle.path().exists());
}

/// A folder this user cannot write falls back to the download page. Root writes any
/// folder, so as root the folder is writable and the case says nothing: it is skipped.
#[test]
fn a_bundle_in_a_folder_this_user_cannot_write_cannot_be_replaced() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    let folder = root.path().join("Applications");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let writable = fs::write(folder.join("root?"), "").is_ok();
    let found = replaceable(&bundle);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        eprintln!("skipped: this user writes a folder of mode 555, as root does");
        return;
    }
    assert_eq!(found, Err(Blocked::NotWritable));
}

/// A setting's value that is not UTF-8 is refused in either form of the flag, the flag
/// named once.
#[test]
fn a_conf_value_that_is_not_utf8_is_refused_naming_the_flag() {
    let not_utf8 = |arg: &[u8]| OsString::from_vec(arg.to_vec());
    let error = Err("--conf edit.tab=\u{FFFD}: not UTF-8".to_owned());
    assert_eq!(arguments([not_utf8(b"--conf=edit.tab=\xff")]), error);
    let apart = ["--conf".into(), not_utf8(b"edit.tab=\xff")];
    assert_eq!(arguments(apart), error);
}

/// Hand-offs join none once the window shows: the file manager starts the app once with
/// all its files.
#[test]
fn hand_offs_join_off_windows() {
    assert_eq!(Join::platform(), Duration::ZERO);
}

/// The channel's name is the same for the user data folder reached through a link: the
/// hash is of the canonical path.
#[test]
fn the_hash_is_of_a_link_s_canonical_path() {
    let fixture = Fixture::new("hash-link");
    let link = fixture.root.join("link");
    std::os::unix::fs::symlink(&fixture.user_data, &link).unwrap();
    assert_eq!(
        hash(&std::fs::canonicalize(link).unwrap()),
        hash(&fixture.canonical())
    );
}

/// The helper waits for the process it names to end, then deletes the old bundle and,
/// the restart's, opens the new one with the app's arguments, every path passed as it
/// is, quotes and shell words among them; any other end's opens nothing.
#[test]
fn the_helper_waits_for_the_app_then_deletes_the_old_and_opens_the_new_for_a_restart() {
    use std::process::Command;
    let bundle = Bundle::at("/Applications/Apertrust.app".into());
    let Updated { opens, finishes } = launchers(1, &bundle);
    assert_eq!(opens.first.last(), Some(&std::ffi::OsString::from(OPEN)));
    assert_eq!(finishes.first.last(), Some(&std::ffi::OsString::new()));
    for restarts in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("$(touch pwned) 'old'.app");
        std::fs::create_dir_all(old.join("Contents/MacOS")).unwrap();
        let new = root.path().join("Apertrust; echo.app");
        std::fs::create_dir_all(&new).unwrap();
        // An `open` that writes its arguments, one a line.
        let opened = root.path().join("opened");
        let fake = root.path().join("open");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n",
            opened.display()
        );
        std::fs::write(&fake, script).unwrap();
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let open = if restarts {
            fake.as_path()
        } else {
            Path::new("")
        };
        let mut app = Command::new("/bin/sleep").arg("0.5").spawn().unwrap();
        let relaunch = Relaunch {
            launcher: launcher_with(app.id(), &old, &new, open),
            arguments: vec!["-d".into(), "control".into(), "--reopen-last".into()],
        };
        let mut helper = restart::command(&relaunch)
            .current_dir(root.path())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            old.exists(),
            "{restarts}: the old bundle stays while the app runs"
        );
        assert!(
            !opened.exists(),
            "{restarts}: nothing opened while the app runs"
        );
        app.wait().unwrap();
        assert!(helper.wait().unwrap().success(), "{restarts}");
        assert!(!old.exists(), "{restarts}: the old bundle deleted");
        assert!(new.exists(), "{restarts}: the new bundle kept");
        if restarts {
            let said = std::fs::read_to_string(&opened).unwrap();
            let expected = format!(
                "-n\n-a\n{}\n--args\n-d\ncontrol\n--reopen-last\n",
                new.display()
            );
            assert_eq!(said, expected);
        } else {
            assert!(!opened.exists(), "nothing opened");
        }
        assert!(!root.path().join("pwned").exists(), "no path read as shell");
    }
}

impl Installing {
    /// Waits until the install under way has ended and its thread has asked for its frame,
    /// so the next frame takes it.
    pub fn wait(&mut self) {
        if let Some((running, update, target)) = self.running.take() {
            let (answer, again) = mpsc::channel();
            if let Ok(result) = running.recv() {
                let _ = answer.send(result);
            }
            // The thread's end, its sender dropped, comes after its ask.
            let _ = running.recv();
            self.running = Some((again, update, target));
        }
    }
}

/// The package downloaded is installed off the frame and the app quits through Quit's path,
/// its restart the helper that deletes the old bundle and opens the new one; a download
/// that failed, or a package refused, is told and changes nothing.
#[test]
fn a_downloaded_package_is_installed_and_the_app_quits_to_open_it() {
    let root = tempfile::tempdir().unwrap();
    let bundle = running(root.path());
    nightly_package(&bundle, root.path());
    let checks = Arc::new(AtomicUsize::new(0));
    let outcome = newer_app(Way::Install(Target::Bundle(bundle.clone())));
    let mut harness = checking(OperatingSystem::Mac, outcome, &checks);
    update_and_restart(&mut harness);
    downloaded(&mut harness, Ok(bundle.package()));
    harness.state_mut().update_install.wait();
    harness.step();
    assert_eq!(build(bundle.path()), "400", "the new app in place");
    // The jobs window the download opened closes first, as Quit closes every dialog.
    let host = harness.state().host.clone();
    assert!(host.0.borrow().jobs_closing, "the jobs window closing");
    host.0.borrow_mut().jobs = None;
    harness.step();
    assert!(closing(&harness), "the app quits");
    assert!(harness.state().restart.asked());
    harness
        .state_mut()
        .restart
        .ended(crate::restart::Open::Nothing, false);
    let relaunch = harness
        .state()
        .relaunch
        .lock()
        .unwrap()
        .take()
        .expect("the helper");
    assert_eq!(relaunch.launcher.program, std::path::Path::new("/bin/sh"));
    let first = &relaunch.launcher.first;
    assert!(
        first.contains(&bundle.aside().into_os_string()),
        "{first:?}"
    );
    assert!(
        first.contains(&bundle.path().as_os_str().to_owned()),
        "{first:?}"
    );
    assert!(
        first.contains(&std::ffi::OsString::from("/usr/bin/open")),
        "{first:?}"
    );

    // A download that failed and a package that is another app's: told, the app staying.
    for refused in ["download", "package"] {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        let source = root.path().join("source");
        let release = RELEASE;
        fake_app(&source.join("Apertrust.app"), release, "app", "400");
        package(&bundle, &source, &["Apertrust.app"]);
        let outcome = newer_app(Way::Install(Target::Bundle(bundle.clone())));
        let mut harness = checking(OperatingSystem::Mac, outcome, &checks);
        update_and_restart(&mut harness);
        let result = match refused {
            "download" => Err("cannot reach github.com".to_owned()),
            _ => Ok(bundle.package()),
        };
        downloaded(&mut harness, result);
        harness.state_mut().update_install.wait();
        harness.step();
        harness.run();
        assert_eq!(build(bundle.path()), "392", "{refused}: the app as it was");
        assert!(!closing(&harness), "{refused}: the app stays");
        assert!(!harness.state().restart.asked(), "{refused}");
        let asked = told(&harness);
        let request = asked.last().expect("told");
        assert_eq!(request.title, "Can’t install the update", "{refused}");
        let start = format!(
            "{} 0.0.0+400 couldn’t be installed: ",
            crate::window::APP_NAME
        );
        assert!(request.message.starts_with(&start), "{}", request.message);
        assert_eq!(buttons(request), ["OK"]);
    }
}

/// The quit an install ends in declined, where a job runs: the app runs on from the old
/// bundle, the Update button and the update's alert gone. A check after it tells the version
/// installed, with Restart and Later, never Update and Restart again; its Later keeps the
/// app running. Whatever ends it next still hands `launch::run` a helper: a Quit's deletes
/// the old bundle and opens nothing; the alert's Restart, which installs nothing over the
/// bundle it runs from, restarts into the new one.
#[test]
fn a_declined_quit_after_an_install_shows_no_update_and_the_next_quit_only_deletes_the_old_app() {
    use apertrust_engine::jobs::{Queue, State};
    for again in ["Quit", "Restart", "Later"] {
        let root = tempfile::tempdir().unwrap();
        let bundle = running(root.path());
        nightly_package(&bundle, root.path());
        let checks = Arc::new(AtomicUsize::new(0));
        let outcome = newer_app(Way::Install(Target::Bundle(bundle.clone())));
        let mut harness = checking(OperatingSystem::Mac, outcome, &checks);
        update_and_restart(&mut harness);
        let export = crate::testing::jobs::ids(2)[1];
        let added = crate::testing::jobs::added(export, Queue::UserForeground, None);
        harness.state().queue(added);
        downloaded(&mut harness, Ok(bundle.package()));
        harness.state_mut().update_install.wait();
        harness.step();
        assert_eq!(build(bundle.path()), "400", "{again}: the new app in place");
        let host = harness.state().host.clone();
        host.0.borrow_mut().jobs = None;
        harness.step();
        // The quit alert, as the export runs, declined.
        let asked = told(&harness).len();
        answer_alert(&host, dialog_host::Answer::Pressed(1));
        harness.step();
        harness.run();
        assert!(asked >= 2, "{again}: the quit alert asked");
        assert!(!closing(&harness), "{again}: the app stays");
        assert!(harness.state().update_check.button().is_none(), "{again}");
        assert!(harness.state().update_check.asked.is_none(), "{again}");

        harness
            .state()
            .queue(crate::testing::jobs::ended(export, State::Finished, None));
        harness.step();
        match again {
            "Quit" => press_action(&mut harness, ActionId::QUIT),
            _ => {
                press_action(&mut harness, ActionId::CHECK_FOR_UPDATES);
                answered(&mut harness);
                let asked = told(&harness);
                let request = asked.last().expect("told");
                assert_eq!(request.title, "Update installed", "{again}");
                let says = format!(
                    "{} 0.0.0+400 is installed. Restart to use it.",
                    crate::window::APP_NAME
                );
                assert_eq!(request.message, says, "{again}");
                assert_eq!(buttons(request), ["Restart", "Later"], "{again}");
                let place = usize::from(again == "Later");
                answer_alert(&host, dialog_host::Answer::Pressed(place));
                harness.step();
                if again == "Later" {
                    harness.run();
                    assert!(!closing(&harness), "Later: the app stays");
                    assert!(harness.state().update_check.button().is_none());
                    continue;
                }
                let sent = harness.state().record.sent();
                let downloads = sent
                    .iter()
                    .filter(|command| matches!(command, Command::DownloadUpdate { .. }))
                    .count();
                assert_eq!(downloads, 1, "nothing downloaded again");
            }
        }
        assert!(closing(&harness), "{again}: the app quits");
        assert_eq!(build(&bundle.aside()), "392", "{again}: the old app aside");
        harness
            .state_mut()
            .restart
            .ended(crate::restart::Open::Nothing, false);
        let relaunch = harness.state().relaunch.lock().unwrap().take();
        let mut relaunch = relaunch.expect("the helper");
        let helpers = crate::update::helper::launchers(std::process::id(), &bundle);
        if again == "Quit" {
            assert_eq!(
                relaunch.launcher, helpers.finishes,
                "the helper that opens nothing"
            );
            // Run, waiting for a process already ended rather than this one: the old
            // bundle deleted, the new one kept, nothing to open it with.
            let mut ended = std::process::Command::new("/usr/bin/true").spawn().unwrap();
            let pid = ended.id().to_string();
            ended.wait().unwrap();
            relaunch.launcher.first[3] = pid.into();
            let status = crate::restart::command(&relaunch).status().unwrap();
            assert!(status.success());
            assert!(!bundle.aside().exists(), "the old app deleted");
            assert_eq!(build(bundle.path()), "400", "the new app kept");
        } else {
            assert_eq!(
                relaunch.launcher, helpers.opens,
                "the helper that opens the new app"
            );
        }
    }
}
