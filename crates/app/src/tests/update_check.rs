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
use crate::update::{self, Failure, Outcome, Target, Way};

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
    assert!(request.message.ends_with("is the latest version."));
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
        (Zip, Way::Page),
        (AppImage, Way::Page),
        (Apk, Way::Page),
        (Deb, Way::Manager),
        (Rpm, Way::Manager),
        (Tarball, Way::Script),
    ];
    for (kind, way) in kinds {
        let here = || unreachable!("only the macOS app and the Windows installer look");
        assert_eq!(update::way(kind, true, here), way, "{kind:?}");
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checking(OperatingSystem::Nix, newer(way.clone()), &checks);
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
            Way::Install(_) | Way::Blocked(_) => unreachable!("the installers', below"),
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

/// The version the running build is taken to be, so a test reads it by its words.
const RUNNING: &str = "0.1.0";
/// The version found, and where a release build's notes are.
const FOUND: &str = "0.2.0";
const RELEASE_NOTES: &str = "https://apertrust.org/release-notes/0.2.0/";

/// The bench in `theme` of a build, a development one where `dev`, whose automatic check
/// found the release `FOUND` with its notes at `notes`, the Update button showing.
fn updating(dev: bool, theme: Builtin, notes: &str) -> Harness<'static, Bench> {
    let settings = Settings {
        theme,
        ..Settings::default()
    };
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    let mut harness = bench_on(
        OperatingSystem::Nix,
        &settings,
        size,
        1.0,
        with_drawn_alerts(),
        restart,
    );
    harness.run();
    let update = Update {
        version: FOUND.into(),
        notes: notes.into(),
        download_page: PAGE.into(),
        package: None,
    };
    let outcome = Outcome::Newer {
        update,
        way: Way::Page,
    };
    let check = &mut harness.state_mut().update_check;
    check.source = Arc::new(move || outcome.clone());
    check.program.dev = dev;
    check.program.version = RUNNING;
    automatic(&mut harness);
    harness.run();
    answered(&mut harness);
    harness.run();
    harness
}

/// The pointer on the Update button, its tooltip drawn.
fn hover_update(harness: &mut Harness<'_, Bench>) {
    update_button(harness).expect("the button").hover();
    harness.run();
}

/// Where the top of the tooltip's `label` is, if it is shown.
fn tip_top(harness: &Harness<'_, Bench>, role: Role, label: &str) -> Option<f32> {
    harness
        .query_by_role_and_label(role, label)
        .map(|node| node.rect().top())
}

/// The names of the textures drawn at the logo's size, 120 points.
fn logos(harness: &Harness<'_, Bench>) -> Vec<String> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    let mut names: Vec<String> = (textures.allocated())
        .map(|(_, meta)| meta.name.clone())
        .filter(|name| name.starts_with("picture apertrust-logo") && name.ends_with(" 120px"))
        .collect();
    names.sort();
    names
}

/// Hovering the button shows the small logo, then the version installed, then the one
/// found, from the top down, and a release build's Release Notes after them.
#[test]
fn the_tooltip_shows_the_logo_then_both_versions_then_the_notes() {
    let mut harness = updating(false, Builtin::Dark, RELEASE_NOTES);
    assert!(
        tip_top(&harness, Role::Label, "Installed:").is_none(),
        "not hovered"
    );
    hover_update(&mut harness);
    let logo = tip_top(&harness, Role::Image, "Apertrust").expect("the logo");
    let installed = tip_top(&harness, Role::Label, "Installed:").expect("its label");
    let found = tip_top(&harness, Role::Label, "Available:").expect("its label");
    let notes = tip_top(&harness, Role::Link, "Release Notes").expect("the link");
    assert!(logo < installed && installed < found && found < notes);
    // The versions, beside their labels, in a column of their own.
    let version = |text| harness.get_by_role_and_label(Role::Label, text).rect();
    let (running, newer) = (version(RUNNING), version(FOUND));
    assert!((running.top() - installed).abs() < 3.0, "beside Installed:");
    assert!((newer.top() - found).abs() < 3.0, "beside Available:");
    assert_eq!(running.left(), newer.left(), "aligned");
    let installed_label = harness
        .get_by_role_and_label(Role::Label, "Installed:")
        .rect();
    assert!(installed_label.right() < running.left());
}

