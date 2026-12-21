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
//!
//! The automatic check, while `updates.check` is on, makes the same check once at the start
//! and tells nothing in an alert: a newer version shows the Toolbar's Update button, whose
//! press opens the alert Check for Updates… shows, whose Later hides the button until a
//! newer version, and while it shows Check for Updates… reads Update Available….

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
                ["Open Download Page", "Release Notes", "Later", "Close"].as_slice(),
            ),
            Way::Manager => (
                "Update it with your package manager.".to_owned(),
                ["Release Notes", "Later", "Close"].as_slice(),
            ),
            Way::Script => (
                "Update it by running tools/install.sh.".to_owned(),
                ["Release Notes", "Later", "Close"].as_slice(),
            ),
        };
        assert!(request.message.ends_with(&how), "{}", request.message);
        assert_eq!(buttons(request), expected, "{kind:?}");
    }
}

#[test]
fn a_button_of_a_newer_version_opens_its_link_and_later_and_close_open_none() {
    let checks = Arc::new(AtomicUsize::new(0));
    // Later, at 2, and Close, at 3, open nothing.
    for (pressed, opens) in [(0, Some(PAGE)), (1, Some(NOTES)), (2, None), (3, None)] {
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

/// Turns `updates.check` on, as Welcome's Updates page or Settings does.
fn automatic(harness: &mut Harness<'_, Bench>) {
    let check = &crate::settings::registry::UPDATES_CHECK;
    assert!(harness.state_mut().keeper.set_text(check, "true"));
}

/// The Update button, where the Toolbar shows one.
fn update_button<'h>(harness: &'h Harness<'_, Bench>) -> Option<egui_kittest::Node<'h>> {
    harness.query_by_role_and_label(Role::Button, "Update")
}

/// The bench of a check that finds `outcome`, with the setting on and the automatic check
/// made and taken.
fn checked_automatically(outcome: Outcome, checks: &Arc<AtomicUsize>) -> Harness<'static, Bench> {
    let mut harness = checking(OperatingSystem::Nix, outcome, checks);
    automatic(&mut harness);
    harness.run();
    answered(&mut harness);
    harness
}

#[test]
fn a_newer_version_found_on_its_own_shows_the_button_once_and_opens_no_alert() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checking(OperatingSystem::Nix, newer(Way::Page), &checks);
    assert!(update_button(&harness).is_none());
    automatic(&mut harness);
    harness.run();
    answered(&mut harness);
    harness.run();
    assert!(update_button(&harness).is_some());
    assert!(told(&harness).is_empty(), "no alert");
    assert_eq!(checks.load(Ordering::SeqCst), 1, "once at the start");
}

#[test]
fn the_button_says_what_it_tells_of_in_its_tooltip() {
    let checks = Arc::new(AtomicUsize::new(0));
    let harness = checked_automatically(newer(Way::Page), &checks);
    let button = harness.state().app.update_button(&harness.ctx);
    let tip = format!("{} 0.0.0+400 is available", crate::window::APP_NAME);
    assert!(button.is_some_and(|button| format!("{button:?}").contains(&tip)));
}

#[test]
fn nothing_is_checked_on_its_own_with_the_setting_off() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checking(OperatingSystem::Nix, newer(Way::Page), &checks);
    harness.run();
    answered(&mut harness);
    assert_eq!(checks.load(Ordering::SeqCst), 0);
    assert!(update_button(&harness).is_none());
    // A check the person asks for tells its answer, and the newer version waits in the
    // Toolbar as one found on its own does: the setting is only whether the app looks.
    choose(&mut harness);
    assert_eq!(told(&harness).len(), 1);
    assert!(update_button(&harness).is_some());
}

#[test]
fn what_is_not_a_newer_version_shows_and_tells_nothing_when_found_on_its_own() {
    let outcomes = [
        Outcome::Newest,
        Outcome::Failed(Failure::Check("cannot reach the server".into())),
    ];
    for outcome in outcomes {
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checked_automatically(outcome, &checks);
        harness.run();
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        assert!(update_button(&harness).is_none());
        assert!(told(&harness).is_empty());
    }
}

#[test]
fn the_button_opens_the_alert_check_for_updates_shows() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checked_automatically(newer(Way::Page), &checks);
    update_button(&harness).expect("the button").click();
    harness.run();
    let [request] = &told(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Update available");
    assert_eq!(
        buttons(request),
        ["Open Download Page", "Release Notes", "Later", "Close"]
    );
    assert_eq!(checks.load(Ordering::SeqCst), 1, "no second check");
    // Close leaves the button where it is.
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(3),
    );
    harness.run();
    assert!(update_button(&harness).is_some());
}

#[test]
fn later_hides_the_button_until_a_newer_version() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checked_automatically(newer(Way::Page), &checks);
    update_button(&harness).expect("the button").click();
    harness.run();
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(2),
    );
    harness.run();
    assert!(update_button(&harness).is_none(), "hidden by Later");
    // The same version found again brings nothing back.
    let ctx = harness.ctx.clone();
    harness.state_mut().update_check.start_automatic(&ctx);
    answered(&mut harness);
    harness.run();
    assert!(update_button(&harness).is_none(), "still the same version");
    // A newer one does.
    let mut again = newer(Way::Page);
    if let Outcome::Newer { update, .. } = &mut again {
        update.version = "0.0.0+401".into();
    }
    harness.state_mut().update_check.source = Arc::new(move || again.clone());
    harness.state_mut().update_check.start_automatic(&ctx);
    answered(&mut harness);
    harness.run();
    assert!(update_button(&harness).is_some(), "a newer version");
}

#[test]
fn the_menu_item_reads_update_available_and_tells_the_waiting_update() {
    let checks = Arc::new(AtomicUsize::new(0));
    let mut harness = checked_automatically(newer(Way::Page), &checks);
    alt(&mut harness, Key::H, Some("h"));
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Check for Updates…")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Update Available…")
        .click();
    harness.run();
    answered(&mut harness);
    let [request] = &told(&harness)[..] else {
        panic!("one alert");
    };
    assert_eq!(request.title, "Update available");
    // The update that waits, as the button tells it: no check again, which could fail.
    assert_eq!(checks.load(Ordering::SeqCst), 1);
}
