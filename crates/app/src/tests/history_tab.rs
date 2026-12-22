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

//! The History tab: its steps, their menus and the rocker.

use super::*;

/// The History tab holds the History section, with no Scopes, drawn from the mirror's
/// history: with no photo Original alone, disabled; with one, its steps, a click going
/// to one. The other tabs have no History section.
#[test]
fn the_history_tab_lists_the_photo_s_history() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-history");
    let mut harness = editing(&folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Scopes")
            .is_none()
    );
    let original = harness.get_by_role_and_label(Role::TreeItem, "Original");
    assert!(original.accesskit_node().is_disabled());
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 2)));
    let steps = vec![crate::testing::history::step(7, &["exposure"], None)];
    mirror.apply(Event::History(crate::testing::history::history(
        2, steps, None, None,
    )));
    harness.run();
    harness
        .get_by_role_and_label(Role::TreeItem, "Original")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::TreeItem, "Step 1: Exposure");
    assert_eq!(harness.state().sent, [Command::GoTo { step: None }]);
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.run();
    assert!(harness.query_by_role(Role::List).is_none());
}

/// A plain click on a step goes to it, as darktable's click on an item does: `GoTo`,
/// the tab staying History. Shift-click opens the step's tool in its tab and sends
/// nothing. A Shift the window's input still holds, its release lost while a dialog
/// held it, does not make a plain click a Shift-click: the click's own event says.
#[test]
fn a_click_on_a_step_goes_to_it_and_only_shift_click_opens_its_tool() {
    use crate::testing::mirror::photo;
    use apertrust_engine::session::StepId;
    let folder = crate::testing::settings::Folder::new("panel-history-steps");
    let mut harness = tools_panel(&folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 3)));
    let steps = vec![
        crate::testing::history::step(7, &["exposure"], None),
        crate::testing::history::step(8, &["grain"], None),
    ];
    mirror.apply(Event::History(crate::testing::history::history(
        3, steps, None, None,
    )));
    harness.run();
    let item = |harness: &Harness<'_, ToolsPanel>, name: &str| {
        harness
            .get_by_role_and_label(Role::TreeItem, name)
            .rect()
            .center()
    };
    harness
        .get_by_role_and_label(Role::TreeItem, "Step 1: Exposure")
        .click();
    harness.run();
    let to_first = Command::GoTo {
        step: Some(StepId(7)),
    };
    assert_eq!(harness.state().commands(), std::slice::from_ref(&to_first));
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);
    // Shift still down for egui, its release lost: a plain click is still plain.
    harness.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    harness.run();
    let at = item(&harness, "Step 1: Exposure");
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
    assert_eq!(harness.state().commands(), [to_first.clone(), to_first]);
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);
    // Shift-click: Grain's section, in Effects, open; no command.
    harness.state_mut().forget_sent();
    harness
        .get_by_role_and_label(Role::TreeItem, "Step 2: Grain")
        .click_modifiers(Modifiers::SHIFT);
    harness.run();
    assert!(
        harness.state().commands().is_empty(),
        "{:?}",
        harness.state().commands()
    );
    assert_eq!(harness.state().shell.workspace.panel_tab, 4);
    assert!(
        harness
            .state()
            .shell
            .section_open(&apertrust_tools::processing::grain::Grain.definition().tool)
    );
}

/// The History tab, on a photo `opened` with `values`, holding three steps, Exposure,
/// Grain and Vignetting, all applied.
fn three_steps(
    folder: &crate::testing::settings::Folder,
    opened: Photo,
    values: Values,
) -> Harness<'static, ToolsPanel> {
    let mut harness = tools_panel(folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(opened));
    mirror.apply(Event::Values(values));
    let steps = vec![
        crate::testing::history::step(7, &["exposure"], None),
        crate::testing::history::step(8, &["grain"], None),
        crate::testing::history::step(9, &["vignetting"], None),
    ];
    mirror.apply(Event::History(crate::testing::history::history(
        3, steps, None, None,
    )));
    harness.run();
    harness
}

