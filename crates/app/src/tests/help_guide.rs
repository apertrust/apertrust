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

//! Help › Apertrust Guide (decision 97): asked first, the Guide's start page opened in the
//! system's browser on Open and its address kept, and asked again for an address not
//! agreed to.

use apertrust_ui::alert;

use super::*;

/// The Guide's start page for this build, in British English, at `base`: its version as
/// the build's own gives it, a release's `X.Y` or `development`.
pub(super) fn start_page(base: &str) -> String {
    let version = help::version_of(apertrust_base::program!().version);
    format!("{base}/{version}/en/")
}

/// The app on Linux, whose host draws its alerts, with Help's settings `help`.
pub(super) fn helped(help: settings::Help) -> Harness<'static, Bench> {
    helped_on(OperatingSystem::Nix, with_drawn_alerts(), help)
}

/// The app on `os` with the dialog host `host` and Help's settings `help`.
pub(super) fn helped_on(
    os: OperatingSystem,
    host: FakeHost,
    help: settings::Help,
) -> Harness<'static, Bench> {
    let settings = Settings {
        help,
        ..Settings::default()
    };
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    bench_on(os, &settings, size, 1.0, host, restart)
}

/// Help › Apertrust Guide chosen from the menu button's Help menu.
fn choose_guide(harness: &mut Harness<'_, Bench>) {
    alt(harness, Key::H, Some("h"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Apertrust Guide");
    item.click();
    harness.run();
}

/// The address `help.allowed` keeps, as the settings would write it.
fn allowed(harness: &Harness<'_, Bench>) -> Option<String> {
    let ctx = harness.ctx.clone();
    harness.state().shell.to_settings(&ctx).help.allowed
}

#[test]
fn the_guide_asks_first_and_open_opens_its_start_page_and_keeps_the_address() {
    let mut harness = helped(settings::Help::default());
    harness.run();
    choose_guide(&mut harness);
    let host = harness.state().host.clone();
    assert_eq!(asked_alerts(&host), 1, "asked first");
    let request = host.0.borrow().alerts[0].clone();
    assert_eq!(request.title, "Open the Apertrust Guide?");
    assert_eq!(
        request.message,
        "Help opens the Apertrust Guide, at https://guide.apertrust.org, in your web browser."
    );
    let buttons: Vec<_> = (request.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Open", alert::Role::Default),
            ("Cancel", alert::Role::Cancel)
        ]
    );
    assert!(
        harness.state().stand.urls().is_empty(),
        "nothing until Open"
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.run();
    let page = start_page("https://guide.apertrust.org");
    assert_eq!(harness.state().stand.urls(), [page]);
    let kept = Some("https://guide.apertrust.org".to_owned());
    assert_eq!(allowed(&harness), kept);
}

#[test]
fn the_guide_opens_without_asking_once_its_address_was_agreed_to() {
    let url = "https://guide.apertrust.org".to_owned();
    let mut harness = helped(settings::Help {
        url: url.clone(),
        allowed: Some(url),
    });
    harness.run();
    choose_guide(&mut harness);
    let host = harness.state().host.clone();
    assert_eq!(asked_alerts(&host), 0, "not asked");
    let page = start_page("https://guide.apertrust.org");
    assert_eq!(harness.state().stand.urls(), std::slice::from_ref(&page));
    choose_guide(&mut harness);
    assert_eq!(asked_alerts(&host), 0, "nor the second time");
    assert_eq!(harness.state().stand.urls(), [page.clone(), page]);
}

#[test]
fn cancel_opens_nothing_and_keeps_nothing_so_the_guide_asks_again() {
    for answer in [
        dialog_host::Answer::Pressed(1),
        dialog_host::Answer::Dismissed,
    ] {
        let mut harness = helped(settings::Help::default());
        harness.run();
        choose_guide(&mut harness);
        let host = harness.state().host.clone();
        answer_alert(&host, answer);
        harness.run();
        assert!(harness.state().stand.urls().is_empty(), "{answer:?}");
        assert_eq!(allowed(&harness), None, "{answer:?}");
        choose_guide(&mut harness);
        assert_eq!(asked_alerts(&host), 2, "{answer:?}: asked again");
    }
}

#[test]
fn the_guide_asks_again_at_an_address_not_agreed_to() {
    let mut harness = helped(settings::Help {
        url: "http://localhost:4321/".to_owned(),
        allowed: Some("https://guide.apertrust.org".to_owned()),
    });
    harness.run();
    choose_guide(&mut harness);
    let host = harness.state().host.clone();
    assert_eq!(asked_alerts(&host), 1, "asked for the new address");
    let request = host.0.borrow().alerts[0].clone();
    assert!(
        request.message.contains("http://localhost:4321/"),
        "{}",
        request.message
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.run();
    let page = start_page("http://localhost:4321");
    assert_eq!(harness.state().stand.urls(), [page]);
    assert_eq!(allowed(&harness), Some("http://localhost:4321/".to_owned()));
}

/// Where the platform shows no alert, Windows' until its task dialog is built, Help ›
/// Apertrust Guide is drawn disabled, saying why, unless its address was agreed to: then
/// it opens the start page without asking.
#[test]
fn without_alerts_the_guide_runs_only_once_its_address_was_agreed_to() {
    let os = OperatingSystem::Windows;
    let mut harness = helped_on(os, FakeHost::on(os), settings::Help::default());
    harness.run();
    alt(&mut harness, Key::H, Some("h"));
    let (enabled, _, _) = menu_line(&harness, Role::MenuItem, "Apertrust Guide");
    assert!(!enabled, "it would ask, and cannot here");
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, true, false);
    let why = actions::why_unavailable(ActionId::GUIDE, &state);
    assert_eq!(why, Some(help::NO_ALERT));
    harness
        .get_by_role_and_label(Role::MenuItem, "Apertrust Guide")
        .click();
    harness.run();
    assert!(harness.state().stand.urls().is_empty(), "nothing opens");

    let url = "https://guide.apertrust.org".to_owned();
    let agreed = settings::Help {
        url: url.clone(),
        allowed: Some(url),
    };
    let mut harness = helped_on(os, FakeHost::on(os), agreed);
    harness.run();
    alt(&mut harness, Key::H, Some("h"));
    let (enabled, _, _) = menu_line(&harness, Role::MenuItem, "Apertrust Guide");
    assert!(enabled, "it would not ask");
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, true, false);
    assert_eq!(actions::why_unavailable(ActionId::GUIDE, &state), None);
    choose_guide(&mut harness);
    let page = start_page("https://guide.apertrust.org");
    assert_eq!(harness.state().stand.urls(), [page]);
    assert_eq!(asked_alerts(&harness.state().host.clone()), 0);
}