/// Screen readers hear one sentence for the button, as the alert words it.
#[test]
fn the_button_s_description_is_the_one_sentence() {
    for (dev, app) in [(false, "Apertrust"), (true, "Apertrust Nightly")] {
        let mut harness = updating(dev, Builtin::Dark, RELEASE_NOTES);
        hover_update(&mut harness);
        let button = update_button(&harness).expect("the button");
        let said = format!("{app} {FOUND} is available. You have {RUNNING}.");
        assert_eq!(
            button.accesskit_node().data().description(),
            Some(said.as_str())
        );
    }
}

/// A development build says Nightly after the logo and has no notes link; a release build
/// has the link and no Nightly; each theme draws its own logo, at 120 points.
#[test]
fn the_tooltip_follows_the_build_and_the_theme() {
    let cases = [
        (false, Builtin::Dark, "picture apertrust-logo-dark 120px"),
        (false, Builtin::Light, "picture apertrust-logo 120px"),
        (true, Builtin::Dark, "picture apertrust-logo-dark 120px"),
        (true, Builtin::Light, "picture apertrust-logo 120px"),
    ];
    for (dev, theme, logo) in cases {
        let case = format!("dev {dev}, {theme:?}");
        let mut harness = updating(dev, theme, RELEASE_NOTES);
        assert!(
            logos(&harness).is_empty(),
            "{case}: nothing before the hover"
        );
        hover_update(&mut harness);
        assert_eq!(logos(&harness), [logo], "{case}");
        let nightly = tip_top(&harness, Role::Label, "Nightly");
        let notes = tip_top(&harness, Role::Link, "Release Notes");
        assert_eq!(nightly.is_some(), dev, "{case}: Nightly");
        assert_eq!(notes.is_none(), dev, "{case}: Release Notes");
        if let (Some(nightly), Some(logo)) = (nightly, tip_top(&harness, Role::Image, "Apertrust"))
        {
            assert!((nightly - logo).abs() < 40.0, "{case}: on the logo's line");
        }
    }
}

/// Only an address of https is linked, as the alert opens only those.
#[test]
fn the_tooltip_links_no_notes_that_are_not_https() {
    let mut harness = updating(
        false,
        Builtin::Dark,
        "http://apertrust.org/release-notes/0.2.0/",
    );
    hover_update(&mut harness);
    assert!(tip_top(&harness, Role::Label, "Installed:").is_some());
    assert!(tip_top(&harness, Role::Link, "Release Notes").is_none());
}

/// The pointer moving from the button onto the tooltip keeps it open, and pressing Release
/// Notes opens the update's notes, once, through the app's opener; the tooltip closes once
/// the pointer has left both.
#[test]
fn the_pointer_can_move_onto_the_tooltip_and_press_release_notes() {
    let mut harness = updating(false, Builtin::Dark, RELEASE_NOTES);
    hover_update(&mut harness);
    let link = harness
        .get_by_role_and_label(Role::Link, "Release Notes")
        .rect();
    harness.hover_at(link.center());
    harness.run();
    assert!(
        tip_top(&harness, Role::Link, "Release Notes").is_some(),
        "still open"
    );
    assert!(
        harness.state().stand.urls().is_empty(),
        "nothing pressed yet"
    );
    harness
        .get_by_role_and_label(Role::Link, "Release Notes")
        .click();
    harness.run();
    assert_eq!(harness.state().stand.urls(), [RELEASE_NOTES]);
    assert!(
        told(&harness).is_empty(),
        "no alert: the button was not pressed"
    );
    // Away from both, it closes.
    harness.hover_at(egui::pos2(600.0, 500.0));
    harness.run();
    assert!(
        tip_top(&harness, Role::Label, "Installed:").is_none(),
        "closed"
    );
}

