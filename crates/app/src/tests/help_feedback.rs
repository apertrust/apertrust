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

//! Help › Report a Bug… and Suggest an Idea…: asked first as the Guide is, naming GitHub,
//! with the same remembered answer, then the repository's form opened in the system's browser, the bug
//! form with the version, the system and the graphics card and nothing else.

use super::*;
use crate::testing::help::agreed;

const FORMS: &str = "https://github.com/apertrust/apertrust/issues/new";

/// Help's item `name` chosen from the menu button's Help menu.
fn choose(harness: &mut Harness<'_, Bench>, name: &str) {
    alt(harness, Key::H, Some("h"));
    harness.get_by_role_and_label(Role::MenuItem, name).click();
    harness.run();
}

/// `text` with its `%XX` escapes decoded.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = std::str::from_utf8(&bytes[at + 1..at + 3]).expect("two digits");
            out.push(u8::from_str_radix(hex, 16).expect("hex"));
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).expect("UTF-8")
}

#[test]
fn report_a_bug_asks_first_and_opens_the_bug_form_with_the_version_system_and_card() {
    let mut harness = helped(settings::Help::default());
    let card = "Test GPU (Metal, IntegratedGpu)";
    harness.state_mut().hardware.in_use = Some(crate::hardware::InUse {
        name: "Test GPU".to_owned(),
        backend: eframe::egui_wgpu::wgpu::Backend::Metal,
        software: false,
        chosen: false,
        description: card.to_owned(),
    });
    harness.run();
    choose(&mut harness, "Report a Bug…");
    let host = harness.state().host.clone();
    assert_eq!(asked_alerts(&host), 1, "asked first, as the Guide is");
    let alert = host.0.borrow().alerts[0].clone();
    assert_eq!(alert.title, "Open GitHub?");
    assert!(
        alert.message.contains("bug report form on GitHub"),
        "{}",
        alert.message
    );
    assert!(
        harness.state().stand.urls().is_empty(),
        "nothing until Open"
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.run();
    let urls = harness.state().stand.urls();
    let [url] = &urls[..] else {
        panic!("one page opened: {urls:?}")
    };
    let query = url
        .strip_prefix(&format!("{FORMS}?"))
        .unwrap_or_else(|| panic!("the issue form: {url}"));
    let fields: Vec<(&str, String)> = (query.split('&'))
        .map(|field| field.split_once('=').expect("a value"))
        .map(|(id, value)| (id, decoded(value)))
        .collect();
    let ids: Vec<&str> = fields.iter().map(|(id, _)| *id).collect();
    // The form's own fields alone: `bug.yml`'s ids.
    assert_eq!(ids, ["template", "version", "os", "gpu"]);
    assert_eq!(fields[0].1, "bug.yml");
    assert_eq!(fields[1].1, apertrust_base::program!().version);
    assert_eq!(fields[2].1, help::system());
    assert_eq!(fields[3].1, card);
    let kept = Some("https://guide.apertrust.org".to_owned());
    assert_eq!(harness.state().shell.help.allowed, kept, "the same answer");
}

#[test]
fn suggest_an_idea_opens_the_idea_form_with_nothing_filled_in() {
    let mut harness = helped(settings::Help::default());
    harness.run();
    choose(&mut harness, "Suggest an Idea…");
    let host = harness.state().host.clone();
    assert_eq!(asked_alerts(&host), 1, "asked first");
    let message = host.0.borrow().alerts[0].message.clone();
    assert!(message.contains("idea form on GitHub"), "{message}");
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.run();
    let form = format!("{FORMS}?template=idea.yml");
    assert_eq!(harness.state().stand.urls(), [form]);
}

#[test]
fn both_forms_open_at_once_once_the_guide_s_address_was_agreed_to_and_cancel_opens_none() {
    let mut harness = helped(agreed());
    harness.run();
    choose(&mut harness, "Suggest an Idea…");
    choose(&mut harness, "Report a Bug…");
    assert_eq!(asked_alerts(&harness.state().host.clone()), 0, "not asked");
    let urls = harness.state().stand.urls();
    assert_eq!(urls.len(), 2, "{urls:?}");
    assert_eq!(urls[0], format!("{FORMS}?template=idea.yml"));
    assert!(urls[1].starts_with(&format!("{FORMS}?template=bug.yml&version=")));

    let mut harness = helped(settings::Help::default());
    harness.run();
    choose(&mut harness, "Report a Bug…");
    let host = harness.state().host.clone();
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.run();
    assert!(
        harness.state().stand.urls().is_empty(),
        "Cancel opens nothing"
    );
    assert_eq!(harness.state().shell.help.allowed, None);
}

/// Where the platform shows no alert, both items rest, saying why, unless the Guide's
/// address was agreed to.
#[test]
fn without_alerts_the_forms_rest_as_the_guide_does() {
    let os = OperatingSystem::Unknown;
    let mut harness = helped_on(os, FakeHost::on(os), settings::Help::default());
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, true, false);
    for id in [ActionId::REPORT_BUG, ActionId::SUGGEST_IDEA] {
        assert_eq!(actions::why_unavailable(id, &state), Some(help::NO_ALERT));
    }
}