/// A step's menu's items, by their words, and whether each is enabled.
fn step_menu_items(harness: &Harness<'_, ToolsPanel>, step: &str) -> Vec<(String, bool)> {
    let menu = harness.get_by_role_and_label(Role::Menu, step);
    (menu.query_all_by_role(Role::MenuItem))
        .map(|node| {
            let node = node.accesskit_node();
            (node.label().unwrap_or_default(), !node.is_disabled())
        })
        .collect()
}

/// Decision 91: a right-click on a step opens its menu, Go to Step, Show Tool, Compress
/// up to Here and Truncate after Here, each sending its History command with the step
/// as its target; Show Tool reveals the step's tool, sending nothing. On the end's line
/// Go to Step, and with nothing after it Truncate after Here, are disabled.
#[test]
fn a_step_s_menu_sends_its_command_with_the_step() {
    use crate::testing::mirror::photo;
    use apertrust_engine::session::StepId;
    let folder = crate::testing::settings::Folder::new("panel-history-step-menu");
    let mut harness = three_steps(&folder, photo(1), photo_values(1.5, 3));
    let at = |harness: &Harness<'_, ToolsPanel>, name: &str| {
        let item = harness.get_by_role_and_label(Role::TreeItem, name);
        item.rect().center()
    };
    let choose = |harness: &mut Harness<'_, ToolsPanel>, step: &str, item: &str| {
        let line = at(harness, step);
        right_click_at(harness, line);
        harness.get_by_role_and_label(Role::MenuItem, item).click();
        harness.run();
        harness.state_mut().take_commands()
    };
    let first = at(&harness, "Step 1: Exposure");
    right_click_at(&mut harness, first);
    let enabled = |words: &str| (words.to_owned(), true);
    assert_eq!(
        step_menu_items(&harness, "Step 1"),
        [
            enabled("Go to Step"),
            enabled("Show Tool"),
            enabled("Compress up to Here"),
            enabled("Truncate After Here"),
        ]
    );
    // A right-click goes to no step by itself.
    assert!(harness.state().commands().is_empty());
    harness.key_press(egui::Key::Escape);
    harness.run();
    let to_first = Command::GoTo {
        step: Some(StepId(7)),
    };
    let sent = choose(&mut harness, "Step 1: Exposure", "Go to Step");
    assert_eq!(sent, std::slice::from_ref(&to_first));
    let first = Some(StepId(7));
    // The last step has nothing after it, so Compress up to Here runs at once there; where
    // steps follow, it asks first (`a_step_s_compress_up_to_here_asks_first_where_steps_follow_it`).
    let sent = choose(&mut harness, "Step 3: Vignetting", "Compress up to Here");
    assert_eq!(
        sent,
        [Command::Compress {
            up_to: Some(StepId(9))
        }]
    );
    let sent = choose(&mut harness, "Step 1: Exposure", "Truncate After Here");
    assert_eq!(sent, [Command::Truncate { after: first }]);
    // Show Tool: Grain's section, in Effects, open; no command.
    let sent = choose(&mut harness, "Step 2: Grain", "Show Tool");
    assert!(sent.is_empty(), "{sent:?}");
    assert_eq!(harness.state().shell.workspace.panel_tab, 4);
    let grain = &apertrust_tools::processing::grain::Grain.definition().tool;
    assert!(harness.state().shell.section_open(grain));
    // The end's line: there already, and nothing after it to truncate.
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    harness.run();
    let last = at(&harness, "Step 3: Vignetting");
    right_click_at(&mut harness, last);
    assert_eq!(
        step_menu_items(&harness, "Step 3"),
        [
            ("Go to Step".to_owned(), false),
            enabled("Show Tool"),
            enabled("Compress up to Here"),
            ("Truncate After Here".to_owned(), false),
        ]
    );
}

