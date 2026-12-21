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

//! Help › Check for Updates… (decision 149): the item, in Help before About on Windows and
//! Linux and an action of the app menu on the Mac, checks now, off the frame; its answer is
//! an alert, a newer version with its way to get it by package kind, the newest version, or
//! why no check could be made. The check is a stand-in: nothing is fetched.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use apertrust_base::update::Update;

use super::*;
use crate::package::PackageKind;
use crate::update::{self, Failure, Outcome, Way};

const PAGE: &str = "https://apertrust.org/download/";
const NOTES: &str = "https://github.com/apertrust/apertrust/releases/tag/nightly";

fn newer(way: Way) -> Outcome {
    let update = Update {
        version: "0.0.0+400".into(),
        notes: NOTES.into(),
        download_page: PAGE.into(),
        package: None,
    };
    Outcome::Newer { update, way }
}

/// The bench on `os` whose check answers `outcome`, counted in `checks`.
fn checking(
    os: OperatingSystem,
    outcome: Outcome,
    checks: &Arc<AtomicUsize>,
) -> Harness<'static, Bench> {
    let mut harness = helped_on(os, with_drawn_alerts(), settings::Help::default());
    harness.run();
    let checks = Arc::clone(checks);
    let source = move || {
        checks.fetch_add(1, Ordering::SeqCst);
        outcome.clone()
    };
    harness.state_mut().update_check.source = Arc::new(source);
    harness
}

/// The check's thread answered and a frame taken the answer.
fn answered(harness: &mut Harness<'_, Bench>) {
    harness.state_mut().update_check.wait();
    harness.run();
}

/// Help › Check for Updates… chosen from the menu button's Help menu.
fn choose(harness: &mut Harness<'_, Bench>) {
    alt(harness, Key::H, Some("h"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Check for Updates…")
        .click();
    harness.run();
    answered(harness);
}

fn told(harness: &Harness<'_, Bench>) -> Vec<apertrust_ui::alert::Request> {
    harness.state().host.0.borrow().alerts.clone()
}

fn buttons(request: &apertrust_ui::alert::Request) -> Vec<&str> {
    request.buttons.iter().map(|b| b.label.as_str()).collect()
}

#[test]
fn the_help_menu_item_checks_once_and_tells_the_answer() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checking(OperatingSystem::Nix, Outcome::Newest, &checks);
    assert!(told(&harness).is_empty());
    choose(&mut harness);
    assert_eq!(checks.load(Ordering::SeqCst), 1);
    let [request] = &told(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "No update available");
    assert!(request.message.ends_with("is the newest version."));
    assert_eq!(buttons(request), ["OK"]);
}

#[test]
fn the_action_checks_where_the_app_menu_holds_it_too() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checking(OperatingSystem::Mac, Outcome::Newest, &checks);
    press_action(&mut harness, ActionId::CHECK_FOR_UPDATES);
    answered(&mut harness);
    assert_eq!(checks.load(Ordering::SeqCst), 1);
    assert_eq!(told(&harness).len(), 1);
}

/// A newer version says what it is, what the person has, and how to get it, for each way a
/// package kind gets it, with the buttons that open the page and the notes where they are.
#[test]
fn a_newer_version_says_how_to_get_it_by_package_kind() {
    use PackageKind::*;
    let kinds = [
        (App, Way::Page),
        (Installer, Way::Page),
        (Zip, Way::Page),
        (AppImage, Way::Page),
        (Apk, Way::Page),
        (Deb, Way::Manager),
        (Rpm, Way::Manager),
        (Tarball, Way::Script),
    ];
    for (kind, way) in kinds {
        assert_eq!(update::way(kind), way, "{kind:?}");
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checking(OperatingSystem::Nix, newer(way), &checks);
        choose(&mut harness);
        let [request] = &told(&harness)[..] else {
            panic!("one alert for {kind:?}");
        };
        let version = apertrust_base::program!().version;
        let app = crate::window::APP_NAME;
        let head = format!("{app} 0.0.0+400 is available. You have {version}.");
        assert!(request.message.starts_with(&head), "{}", request.message);
        let (how, expected) = match way {
            Way::Page => (
                format!("Get it from {PAGE}."),
                ["Open Download Page", "Release Notes", "Close"].as_slice(),
            ),
            Way::Manager => (
                "Update it with your package manager.".to_owned(),
                ["Release Notes", "Close"].as_slice(),
            ),
            Way::Script => (
                "Update it by running tools/install.sh.".to_owned(),
                ["Release Notes", "Close"].as_slice(),
            ),
        };
        assert!(request.message.ends_with(&how), "{}", request.message);
        assert_eq!(buttons(request), expected, "{kind:?}");
    }
}