/// Pressing the button itself still opens the alert, whose Release Notes is the way
/// without a pointer, and opens no link.
#[test]
fn pressing_the_button_opens_the_alert_and_no_link() {
    let mut harness = updating(false, Builtin::Dark, RELEASE_NOTES);
    hover_update(&mut harness);
    update_button(&harness).expect("the button").click();
    harness.run();
    assert_eq!(told(&harness).len(), 1);
    assert!(harness.state().stand.urls().is_empty());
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

/// A newer Apertrust Nightly with its macOS package, as the nightly's list names it.
fn newer_app(way: Way) -> Outcome {
    let update = Update {
        version: "0.0.0+400".into(),
        notes: NOTES.into(),
        download_page: PAGE.into(),
        package: Some(apertrust_base::update::Package {
            url: "https://github.com/apertrust/apertrust/releases/download/nightly/apertrust-nightly-macos-aarch64.app.tar.gz".into(),
            size: 98_765_432,
            sha256: "ab".repeat(32),
        }),
    };
    Outcome::Newer { update, way }
}

/// The macOS app offers Update and Restart where it can replace its bundle, as one in the
/// person's own Applications folder; run from its disk image, or wherever it cannot, the
/// download page, saying why.
#[test]
fn the_macos_app_offers_update_and_restart_where_it_can_replace_itself() {
    use crate::update::install::{self, Blocked, Facts, decide};
    let root = tempfile::tempdir().unwrap();
    let bundle = crate::testing::update::running(root.path());
    let here = || install::replaceable(&bundle).map(|()| Target::Bundle(bundle.clone()));
    let installs = update::way(PackageKind::App, true, here);
    assert_eq!(installs, Way::Install(Target::Bundle(bundle.clone())));
    // The disk image's volume is read-only: the trial file cannot be made.
    let image = Facts {
        translocated: false,
        probe: Err(std::io::ErrorKind::ReadOnlyFilesystem),
        owner: Some(501),
    };
    let from_image = update::way(PackageKind::App, true, || {
        decide(&image).map(|()| Target::Bundle(bundle.clone()))
    });
    assert_eq!(from_image, Way::Blocked(Blocked::ReadOnly));
    let ways = [
        (
            installs,
            "Update and Restart downloads it",
            ["Update and Restart", "Release Notes", "Later", "Close"],
        ),
        (
            from_image,
            "runs from a disk that can’t be written to, such as its disk image",
            ["Open Download Page", "Release Notes", "Later", "Close"],
        ),
    ];
    for (way, says, expected) in ways {
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checking(OperatingSystem::Mac, newer_app(way), &checks);
        press_action(&mut harness, ActionId::CHECK_FOR_UPDATES);
        answered(&mut harness);
        let [request] = &told(&harness)[..] else {
            panic!("one alert");
        };
        assert!(request.message.contains(says), "{}", request.message);
        assert_eq!(buttons(request), expected);
    }
}

/// Update and Restart sends the package's download as the session's job, pinned as the
/// verified list names it, into the staging folder beside the bundle; a second press while
/// it runs sends nothing more.
#[test]
fn update_and_restart_downloads_the_package_beside_the_bundle() {
    let root = tempfile::tempdir().unwrap();
    let bundle = crate::testing::update::running(root.path());
    let checks = Arc::new(AtomicUsize::new(0));
    let outcome = newer_app(Way::Install(Target::Bundle(bundle.clone())));
    let mut harness = checking(OperatingSystem::Mac, outcome, &checks);
    update_and_restart(&mut harness);
    let sent = harness.state().record.sent();
    let downloads: Vec<_> = sent
        .iter()
        .filter(|command| matches!(command, Command::DownloadUpdate { .. }))
        .collect();
    let [
        Command::DownloadUpdate {
            url,
            size,
            sha256,
            destination,
        },
    ] = &downloads[..]
    else {
        panic!("one download: {downloads:?}");
    };
    assert!(url.ends_with("apertrust-nightly-macos-aarch64.app.tar.gz"));
    assert_eq!(
        (*size, sha256.as_str()),
        (98_765_432, "ab".repeat(32).as_str())
    );
    assert_eq!(destination, &bundle.package());
    assert!(
        told(&harness).len() == 1,
        "nothing more told while it downloads"
    );
}

/// Check for Updates… chosen and its alert's first button, Update and Restart, pressed.
fn update_and_restart(harness: &mut Harness<'_, Bench>) {
    press_action(harness, ActionId::CHECK_FOR_UPDATES);
    answered(harness);
    answer_alert(
        &harness.state().host.clone(),
        dialog_host::Answer::Pressed(0),
    );
    harness.run();
}

/// The number of the `DownloadUpdate` sent.
fn download_number(harness: &Harness<'_, Bench>) -> u64 {
    let sent = harness.state().record.sent();
    let at = sent
        .iter()
        .rposition(|command| matches!(command, Command::DownloadUpdate { .. }))
        .expect("a download sent");
    at as u64 + 1
}

/// The session's download job, as it runs the `DownloadUpdate` sent: added, its answer
/// `result`, ended; and a frame to take them.
fn downloaded(harness: &mut Harness<'_, Bench>, result: Result<std::path::PathBuf, String>) {
    use apertrust_engine::jobs::{Queue, State};
    let open = download_number(harness);
    let job = crate::testing::jobs::ids(1)[0];
    let bench = harness.state();
    bench.queue(crate::testing::jobs::added(
        job,
        Queue::UserForeground,
        Some(open),
    ));
    bench.queue(Event::UpdateDownload { open, result });
    bench.queue(crate::testing::jobs::ended(job, State::Finished, None));
    harness.step();
}

/// The package downloaded is installed off the frame and the app quits through Quit's path,
/// its restart the helper that deletes the old bundle and opens the new one; a download
/// that failed, or a package refused, is told and changes nothing.
#[cfg(unix)]
#[test]
fn a_downloaded_package_is_installed_and_the_app_quits_to_open_it() {
    use crate::testing::update::{build, nightly_package, running};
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
        let release = crate::testing::update::RELEASE;
        crate::testing::update::fake_app(&source.join("Apertrust.app"), release, "app", "400");
        crate::testing::update::package(&bundle, &source, &["Apertrust.app"]);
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
#[cfg(unix)]
#[test]
fn a_declined_quit_after_an_install_shows_no_update_and_the_next_quit_only_deletes_the_old_app() {
    use crate::testing::update::{build, nightly_package, running};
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

/// A newer Apertrust Nightly with its Windows installer, as the nightly's list names it.
fn newer_installer(way: Way) -> Outcome {
    let update = Update {
        version: "0.0.0+400".into(),
        notes: NOTES.into(),
        download_page: PAGE.into(),
        package: Some(apertrust_base::update::Package {
            url: "https://github.com/apertrust/apertrust/releases/download/nightly/apertrust-nightly-0.0.0+400-windows-x64-setup.exe".into(),
            size: 45_678_901,
            sha256: "cd".repeat(32),
        }),
    };
    Outcome::Newer { update, way }
}

/// The Windows installer offers Update and Restart where this user can write the install's
/// folder, as a per-user install's; a per-machine install, which needs an administrator,
/// gets the download page, saying why.
#[test]
fn the_windows_installer_offers_update_and_restart_where_it_can_write_its_folder() {
    use crate::update::install::Blocked;
    use crate::update::installer::Setup;
    let exe = r"C:\Users\Me\AppData\Local\Programs\Apertrust\apertrust.exe";
    let setup = Setup::of(exe.into(), std::path::Path::new(r"C:\Temp"));
    let target = Target::Installer(setup);
    let installs = update::way(PackageKind::Installer, true, || Ok(target.clone()));
    assert_eq!(installs, Way::Install(target));
    let per_machine = update::way(PackageKind::Installer, true, || Err(Blocked::NotWritable));
    assert_eq!(per_machine, Way::Blocked(Blocked::NotWritable));
    let ways = [
        (
            installs,
            "Update and Restart downloads it, quits, runs its installer",
            ["Update and Restart", "Release Notes", "Later", "Close"],
        ),
        (
            per_machine,
            "you can’t change the folder it is in",
            ["Open Download Page", "Release Notes", "Later", "Close"],
        ),
    ];
    for (way, says, expected) in ways {
        let checks = Arc::new(AtomicUsize::new(0));
        let mut harness = checking(OperatingSystem::Windows, newer_installer(way), &checks);
        press_action(&mut harness, ActionId::CHECK_FOR_UPDATES);
        answered(&mut harness);
        let [request] = &told(&harness)[..] else {
            panic!("one alert");
        };
        assert!(request.message.contains(says), "{}", request.message);
        assert_eq!(buttons(request), expected);
    }
}

/// Update and Restart on the Windows installer downloads the installer into its staging
/// folder, then quits through Quit's path, its restart the helper that runs the installer
/// and opens the app: nothing is installed while the app runs.
#[test]
fn update_and_restart_downloads_the_installer_and_quits_to_run_it() {
    use crate::update::installer::Setup;
    let root = tempfile::tempdir().unwrap();
    let setup = Setup::of(root.path().join("apertrust.exe"), root.path());
    let target = Target::Installer(setup.clone());
    let checks = Arc::new(AtomicUsize::new(0));
    let outcome = newer_installer(Way::Install(target.clone()));
    let mut harness = checking(OperatingSystem::Windows, outcome, &checks);
    update_and_restart(&mut harness);
    let sent = harness.state().record.sent();
    let destinations: Vec<_> = sent
        .iter()
        .filter_map(|command| match command {
            Command::DownloadUpdate { destination, .. } => Some(destination),
            _ => None,
        })
        .collect();
    assert_eq!(destinations, [&setup.package()]);
    assert!(!closing(&harness), "the app stays while it downloads");

    downloaded(&mut harness, Ok(setup.package()));
    harness.step();
    // The jobs window the download opened closes first, as Quit closes every dialog.
    let host = harness.state().host.clone();
    assert!(host.0.borrow().jobs_closing, "the jobs window closing");
    host.0.borrow_mut().jobs = None;
    harness.step();
    assert!(closing(&harness), "the app quits");
    assert!(harness.state().update_check.button().is_none());
    harness
        .state_mut()
        .restart
        .ended(crate::restart::Open::Nothing, false);
    let relaunch = harness.state().relaunch.lock().unwrap().take();
    let relaunch = relaunch.expect("the helper");
    let helpers = target.helpers(std::process::id());
    assert_eq!(
        relaunch.launcher, helpers.opens,
        "the helper that runs the installer"
    );
}

/// The quit after Update and Restart on the Windows installer declined, where a job runs: the
/// app runs on, the installer downloaded and waiting. A check after it tells the version
/// downloaded, which a restart installs, with Restart and Later, never that it is installed.
#[test]
fn a_declined_quit_after_the_installer_is_downloaded_tells_a_restart_installs_it() {
    use crate::update::installer::Setup;
    use apertrust_engine::jobs::{Queue, State};
    let root = tempfile::tempdir().unwrap();
    let setup = Setup::of(root.path().join("apertrust.exe"), root.path());
    let checks = Arc::new(AtomicUsize::new(0));
    let outcome = newer_installer(Way::Install(Target::Installer(setup.clone())));
    let mut harness = checking(OperatingSystem::Windows, outcome, &checks);
    update_and_restart(&mut harness);
    let export = crate::testing::jobs::ids(2)[1];
    let added = crate::testing::jobs::added(export, Queue::UserForeground, None);
    harness.state().queue(added);
    downloaded(&mut harness, Ok(setup.package()));
    harness.step();
    let host = harness.state().host.clone();
    host.0.borrow_mut().jobs = None;
    harness.step();
    // The quit alert, as the export runs, declined.
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    harness.run();
    assert!(!closing(&harness), "the app stays");
    harness
        .state()
        .queue(crate::testing::jobs::ended(export, State::Finished, None));
    harness.step();

    press_action(&mut harness, ActionId::CHECK_FOR_UPDATES);
    answered(&mut harness);
    let asked = told(&harness);
    let request = asked.last().expect("told");
    assert_eq!(request.title, "Update ready");
    let says = format!(
        "{} 0.0.0+400 is downloaded. Restart to install it.",
        crate::window::APP_NAME
    );
    assert_eq!(request.message, says);
    assert_eq!(buttons(request), ["Restart", "Later"]);
}