/// Compress up to Here asks first where steps follow its step, as Compress History does, the
/// step the one selected: Cancel and a dismissal leave the log, a yes sends `Compress` up to
/// the step; on the last step it runs at once.
#[test]
fn a_step_s_compress_up_to_here_asks_first_where_steps_follow_it() {
    use apertrust_engine::session::StepId;
    let chosen = |harness: &mut Harness<'_, Dialogged>, step: &str| {
        let line = harness.get_by_role_and_label(Role::TreeItem, step);
        let line = line.rect().center();
        right_click_at(harness, line);
        harness
            .get_by_role_and_label(Role::MenuItem, "Compress up to Here")
            .click();
        harness.run();
    };
    let ready = |host: &FakeHost| {
        let mut harness = dialogged(host.clone());
        harness.run();
        history_ending(&mut harness, 4, 4);
        harness.state_mut().shell.workspace.panel_tab = HISTORY;
        harness.run();
        harness
    };
    for (answer, sent) in [
        (dialog_host::Answer::Pressed(1), 0),
        (dialog_host::Answer::Dismissed, 0),
        (dialog_host::Answer::Pressed(0), 1),
    ] {
        let host = with_alerts();
        let mut harness = ready(&host);
        chosen(&mut harness, "Step 2: Exposure");
        let request = host.0.borrow().alerts[0].clone();
        assert_eq!(request.title, "Compress the history?", "{answer:?}");
        assert_eq!(
            request.message, "The 2 steps after the selected one will be removed.",
            "{answer:?}"
        );
        assert_eq!(request.default, 1, "Cancel is the default");
        assert_eq!(compresses(&harness), 0, "nothing until it is answered");
        answer_alert(&host, answer);
        harness.step();
        assert_eq!(compresses(&harness), sent, "{answer:?}");
        if sent == 1 {
            assert_eq!(
                harness.state().commands(),
                [Command::Compress {
                    up_to: Some(StepId(2))
                }]
            );
        }
    }
    // The last step: nothing follows it, so nothing is asked.
    let host = with_alerts();
    let mut harness = ready(&host);
    chosen(&mut harness, "Step 4: Exposure");
    assert_eq!(asked_alerts(&host), 0, "nothing asked");
    assert_eq!(
        harness.state().commands(),
        [Command::Compress {
            up_to: Some(StepId(4))
        }]
    );
    // A yes after steps were added to the log asks again, naming them.
    let host = with_alerts();
    let mut harness = ready(&host);
    chosen(&mut harness, "Step 2: Exposure");
    history_ending(&mut harness, 5, 5);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 0);
    let again = host.0.borrow().alerts[1].clone();
    assert_eq!(
        again.message,
        "The 3 steps after the selected one will be removed."
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 1);
}