#[test]
fn a_button_of_a_newer_version_opens_its_link_and_close_opens_none() {
    let checks = Arc::new(AtomicUsize::new(0));
    for (pressed, opens) in [(0, Some(PAGE)), (1, Some(NOTES)), (2, None)] {
        let mut harness = checking(OperatingSystem::Nix, newer(Way::Page), &checks);
        choose(&mut harness);
        let host = harness.state().host.clone();
        answer_alert(&host, dialog_host::Answer::Pressed(pressed));
        harness.run();
        let opened: Vec<String> = opens.map(str::to_owned).into_iter().collect();
        assert_eq!(harness.state().stand.urls(), opened, "{pressed}");
    }
}

#[test]
fn why_the_check_could_not_be_made_is_told_in_plain_words() {
    let failures = [
        (
            Failure::NoPackage,
            "Apertrust wasn’t installed from a package, so it can’t tell which version to look for.",
        ),
        (
            Failure::NoKeys,
            "This build of Apertrust has no key to check an update’s signature with, so it can’t check for updates.",
        ),
        (
            Failure::Check("cannot reach the server".into()),
            "Apertrust couldn’t check for updates: cannot reach the server",
        ),
    ];
    for (failure, words) in failures {
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checking(OperatingSystem::Nix, Outcome::Failed(failure), &checks);
        choose(&mut harness);
        let [request] = &told(&harness)[..] else {
            panic!("one alert");
        };
        assert_eq!(request.title, "Can’t check for updates");
        assert_eq!(request.message, words);
        assert_eq!(buttons(request), ["OK"]);
    }
}

/// The real check of a build in no package, as the tests run, says it cannot check, with no
/// stand-in and nothing fetched.
#[test]
fn a_build_in_no_package_says_it_cannot_check() {
    let mut harness = helped_on(
        OperatingSystem::Nix,
        with_drawn_alerts(),
        settings::Help::default(),
    );
    harness.run();
    choose(&mut harness);
    let [request] = &told(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Can’t check for updates");
    assert!(request.message.contains("wasn’t installed from a package"));
}

/// A second Check for Updates… while one is under way starts no second check, and the
/// answer waits for another alert to go rather than being lost.
#[test]
fn the_answer_waits_for_another_alert_to_go() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checking(OperatingSystem::Nix, Outcome::Newest, &checks);
    let ctx = harness.ctx.clone();
    harness.state_mut().update_check.start(&ctx);
    harness.state_mut().update_check.start(&ctx);
    let refused = Err((
        std::path::PathBuf::from("/photos/notes.txt"),
        crate::dropped::Refusal::Unknown,
    ));
    harness.state_mut().app.carry_out_opening(refused, &ctx);
    harness.run();
    answered(&mut harness);
    assert_eq!(checks.load(Ordering::SeqCst), 1, "one check");
    assert_eq!(told(&harness).len(), 1, "only the refusal while it is up");
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
    let asked = told(&harness);
    assert_eq!(asked.len(), 2, "the answer, once the refusal has gone");
    assert_eq!(asked[1].title, "No update available");
}