/// Where the platform shows no alert, Compress up to Here rests on a step with steps after
/// it, saying why, and sends nothing; on the last step it runs.
#[test]
fn where_no_alert_can_be_shown_compress_up_to_here_rests_but_on_the_last_step() {
    use apertrust_engine::session::StepId;
    let os = OperatingSystem::Unknown;
    let host = FakeHost::on(os);
    let mut harness = dialogged_on(os, host.clone());
    harness.run();
    history_ending(&mut harness, 4, 4);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    harness.run();
    let line = harness.get_by_role_and_label(Role::TreeItem, "Step 2: Exposure");
    let line = line.rect().center();
    right_click_at(&mut harness, line);
    let item = harness.get_by_role_and_label(Role::MenuItem, "Compress up to Here");
    assert!(item.accesskit_node().is_disabled());
    item.hover();
    harness.run();
    harness.get_by_label(
        "Compress up to Here asks first when steps follow this one, and that question can’t \
         be shown here yet. Choose the last step to compress without asking.",
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Compress up to Here")
        .click();
    harness.run();
    assert!(harness.state().commands().is_empty(), "nothing sent");
    assert_eq!(asked_alerts(&host), 0, "nothing asked");
    harness.key_press(egui::Key::Escape);
    harness.run();
    let line = harness.get_by_role_and_label(Role::TreeItem, "Step 4: Exposure");
    let line = line.rect().center();
    right_click_at(&mut harness, line);
    let item = harness.get_by_role_and_label(Role::MenuItem, "Compress up to Here");
    assert!(!item.accesskit_node().is_disabled());
    item.click();
    harness.run();
    assert_eq!(
        harness.state().commands(),
        [Command::Compress {
            up_to: Some(StepId(4))
        }]
    );
}

/// Decision 91: Shift+F10 and the Menu key on a focused step open its menu, from which
/// the keys choose as a pointer does.
#[test]
fn the_keys_open_a_focused_step_s_menu() {
    use crate::testing::mirror::photo;
    use apertrust_engine::session::StepId;
    let folder = crate::testing::settings::Folder::new("panel-history-step-menu-keys");
    let mut harness = three_steps(&folder, photo(1), photo_values(1.5, 3));
    let focus = |harness: &mut Harness<'_, ToolsPanel>| {
        harness
            .get_by_role_and_label(Role::TreeItem, "Step 2: Grain")
            .focus();
        harness.run();
    };
    focus(&mut harness);
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    harness.run();
    assert_eq!(step_menu_items(&harness, "Step 2").len(), 4);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Step 2")
            .is_none()
    );
    focus(&mut harness);
    harness.key_press(egui::Key::Menu);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Go to Step")
        .click();
    harness.run();
    assert_eq!(
        harness.state().commands(),
        [Command::GoTo {
            step: Some(StepId(8))
        }]
    );
}

/// Decision 91: on a photo open for viewing only, and on one not yet live, a step's
/// menu shows Go to Step, Compress up to Here and Truncate after Here disabled, each
/// with its tip, as History's ⋯ items are; Show Tool still opens the tool, as
/// Shift-click does.
#[test]
fn a_step_s_menu_rests_where_the_photo_takes_no_edit() {
    use crate::testing::mirror::photo;
    use apertrust_engine::sidecar::Newer;
    let newer = Photo {
        view_only: Some(ViewOnly {
            build: Some("9.9.9".to_owned()),
            reason: Reason::Newer(Newer::Tool("lens".to_owned())),
        }),
        ..photo(1)
    };
    let loading = Values {
        live: false,
        ..photo_values(1.5, 3)
    };
    let cases = [
        (
            "panel-history-step-menu-viewing",
            newer,
            photo_values(1.5, 3),
        ),
        ("panel-history-step-menu-loading", photo(1), loading),
    ];
    for (name, opened, values) in cases {
        let folder = crate::testing::settings::Folder::new(name);
        let mut harness = three_steps(&folder, opened, values);
        assert!(!harness.state().mirror.takes_edits(), "{name}");
        let line = harness.get_by_role_and_label(Role::TreeItem, "Step 1: Exposure");
        let line = line.rect().center();
        right_click_at(&mut harness, line);
        assert_eq!(
            step_menu_items(&harness, "Step 1"),
            [
                ("Go to Step".to_owned(), false),
                ("Show Tool".to_owned(), true),
                ("Compress up to Here".to_owned(), false),
                ("Truncate After Here".to_owned(), false),
            ],
            "{name}"
        );
        harness
            .get_by_role_and_label(Role::MenuItem, "Compress up to Here")
            .hover();
        harness.run();
        harness.get_by_label(
            "Goes to this step, then keeps each tool’s last step up to it and removes the \
             rest.",
        );
        harness
            .get_by_role_and_label(Role::MenuItem, "Show Tool")
            .click();
        harness.run();
        assert!(harness.state().commands().is_empty(), "{name}");
        assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST, "{name}");
    }
}

/// Decision 91: only a step's line has a menu: a right-click on the Defaults' line or
/// on Original opens none, and sends nothing.
#[test]
fn a_group_s_line_and_original_open_no_menu() {
    use crate::testing::mirror::photo;
    use apertrust_engine::session::HistoryStep;
    let folder = crate::testing::settings::Folder::new("panel-history-step-menu-none");
    let mut harness = tools_panel(&folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 3)));
    let default = |id, tool| {
        Arc::new(HistoryStep {
            source: StepSource::Default,
            ..(*crate::testing::history::step(id, &[tool], None)).clone()
        })
    };
    let steps = vec![
        default(5, "exposure"),
        default(6, "grain"),
        crate::testing::history::step(7, &["vignetting"], None),
    ];
    mirror.apply(Event::History(crate::testing::history::history(
        3, steps, None, None,
    )));
    harness.run();
    for name in ["Steps 1 to 2: Defaults", "Original"] {
        let line = harness.get(egui_kittest::kittest::by().predicate(|node| {
            node.role() == Role::TreeItem && node.label().is_some_and(|l| l.starts_with(name))
        }));
        let line = line.rect().center();
        right_click_at(&mut harness, line);
        assert!(harness.query_by_role(Role::Menu).is_none(), "{name}");
        assert!(harness.state().commands().is_empty(), "{name}");
    }
}

/// A step's menu acts on its step as the history stands when a choice is made: Go to
/// Step on a step the history no longer holds sends nothing.
#[test]
fn a_step_s_menu_on_a_step_gone_sends_nothing() {
    let folder = crate::testing::settings::Folder::new("panel-history-step-menu-gone");
    let opened = crate::testing::mirror::photo(1);
    let mut harness = three_steps(&folder, opened, photo_values(1.5, 3));
    let line = harness.get_by_role_and_label(Role::TreeItem, "Step 1: Exposure");
    let line = line.rect().center();
    right_click_at(&mut harness, line);
    // Another program's edit, say, taken in while the menu is open: step 1 is gone.
    let steps = vec![
        crate::testing::history::step(8, &["grain"], None),
        crate::testing::history::step(9, &["vignetting"], None),
    ];
    let history = crate::testing::history::history(4, steps, None, None);
    harness.state_mut().mirror.apply(Event::History(history));
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Go to Step")
        .click();
    harness.run();
    assert!(
        harness.state().commands().is_empty(),
        "{:?}",
        harness.state().commands()
    );
}

/// A step's menu belongs to the photo it opened on: another photo opening while it is
/// open closes it, and nothing is sent.
#[test]
fn a_step_s_menu_closes_as_another_photo_opens() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-history-step-menu-photo");
    let mut harness = three_steps(&folder, photo(1), photo_values(1.5, 3));
    let line = harness.get_by_role_and_label(Role::TreeItem, "Step 1: Exposure");
    let line = line.rect().center();
    right_click_at(&mut harness, line);
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Step 1")
            .is_some()
    );
    let other = Photo {
        path: PathBuf::from("/photos/b.ARW"),
        ..photo(2)
    };
    harness.state_mut().mirror.apply(Event::Opened(other));
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none());
    assert!(
        harness.state().commands().is_empty(),
        "{:?}",
        harness.state().commands()
    );
}

/// The History tab's rocker on a step's line of a tool not always on (decision 115) asks
/// for the change the header's rocker makes, `Enable`, which the app sends, shows at once
/// and says as the header's, and never `Hide`; on a photo open for viewing only it shows the state and asks for
/// nothing.
#[test]
fn the_history_rocker_turns_its_tool_on_and_off_as_the_header_s_does() {
    use crate::testing::mirror::photo;
    use apertrust_engine::sidecar::Newer;
    let folder = crate::testing::settings::Folder::new("panel-history-rocker");
    let mut harness = editing(&folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let steps = || {
        vec![
            crate::testing::history::step(7, &["exposure"], None),
            crate::testing::history::step(8, &["grain"], None),
        ]
    };
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(photo_values(1.5, 3)));
    mirror.apply(Event::History(crate::testing::history::history(
        3,
        steps(),
        None,
        None,
    )));
    harness.run();
    assert!(harness.state().mirror.takes_edits());
    let rocker = |harness: &mut Harness<'_, Editing>| {
        harness
            .get_by_role_and_label(Role::TreeItem, "Step 2: Grain")
            .hover();
        harness.run();
        let rocker = harness.get_by_role_and_label(Role::Button, "Apply Grain");
        rocker.accesskit_node().toggled()
    };
    // Grain untouched, off: a click turns it on.
    let toggled = rocker(&mut harness);
    assert_eq!(toggled, Some(Toggled::False));
    harness
        .get_by_role_and_label(Role::Button, "Apply Grain")
        .click();
    harness.run();
    let on = Change::Enable {
        tool: "grain",
        on: true,
    };
    assert_eq!(harness.state().changes, std::slice::from_ref(&on));
    assert!(harness.state().sent.is_empty());
    // As the rocker's: sent as `Enable`, shown at once, said politely.
    let (command, shown) = sent(on.clone()).unwrap();
    assert_eq!(
        command,
        Command::Enable {
            tool: "grain".to_owned(),
            on: true
        }
    );
    for pending in shown {
        harness.state_mut().mirror.pend(4, pending);
    }
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.say_change(&on, &ctx);
    assert_eq!(harness.state().shell.workspace.announced, "Grain applied");
    let toggled = rocker(&mut harness);
    assert_eq!(toggled, Some(Toggled::True));
    // A newer build's edit, open for viewing only: the state shown, nothing asked.
    harness.state_mut().changes.clear();
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(Photo {
        view_only: Some(ViewOnly {
            build: Some("9.9.9".to_owned()),
            reason: Reason::Newer(Newer::Tool("lens".to_owned())),
        }),
        ..photo(2)
    }));
    mirror.apply(Event::Values(photo_values(1.5, 5)));
    mirror.apply(Event::History(crate::testing::history::history(
        5,
        steps(),
        None,
        None,
    )));
    harness.run();
    assert!(!harness.state().mirror.takes_edits());
    let toggled = rocker(&mut harness);
    assert_eq!(toggled, Some(Toggled::False));
    harness
        .get_by_role_and_label(Role::Button, "Apply Grain")
        .click();
    harness.run();
    assert!(harness.state().changes.is_empty());
    assert!(harness.state().sent.is_empty());
}

/// A tool on by default turned off, as the session reports it: the rocker on its step
/// shows it off, and a click asks its rocker's change turning it on.
#[test]
fn the_history_rocker_turns_a_tool_on_by_default_that_is_off_on() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-history-rocker-off");
    let mut harness = editing(&folder);
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let mut values = photo_values(1.5, 3);
    let exposure = (values.tools.iter_mut()).find(|state| state.tool == "exposure");
    let exposure = exposure.unwrap();
    assert!(!exposure.always_on);
    (exposure.enabled, exposure.off) = (false, true);
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(values));
    let steps = vec![crate::testing::history::step(7, &["exposure"], None)];
    mirror.apply(Event::History(crate::testing::history::history(
        3, steps, None, None,
    )));
    harness.run();
    harness
        .get_by_role_and_label(Role::TreeItem, "Step 1: Exposure")
        .hover();
    harness.run();
    let rocker = harness.get_by_role_and_label(Role::Button, "Apply Exposure");
    assert_eq!(rocker.accesskit_node().toggled(), Some(Toggled::False));
    rocker.click();
    harness.run();
    let on = Change::Enable {
        tool: "exposure",
        on: true,
    };
    assert_eq!(harness.state().changes, [on]);
}

/// Tab from a step's line, moved after the frame through the window's regions, reaches
/// the line's rocker, which stays drawn while it has the focus, and Tab again the next
/// line; Shift+Tab walks back from the next line and from the rocker to the line.
#[test]
fn tab_from_a_history_line_reaches_its_rocker_then_the_next_line() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.state().open_sized([6000, 4000]);
    harness.run();
    harness.state_mut().shell.workspace.panel_tab = HISTORY;
    let steps = vec![
        crate::testing::history::step(7, &["exposure"], None),
        crate::testing::history::step(8, &["grain"], None),
        crate::testing::history::step(9, &["vignetting"], None),
    ];
    let history = crate::testing::history::history(3, steps, None, None);
    harness.state().queue(Event::History(history));
    harness.run();
    harness
        .get_by_role_and_label(Role::TreeItem, "Step 2: Grain")
        .focus();
    harness.run();
    let mut tab = |modifiers| {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        focused_name(&harness)
    };
    let walked = [
        tab(Modifiers::NONE),
        tab(Modifiers::NONE),
        tab(Modifiers::SHIFT),
        tab(Modifiers::NONE),
        tab(Modifiers::SHIFT),
    ];
    assert_eq!(
        walked,
        [
            "Apply Grain",
            "Step 1: Exposure",
            "Step 2: Grain",
            "Apply Grain",
            "Step 2: Grain",
        ]
    );
}

/// A click on the History tab in the tab bar runs its action and shows the History
/// section, as the Tools panel draws it.
#[test]
fn a_click_on_the_history_tab_shows_the_history_section() {
    let folder = crate::testing::settings::Folder::new("panel-history-click");
    let mut harness = tools_panel(&folder);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Tree, "History")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Tab, "History").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, HISTORY);
    harness.get_by_role_and_label(Role::Tree, "History");
    harness.get_by_role_and_label(Role::TreeItem, "Original");
}

/// Shift-click on a step's History line, a default step's among them, opens the tool's
/// section in the first tab that lists it, to be scrolled to as that tab shows; a
/// tool no tab lists, as an operation's unowned parameters, changes nothing.
#[test]
fn a_tool_a_history_line_opens_is_shown_in_its_tab_open() {
    let mut shell = opened_on("history");
    shell.reveal("grain", &egui::Context::default());
    assert_eq!(shell.workspace.panel_tab, 4);
    assert!(shell.section_open(&apertrust_tools::processing::grain::Grain.definition().tool));
    assert!(shell.revealing());
    shell.workspace.reveal = None;
    // An operation no tool owns yet, bilat, standing for a line of unowned
    // parameters: a state made for the test.
    shell.reveal("bilat", &egui::Context::default());
    assert_eq!(shell.workspace.panel_tab, 4);
    assert_eq!(shell.workspace.reveal, None);
    assert!(!shell.revealing());
}

/// Decision 93: History's header has a Compress History button, just left of ↺, which runs
/// the action as ⋯'s item does.
#[test]
fn the_header_s_compress_button_runs_compress_history() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-history-compress-button");
    let mut harness = three_steps(&folder, photo(1), photo_values(1.5, 3));
    let compress = harness.get_by_role_and_label(Role::Button, "Compress History");
    let reset = harness.get_by_role_and_label(Role::Button, "Reset edit");
    assert!(!compress.accesskit_node().is_disabled());
    // Just left of ↺: nothing between them but the gap.
    assert!(compress.rect().right() < reset.rect().left());
    assert!(reset.rect().left() - compress.rect().right() < compress.rect().width());
    assert!(harness.state().commands().is_empty());
    compress.click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_commands(),
        [Command::Compress { up_to: None }]
    );
}

/// Decision 93: where Compress History cannot run, as on a photo open for viewing only, the
/// header's button is drawn disabled, as ⋯'s item is, and a click sends nothing.
#[test]
fn the_header_s_compress_button_rests_where_compress_cannot_run() {
    use crate::testing::mirror::photo;
    use apertrust_engine::sidecar::Newer;
    let newer = Photo {
        view_only: Some(ViewOnly {
            build: Some("9.9.9".to_owned()),
            reason: Reason::Newer(Newer::Tool("lens".to_owned())),
        }),
        ..photo(1)
    };
    let folder = crate::testing::settings::Folder::new("panel-history-compress-button-rests");
    let mut harness = three_steps(&folder, newer, photo_values(1.5, 3));
    let compress = harness.get_by_role_and_label(Role::Button, "Compress History");
    assert!(compress.accesskit_node().is_disabled());
    compress.click();
    harness.run();
    assert!(harness.state().commands().is_empty());
}
