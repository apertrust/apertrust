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

use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::dialog_host;
use crate::workspaces::{Layout, Op, Panels, Workspaces};
use apertrust_ui::components::{BrowserPosition, ToolsPanelPosition};

/// The dialog as the host draws it, and what its frames asked.
struct Bench {
    content: CustomiseWorkspace,
    outputs: Vec<Output>,
    closes: usize,
}

/// The window over the workspace `id`, drawn on Linux in `which` theme and `locale`.
fn window_of(id: &str, which: Builtin, locale: Locale) -> Harness<'static, Bench> {
    window_given(id, which, locale, (None, None))
}

/// The window over the workspace `id` among `workspaces`, in the dark theme.
fn window_among(workspaces: Workspaces, id: &str) -> Harness<'static, Bench> {
    let content = CustomiseWorkspace::new(Draft::new(workspaces, id));
    bench_of(content, Builtin::Dark, Locale::EnGb)
}

/// The builtin workspaces and the person's own, "Wedding" and "Wedding copy" the ones
/// there are.
fn with_own() -> Workspaces {
    let mut workspaces = Workspaces::builtin();
    for name in ["Wedding", "Wedding copy"] {
        let id = workspaces.unused_id(name, None);
        let layout = Layout::started(name, "New tab", Panels::default());
        assert!(workspaces.apply(&Op::Add { id, layout }));
    }
    workspaces
}

/// [`window_of`] with the Tools panel's position and the Browser's set by `--conf`, as
/// `given` says.
fn window_given(
    id: &str,
    which: Builtin,
    locale: Locale,
    given: (Option<ToolsPanelPosition>, Option<BrowserPosition>),
) -> Harness<'static, Bench> {
    let draft = Draft::new(Workspaces::builtin(), id);
    let content = CustomiseWorkspace::new(draft).given(given.0, given.1);
    bench_of(content, which, locale)
}

/// `content` drawn on Linux in `which` theme and `locale`, as the host draws it.
fn bench_of(
    content: CustomiseWorkspace,
    which: Builtin,
    locale: Locale,
) -> Harness<'static, Bench> {
    let mut harness = harness()
        .with_size(vec2(WIDTH + 40.0, 760.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui_state(
            |ui, bench: &mut Bench| {
                let drawn = dialog_host::draw(ui, &mut bench.content);
                bench.closes += usize::from(drawn.close);
                bench.outputs.extend(drawn.outputs);
            },
            Bench {
                content,
                outputs: Vec::new(),
                closes: 0,
            },
        );
    harness.run();
    harness
}

#[test]
fn the_window_in_both_themes_and_the_pseudo_locale() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, locale, name) in [
        (Builtin::Dark, Locale::EnGb, "customise-workspace-dark"),
        (Builtin::Light, Locale::EnGb, "customise-workspace-light"),
        (Builtin::Dark, Locale::Pseudo, "customise-workspace-pseudo"),
    ] {
        let mut harness = window_of("essentials", which, locale);
        harness.event(egui::Event::PointerGone);
        harness.run();
        harness.fit_contents();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// The Icon box of the tab chosen, clicked: its grid opens.
fn open_icons(harness: &mut Harness<'static, Bench>) {
    click(harness, egui::accesskit::Role::ComboBox, "Icon");
    assert!(
        harness.query_by_role(egui::accesskit::Role::Menu).is_some(),
        "the grid opens"
    );
}

/// The open picker, in both themes: the tab's icon in the box, the 40 icons eight to a row,
/// the chosen one on `list_chosen`.
#[test]
fn the_open_icon_picker_in_both_themes() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "customise-workspace-icons-dark"),
        (Builtin::Light, "customise-workspace-icons-light"),
    ] {
        let mut harness = window_of("essentials", which, Locale::EnGb);
        open_icons(&mut harness);
        harness.event(egui::Event::PointerGone);
        harness.run();
        harness.fit_contents();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// The picker offers every icon of the set, in its order, eight to a row, each named by its
/// words, the tab's own selected; choosing one gives the tab its icon, which Done sends.
#[test]
fn an_icon_chosen_in_the_picker_is_the_tab_s_and_done_sends_it() {
    use egui::accesskit::Role;
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    let tab = harness
        .state()
        .content
        .draft()
        .tab()
        .expect("a tab")
        .clone();
    assert!(TAB_ICONS.contains(&tab.icon));
    open_icons(&mut harness);
    let cells: Vec<String> = harness
        .get_all_by_role(Role::MenuItemRadio)
        .filter_map(|cell| cell.accesskit_node().label())
        .collect();
    assert_eq!(cells.len(), 40);
    assert_eq!(cells.len(), TAB_ICONS.len());
    let words = apertrust_ui::translator(&harness.ctx);
    let named: Vec<String> = TAB_ICONS
        .iter()
        .map(|icon| words.text_plain(&tab_icon_message(*icon)))
        .collect();
    assert_eq!(cells, named);
    let selected = harness
        .get_all_by_role(Role::MenuItemRadio)
        .filter(|cell| cell.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .count();
    assert_eq!(selected, 1);
    click(&mut harness, Role::MenuItemRadio, "Palette");
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert_eq!(
        harness.state().content.draft().tab().unwrap().icon,
        Icon::Palette
    );
    assert!(harness.state().outputs.is_empty(), "nothing before Done");
    button(&mut harness, "Done");
    let [Output::Workspace(written)] = &harness.state().outputs[..] else {
        panic!("one output: {:?}", harness.state().outputs);
    };
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    let entry = arranged.tabs.iter().find(|entry| entry.id == tab.id);
    assert_eq!(entry.and_then(|e| e.icon.as_deref()), Some("palette"));
}

/// Escape closes the picker alone, the icon as it was, and the window only on the next one.
#[test]
fn escape_closes_the_picker_and_not_the_window() {
    use egui::accesskit::Role;
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    let icon = harness.state().content.draft().tab().expect("a tab").icon;
    open_icons(&mut harness);
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none(), "closed");
    assert_eq!(harness.state().closes, 0, "the window stays");
    assert_eq!(harness.state().content.draft().tab().unwrap().icon, icon);
    button(&mut harness, "Done");
    assert!(harness.state().outputs.is_empty(), "nothing changed");
}

/// The name asked for in the Workspace choice's place, with the reason a name typed is
/// refused under it.
#[test]
fn the_name_asked_for_is_photographed() {
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    options(&mut harness, "Duplicate Workspace…");
    let active = harness.state_mut().content.naming.as_mut().expect("asked");
    active.text = "Essentials".to_owned();
    harness.run();
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.fit_contents();
    harness.snapshot("customise-workspace-naming");
}

fn click(harness: &mut Harness<'static, Bench>, role: egui::accesskit::Role, name: &str) {
    harness.get_by_role_and_label(role, name).click();
    harness.run();
}

fn button(harness: &mut Harness<'static, Bench>, name: &str) {
    click(harness, egui::accesskit::Role::Button, name);
}

/// Done sends the draft as it stands and closes; Cancel closes and sends nothing.
#[test]
fn done_sends_the_arrangement_and_cancel_drops_it() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "+ Add Tab");
    assert!(harness.state().outputs.is_empty(), "nothing before Done");
    button(&mut harness, "Done");
    let bench = harness.state();
    assert_eq!(bench.closes, 1);
    let [Output::Workspace(written)] = &bench.outputs[..] else {
        panic!("one output: {:?}", bench.outputs);
    };
    assert_eq!(written.workspace, "complete");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.tabs.len(), 8);

    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "+ Add Tab");
    button(&mut harness, "Cancel");
    assert_eq!(harness.state().closes, 1);
    assert!(harness.state().outputs.is_empty());
}

/// Done with nothing changed sends nothing, and closes.
#[test]
fn done_with_nothing_changed_sends_nothing() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "Done");
    assert_eq!(harness.state().closes, 1);
    assert!(harness.state().outputs.is_empty());
}

/// Return that no control takes presses Done, the default button, as its click does.
#[test]
fn return_presses_done_where_no_control_takes_it() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "+ Add Tab");
    assert_eq!(harness.state().closes, 0);
    harness.key_press(Key::Enter);
    harness.run();
    let bench = harness.state();
    assert_eq!(bench.closes, 1);
    let [Output::Workspace(written)] = &bench.outputs[..] else {
        panic!("one output: {:?}", bench.outputs);
    };
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.tabs.len(), 8);
}

/// Return is a focused control's own: a button presses itself, a list's row and a choice
/// act on it, and a name field asks its name, none of them pressing Done too.
#[test]
fn return_does_nothing_more_while_a_control_has_the_focus() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    // A button: Add Tab adds a tab, and Done is not pressed.
    harness
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().closes, 0);
    assert_eq!(harness.state().content.draft().tabs().len(), 8);
    // A list's row.
    harness
        .get_by_role_and_label(Role::ListItem, "Geometry")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().closes, 0);
    // A choice opens its list.
    harness
        .get_by_role_and_label(Role::ComboBox, "Icon")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness.query_by_role(Role::Menu).is_some(),
        "the list opens"
    );
    assert_eq!(harness.state().closes, 0);
    // With the grid open, Return is the grid's: it chooses, and Done is not pressed.
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness.query_by_role(Role::Menu).is_none(),
        "the grid chose"
    );
    assert_eq!(harness.state().closes, 0);
    assert!(harness.state().outputs.is_empty());
    // The name field's Return asks the name, and the window stays.
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    options(&mut harness, "New Workspace…");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().closes, 0);
    assert!(matches!(
        &harness.state().outputs[..],
        [Output::WorkspaceOp { .. }]
    ));
}

/// Done is disabled while a name is asked of the app, and Return then does nothing.
#[test]
fn a_disabled_done_ignores_return() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    options(&mut harness, "New Workspace…");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().outputs.len(), 1);
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().closes, 0);
    assert_eq!(harness.state().outputs.len(), 1);
}

/// Choosing a tab shows its tools; a tool's pin pins it, its remove takes it out, and the
/// tool added from Add Tool joins it.
#[test]
fn a_tab_s_tools_are_pinned_removed_and_added() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, egui::accesskit::Role::ListItem, "Geometry");
    let tab = |harness: &Harness<'static, Bench>| {
        let draft = harness.state().content.draft();
        draft.tab().expect("a tab").clone()
    };
    assert_eq!(tab(&harness).id, "geometry");
    let pins = harness.get_all_by_label("Pin Tool").count();
    assert_eq!(pins, tab(&harness).order.len());
    harness
        .get_all_by_label("Pin Tool")
        .nth(1)
        .expect("a pin")
        .click();
    harness.run();
    assert_eq!(tab(&harness).pinned.len(), 2, "Scopes and the second tool");
    let before = tab(&harness).tools().count();
    harness
        .get_all_by_label("Remove from this tab")
        .next()
        .expect("a remove")
        .click();
    harness.run();
    assert_eq!(tab(&harness).tools().count(), before - 1);
    button(&mut harness, "Add Tool");
    assert_eq!(tab(&harness).tools().count(), before);
}

/// Add Tool puts the tool the choice shows at the end of the tab's scrolling list, after
/// every tool there, whatever its place in the pipeline, and its row stands last.
#[test]
fn add_tool_puts_the_tool_at_the_end_of_the_list() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, Role::ListItem, "Photos");
    for _ in 0..3 {
        let draft = harness.state().content.draft();
        let Chosen::Tab(at) = draft.chosen() else {
            panic!("a tab");
        };
        let (tool, _) = draft.workspace().addable(at, None).expect("addable")[0];
        let before = tools(&harness);
        button(&mut harness, "Add Tool");
        let after = tools(&harness);
        assert_eq!(after.last(), Some(&tool), "{after:?}");
        assert_eq!(
            after[..before.len()],
            before[..],
            "the others stay in place"
        );
    }
    // After Export, which the Photos tab holds, and its row is the last.
    let after = tools(&harness);
    let at = |id: &str| after.iter().position(|tool| *tool == id).expect("a tool");
    assert!(at(EXPORT) < after.len() - 3, "{after:?}");
    let words = translator(&harness.ctx);
    let last = tool_title(&words, after.last().expect("a tool"));
    let rows: Vec<f32> = harness
        .get_all_by_role(Role::ListItem)
        .filter(|node| node.rect().left() > LEFT + 40.0)
        .map(|node| node.rect().top())
        .collect();
    let row = harness
        .get_all_by_role_and_label(Role::ListItem, &last)
        .last();
    let top = row.expect("the last row").rect().top();
    assert_eq!(top, rows.iter().copied().fold(f32::MIN, f32::max));
}

/// Export stays in every workspace: its remove button is drawn disabled.
#[test]
fn export_cannot_be_removed() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, egui::accesskit::Role::ListItem, "Photos");
    let removes: Vec<_> = harness.get_all_by_label("Remove from this tab").collect();
    let disabled = removes
        .iter()
        .filter(|node| node.accesskit_node().is_disabled())
        .count();
    assert_eq!(disabled, 1);
}

/// Restore Defaults is disabled while the workspace is as built, and puts the tabs back.
#[test]
fn restore_defaults_is_for_a_changed_workspace() {
    use egui_kittest::kittest::NodeT as _;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let restore = harness.get_by_label("Restore Defaults");
    assert!(restore.accesskit_node().is_disabled());
    button(&mut harness, "+ Add Tab");
    assert_eq!(harness.state().content.draft().tabs().len(), 8);
    button(&mut harness, "Restore Defaults");
    assert_eq!(harness.state().content.draft().tabs().len(), 7);
}

/// The Hidden tab lists the tools in no tab, their names alone in the draft's order: no
/// button on a row, nor Add Tool, in its column.
#[test]
fn the_hidden_tab_lists_the_names_of_the_hidden_tools_alone() {
    use egui::accesskit::Role;
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    click(&mut harness, Role::ListItem, "Hidden");
    let hidden = harness.state().content.draft().hidden().to_vec();
    assert!(hidden.len() > 1);
    let words = translator(&harness.ctx);
    let names: Vec<String> = hidden.iter().map(|tool| tool_title(&words, tool)).collect();
    // The right column's rows, in the order they stand.
    let mut rows: Vec<(f32, String)> = harness
        .get_all_by_role(Role::ListItem)
        .filter(|node| node.rect().left() > LEFT + 40.0)
        .map(|node| {
            (
                node.rect().top(),
                node.accesskit_node().label().unwrap_or_default(),
            )
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let shown: Vec<&str> = rows.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(shown, names.iter().map(String::as_str).collect::<Vec<_>>());
    let footer = harness.get_by_label("Restore Defaults").rect().top();
    let buttons = harness
        .get_all_by_role(Role::Button)
        .filter(|node| node.rect().left() > LEFT + 40.0)
        .filter(|node| (40.0..footer).contains(&node.rect().top()))
        .count();
    assert_eq!(buttons, 0, "no button in the list's column");
    assert!(harness.query_by_label("Add Tool").is_none());
    assert_eq!(
        harness.state().content.draft().hidden(),
        hidden,
        "nothing changed"
    );
}

/// The Hidden tab, in the dark theme.
#[test]
fn the_hidden_tab_is_photographed() {
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    click(&mut harness, egui::accesskit::Role::ListItem, "Hidden");
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.fit_contents();
    harness.snapshot("customise-workspace-hidden");
}

/// Escape closes the window and writes nothing, the edits made dropped.
#[test]
fn escape_writes_nothing() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "+ Add Tab");
    assert_eq!(harness.state().content.draft().tabs().len(), 8);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().closes, 1);
    assert!(harness.state().outputs.is_empty());
}

/// Another workspace chosen in the Workspace choice drops the edits not yet done, and Done
/// after it writes nothing.
#[test]
fn another_workspace_chosen_drops_the_edits() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    button(&mut harness, "+ Add Tab");
    assert_eq!(harness.state().content.draft().tabs().len(), 8);
    harness
        .get_by_role_and_label(Role::ComboBox, "Workspace")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Essentials (built in)");
    item.click();
    harness.run();
    let draft = harness.state().content.draft();
    assert_eq!(draft.workspace().id, "essentials");
    assert_eq!(draft.written(), None);
    button(&mut harness, "Done");
    assert!(harness.state().outputs.is_empty());
}

/// Tabs added through the window stop at twelve, Add Tab then drawn disabled.
#[test]
fn add_tab_is_disabled_at_twelve_tabs() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    for _ in 7..12 {
        assert!(
            !harness
                .get_by_label("+ Add Tab")
                .accesskit_node()
                .is_disabled()
        );
        button(&mut harness, "+ Add Tab");
    }
    assert_eq!(harness.state().content.draft().tabs().len(), 12);
    assert!(
        harness
            .get_by_label("+ Add Tab")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("+ Add Tab").click();
    harness.run();
    assert_eq!(harness.state().content.draft().tabs().len(), 12);
}

/// Where Add Tab and Add Tool stand: Add Tab right under the Hidden tab's row, the panels'
/// rows still at the foot of the column, and Add Tool right under the tab's last tool row.
#[test]
fn the_add_buttons_follow_their_lists() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let rect = |harness: &Harness<'static, Bench>, role, name: &str| {
        harness.get_by_role_and_label(role, name).rect()
    };
    let gap = Theme::builtin(Builtin::Dark).spacing.s;
    let hidden = rect(&harness, Role::ListItem, "Hidden");
    let add_tab = rect(&harness, Role::Button, "+ Add Tab");
    assert_eq!(add_tab.top() - hidden.bottom(), gap, "right under Hidden");
    let panels = rect(&harness, Role::RadioGroup, "Tools panel");
    assert!(
        panels.top() - add_tab.bottom() > 100.0,
        "the panels stay at the foot"
    );
    click(&mut harness, Role::ListItem, "Geometry");
    let last = |harness: &Harness<'static, Bench>| {
        let removes = harness.get_all_by_label("Remove from this tab");
        removes.last().expect("a tool").rect().bottom()
    };
    let add_tool = rect(&harness, Role::Button, "Add Tool");
    assert!(
        add_tool.top() - last(&harness) < 2.0 * gap,
        "right under the last tool"
    );
    let at = add_tool.top();
    // A list too long for the column scrolls, and the button follows its visible end: it
    // stands lower with each tool, then no lower than the column's foot.
    let mut tops = vec![at];
    for _ in 0..24 {
        button(&mut harness, "Add Tool");
        tops.push(rect(&harness, Role::Button, "Add Tool").top());
    }
    assert!(tops[1] > tops[0], "lower with a tool");
    let foot = *tops.last().expect("tops");
    assert_eq!(foot, tops[tops.len() - 2], "stops at the column's foot");
    let footer = rect(&harness, Role::Button, "Restore Defaults").top();
    assert!(foot + 24.0 < footer, "above the footer");
    // The columns end together, so the window's height stays what Settings' is.
    let browser = rect(&harness, Role::RadioGroup, "Browser").bottom();
    let add_tool = rect(&harness, Role::Button, "Add Tool").bottom();
    assert!((browser - add_tool).abs() < 0.5, "{browser} {add_tool}");
    // Add Tab follows the tab list as Add Tool does: right under Hidden while the tabs fit,
    // then, at twelve, where the Main controls first row leaves the list a few points short,
    // at its visible end, the list scrolling and the panels still below it.
    for _ in 7..11 {
        button(&mut harness, "+ Add Tab");
    }
    let hidden = rect(&harness, Role::ListItem, "Hidden");
    let fitted = rect(&harness, Role::Button, "+ Add Tab");
    assert_eq!(
        fitted.top() - hidden.bottom(),
        gap,
        "right under Hidden at eleven"
    );
    button(&mut harness, "+ Add Tab");
    let add_tab = rect(&harness, Role::Button, "+ Add Tab");
    let lower = add_tab.top() - fitted.top();
    assert!(lower > 0.0, "lower with a tab");
    assert!(
        lower < hidden.height(),
        "at the list's visible end: {lower}"
    );
    let panels = rect(&harness, Role::RadioGroup, "Tools panel");
    assert!(add_tab.bottom() < panels.top(), "{add_tab:?} {panels:?}");
}

/// A tab with more tools than the column holds, in the dark theme: its list scrolls and
/// Add Tool stands right after the list's visible end.
#[test]
fn a_long_list_is_photographed() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, egui::accesskit::Role::ListItem, "Geometry");
    for _ in 0..24 {
        button(&mut harness, "Add Tool");
    }
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.fit_contents();
    harness.snapshot("customise-workspace-long-list");
}

/// The tools of the tab chosen, pinned then the rest.
fn tools(harness: &Harness<'static, Bench>) -> Vec<&'static str> {
    let draft = harness.state().content.draft();
    draft.tab().expect("a tab").tools().collect()
}

/// A row dragged by its grip two rows down stands two places lower; let go on its own place
/// it stays; and Alt+↑ on the focused row moves it one.
#[test]
fn a_tool_is_moved_by_its_grip_or_by_alt_and_an_arrow() {
    use egui::{Event, Modifiers, PointerButton};
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, egui::accesskit::Role::ListItem, "Geometry");
    let before = tools(&harness);
    let first = before[1];
    let rect_of = |harness: &Harness<'static, Bench>, tool| {
        let name = tool_title(&translator(&harness.ctx), tool);
        let role = egui::accesskit::Role::ListItem;
        harness.get_by_role_and_label(role, &name).rect()
    };
    let (scopes, next) = (rect_of(&harness, before[0]), rect_of(&harness, first));
    let high = next.top() - scopes.top();
    let grip = egui::pos2(next.left() + 8.0, next.center().y);
    let to = grip + egui::vec2(0.0, 2.0 * high);
    harness.hover_at(grip);
    harness.run();
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.event(press(grip, true));
    harness.run();
    for step in 1..=4 {
        harness.event(Event::PointerMoved(
            grip + (to - grip) * (step as f32 / 4.0),
        ));
        harness.run();
    }
    harness.event(press(to, false));
    harness.run();
    let after = tools(&harness);
    assert_eq!(
        after.iter().position(|t| *t == first),
        Some(3),
        "{before:?} -> {after:?}"
    );

    // Alt+Up on the row focused.
    let name = tool_title(&translator(&harness.ctx), first);
    harness
        .get_by_role_and_label(egui::accesskit::Role::ListItem, &name)
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run();
    let again = tools(&harness);
    assert_eq!(again.iter().position(|t| *t == first), Some(2));
}

/// The tab rows' tops, in order.
fn tab_tops(harness: &Harness<'static, Bench>) -> Vec<f32> {
    let role = egui::accesskit::Role::ListItem;
    let ctx = harness.ctx.clone();
    let tabs = harness.state().content.draft().tabs().to_vec();
    let top = |tab: &Tab| {
        let name = tab_name(&ctx, tab);
        harness.get_by_role_and_label(role, &name).rect().top()
    };
    tabs.iter().map(top).collect()
}

/// The pointer's press on the first tab's grip, and a move `down` points below it.
fn grab_first_tab(harness: &mut Harness<'static, Bench>, down: f32) -> (egui::Pos2, egui::Pos2) {
    use egui::{Event, Modifiers, PointerButton};
    let role = egui::accesskit::Role::ListItem;
    let ctx = harness.ctx.clone();
    let first = harness.state().content.draft().tabs()[0].clone();
    let rect = harness
        .get_by_role_and_label(role, &tab_name(&ctx, &first))
        .rect();
    let grip = egui::pos2(rect.left() + 8.0, rect.center().y);
    let to = grip + vec2(0.0, down);
    harness.hover_at(grip);
    harness.run();
    harness.event(Event::PointerButton {
        pos: grip,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    for step in 1..=4 {
        harness.event(Event::PointerMoved(
            grip + (to - grip) * (step as f32 / 4.0),
        ));
        harness.run();
    }
    (grip, to)
}

fn release(harness: &mut Harness<'static, Bench>, at: egui::Pos2) {
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// A tab dragged by its grip two pitches down, the gap between rows counted, stands two
/// places lower.
#[test]
fn a_tab_is_moved_by_its_grip() {
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    let tops = tab_tops(&harness);
    let pitch = tops[1] - tops[0];
    let first = harness.state().content.draft().tabs()[0].id.clone();
    let (_, to) = grab_first_tab(&mut harness, 2.0 * pitch);
    release(&mut harness, to);
    let tabs = harness.state().content.draft().tabs();
    assert_eq!(tabs[2].id, first);
}

/// Esc in the middle of a drag cancels the drag and not the window; the next Esc closes it.
#[test]
fn escape_cancels_a_drag_and_only_then_the_window() {
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    let tops = tab_tops(&harness);
    let before: Vec<String> = harness
        .state()
        .content
        .draft()
        .tabs()
        .iter()
        .map(|tab| tab.id.clone())
        .collect();
    let (_, to) = grab_first_tab(&mut harness, 2.0 * (tops[1] - tops[0]));
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().closes, 0, "the Esc was the drag's");
    release(&mut harness, to);
    let now: Vec<String> = harness
        .state()
        .content
        .draft()
        .tabs()
        .iter()
        .map(|tab| tab.id.clone())
        .collect();
    assert_eq!(now, before, "the drag was cancelled");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().closes, 1);
}

/// Restore Defaults puts the tab chosen back as the workspace has it, and the Name field
/// shows its name again, not what was typed.
#[test]
fn the_name_field_follows_restore_defaults() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let ctx = harness.ctx.clone();
    let shown = tab_name(&ctx, harness.state().content.draft().tab().expect("a tab"));
    harness
        .state_mut()
        .content
        .take(Edit::Rename("Mine".to_owned()), &ctx);
    harness.run();
    assert_eq!(harness.state().content.name, "Mine");
    button(&mut harness, "Restore Defaults");
    assert_eq!(harness.state().content.name, shown);
}

/// The radio button `name` of the row `group`, "Tools panel" or "Browser", the rows being
/// in that order and both having a Left and a Right.
fn segment<'h>(
    harness: &'h Harness<'static, Bench>,
    group: &str,
    name: &'h str,
) -> egui_kittest::Node<'h> {
    let role = egui::accesskit::Role::RadioButton;
    let nth = usize::from(group == "Browser" && name != "Bottom");
    let found = harness.get_all_by_role_and_label(role, name).nth(nth);
    found.unwrap_or_else(|| panic!("no {name} in {group}"))
}

/// The two rows at the foot of the left column choose where the workspace puts the Tools
/// panel and the Browser, each by an icon whose name is its tooltip and accessible name; the
/// chosen one is checked, and Done sends the choice, Cancel drops it.
#[test]
fn the_panels_rows_choose_the_positions_and_done_sends_them() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let toggled = |harness: &Harness<'static, Bench>, group: &str, name: &str| {
        segment(harness, group, name).accesskit_node().toggled()
    };
    let (on, off) = (
        Some(egui::accesskit::Toggled::True),
        Some(egui::accesskit::Toggled::False),
    );
    assert_eq!(toggled(&harness, "Tools panel", "Right"), on);
    assert_eq!(toggled(&harness, "Browser", "Left"), on);
    segment(&harness, "Tools panel", "Left").click();
    harness.run();
    segment(&harness, "Browser", "Bottom").click();
    harness.run();
    assert_eq!(toggled(&harness, "Tools panel", "Left"), on);
    assert_eq!(toggled(&harness, "Tools panel", "Right"), off);
    assert_eq!(toggled(&harness, "Browser", "Bottom"), on);
    assert!(harness.state().outputs.is_empty(), "nothing before Done");
    let kept = harness.state().content.draft().positions();
    assert_eq!(
        (kept.tools_panel, kept.browser),
        (ToolsPanelPosition::Left, BrowserPosition::Bottom)
    );
    button(&mut harness, "Done");
    let [Output::Workspace(written)] = &harness.state().outputs[..] else {
        panic!("one output");
    };
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.panels.browser, Some(BrowserPosition::Bottom));
    assert_eq!(arranged.panels.tools_panel, Some(ToolsPanelPosition::Left));
    // Cancel drops them.
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    segment(&harness, "Browser", "Right").click();
    harness.run();
    button(&mut harness, "Cancel");
    assert!(harness.state().outputs.is_empty());
}

/// A position `--conf` sets for this run is drawn disabled, saying why in its tooltip, and
/// takes no choice.
#[test]
fn a_position_set_by_conf_is_disabled_in_its_row() {
    let mut harness = window_given(
        "complete",
        Builtin::Dark,
        Locale::EnGb,
        (Some(ToolsPanelPosition::Left), None),
    );
    let node = segment(&harness, "Tools panel", "Left");
    assert!(node.accesskit_node().is_disabled());
    node.click();
    harness.run();
    let draft = harness.state().content.draft();
    assert_eq!(draft.positions().tools_panel, ToolsPanelPosition::Right);
    // It shows the position the run uses, not the draft's.
    let node = segment(&harness, "Tools panel", "Left");
    assert_eq!(
        node.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // The other row stays live.
    let node = segment(&harness, "Browser", "Right");
    assert!(!node.accesskit_node().is_disabled());
}

/// Each item of the two switches is 32 by 26 points, whatever the row's width or the
/// language: the Tools panel's two and the Browser's three are the same size each, the
/// switches end at the same edge, and the label stays at the start.
#[test]
fn the_panels_switches_have_items_of_a_fixed_size() {
    for locale in [Locale::EnGb, Locale::Uk] {
        let harness = window_of("complete", Builtin::Dark, locale);
        let radio = egui::accesskit::Role::RadioGroup;
        let groups = ["Tools panel", "Browser"];
        let names = match locale {
            Locale::Uk => ["Панель інструментів", "Оглядач"],
            _ => groups,
        };
        let rects: Vec<egui::Rect> = names
            .iter()
            .map(|name| harness.get_by_role_and_label(radio, name).rect())
            .collect();
        assert_eq!(rects[0].right(), rects[1].right(), "end together");
        for (rect, count) in rects.iter().zip([2.0, 3.0]) {
            assert_eq!(rect.width(), count * 32.0 + (count + 1.0) * 2.0);
            assert_eq!(rect.height(), 26.0 + 4.0);
        }
        // The options' names are English's; the other language has the same sizes.
        let items = [("Tools panel", "Left"), ("Browser", "Bottom")];
        for (group, name) in items.into_iter().filter(|_| locale == Locale::EnGb) {
            let item = segment(&harness, group, name).rect();
            assert_eq!(item.size(), vec2(32.0, 26.0), "{group} {name}");
        }
        let label = harness
            .get_all_by_role_and_label(egui::accesskit::Role::Label, names[1])
            .next()
            .expect("the Browser's label");
        assert!(
            label.rect().right() <= rects[1].left(),
            "label before switch"
        );
    }
}

/// The rows' labels are as wide as their words, in each language, so none is cut.
#[test]
fn the_panels_rows_labels_are_never_cut() {
    let cases = [
        (Locale::EnGb, ["Tools panel", "Browser"]),
        (Locale::Uk, ["Панель інструментів", "Оглядач"]),
        (Locale::Pl, ["Panel narzędzi", "Przeglądarka"]),
    ];
    for (locale, labels) in cases {
        let harness = window_of("complete", Builtin::Dark, locale);
        let body = Theme::builtin(Builtin::Dark).text.body;
        for label in labels {
            let role = egui::accesskit::Role::Label;
            let node = harness.get_all_by_role_and_label(role, label).next();
            let node = node.unwrap_or_else(|| panic!("no label {label}"));
            let font = egui::FontId::proportional(body);
            let natural = harness.ctx.fonts_mut(|fonts| {
                let color = egui::Color32::PLACEHOLDER;
                fonts.layout_no_wrap(label.to_owned(), font, color).size().x
            });
            let shown = node.rect().width();
            assert!(shown + 0.5 >= natural, "{label}: {shown} of {natural}");
        }
    }
}

/// Opens the ⋯ and chooses its item `name`.
fn options(harness: &mut Harness<'static, Bench>, name: &str) {
    use egui::accesskit::Role;
    click(harness, Role::Button, "Workspace options");
    click(harness, Role::MenuItem, name);
}

/// The ⋯'s menu has New, Duplicate, Rename and Delete, a line, then Import and Export, all
/// enabled for a person's own workspace; Rename and Delete are disabled for a built-in one.
#[test]
fn the_options_menu_lists_its_items_and_disables_what_cannot_run() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    click(&mut harness, Role::Button, "Workspace options");
    let disabled = |harness: &Harness<'static, Bench>, name: &str| {
        harness
            .get_by_role_and_label(Role::MenuItem, name)
            .accesskit_node()
            .is_disabled()
    };
    assert!(!disabled(&harness, "New Workspace…"));
    assert!(!disabled(&harness, "Duplicate Workspace…"));
    assert!(disabled(&harness, "Rename…"));
    assert!(disabled(&harness, "Delete…"));
    assert!(!disabled(&harness, "Import Workspace…"));
    assert!(!disabled(&harness, "Export Workspace…"));
    harness.key_press(Key::Escape);
    harness.run();
    let mut harness = window_among(with_own(), "wedding");
    click(&mut harness, Role::Button, "Workspace options");
    assert!(!disabled(&harness, "Rename…"));
    assert!(!disabled(&harness, "Delete…"));
    assert!(!disabled(&harness, "Import Workspace…"));
    assert!(!disabled(&harness, "Export Workspace…"));
}

/// The operation the app was asked for by the last Return, handed back as done.
fn done(harness: &mut Harness<'static, Bench>) -> Op {
    let (ticket, op) = match harness.state().outputs.last() {
        Some(Output::WorkspaceOp { ticket, op }) => (*ticket, op.clone()),
        other => panic!("a workspace operation asked: {other:?}"),
    };
    let handed = Handed::Workspace {
        ticket,
        op: op.clone(),
    };
    harness.state_mut().content.hand(handed);
    harness.run();
    op
}

/// New Workspace… asks for a name in the Workspace choice's place, offering "New
/// workspace"; Return asks the app, the field staying and the window unchanged until the
/// app says the file is done, then it shows the workspace.
#[test]
fn new_asks_for_a_name_and_shows_the_workspace() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    options(&mut harness, "New Workspace…");
    let naming = harness.state().content.naming.as_ref().expect("asked");
    assert_eq!(naming.text, "New workspace");
    harness.key_press(Key::Enter);
    harness.run();
    let bench = harness.state();
    assert!(
        bench
            .content
            .naming
            .as_ref()
            .is_some_and(|n| n.pending.is_some())
    );
    assert_eq!(bench.content.draft().workspace().id, "complete");
    let [
        Output::WorkspaceOp {
            op: Op::Add { id, layout },
            ..
        },
    ] = &bench.outputs[..]
    else {
        panic!("one output: {:?}", bench.outputs);
    };
    assert_eq!(id, "new-workspace");
    assert_eq!(layout.name.as_deref(), Some("New workspace"));
    assert_eq!(bench.closes, 0);
    // A second Return while it is asked asks nothing more.
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().outputs.len(), 1);
    done(&mut harness);
    let bench = harness.state();
    assert!(bench.content.naming.is_none());
    let draft = bench.content.draft();
    assert_eq!(draft.workspace().id, "new-workspace");
    let tabs: Vec<_> = draft.tabs().iter().map(|tab| tab.id.as_str()).collect();
    assert_eq!(tabs, ["photos", "tab-1"]);
    // Done after it writes nothing: the window shows the new workspace as it was made.
    button(&mut harness, "Done");
    assert_eq!(harness.state().outputs.len(), 1);
}

/// A name another workspace has, or none, is refused with its reason and keeps the field;
/// Escape cancels the question and not the window.
#[test]
fn a_name_taken_is_refused_and_escape_cancels_only_the_name() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    options(&mut harness, "New Workspace…");
    for (typed, why) in [
        ("Essentials", "Another workspace has this name"),
        ("  ", "Name the workspace"),
    ] {
        let active = harness.state_mut().content.naming.as_mut().expect("asked");
        active.text = typed.to_owned();
        harness.run();
        assert!(harness.query_by_label(why).is_some(), "{why}");
        harness.key_press(Key::Enter);
        harness.run();
        assert!(
            harness.state().content.naming.is_some(),
            "kept for {typed:?}"
        );
        assert!(harness.state().outputs.is_empty());
    }
    harness.key_press(Key::Escape);
    harness.run();
    let bench = harness.state();
    assert!(bench.content.naming.is_none());
    assert_eq!(bench.closes, 0, "the Esc was the name's");
    assert!(bench.outputs.is_empty());
    assert_eq!(bench.content.draft().workspace().id, "complete");
}

/// Duplicate Workspace… offers "<name> copy", then "<name> copy 2", and copies the workspace
/// as the window arranges it, edits not yet done included, shown at once.
#[test]
fn duplicate_copies_the_draft_under_a_name_never_taken() {
    let mut harness = window_among(with_own(), "wedding");
    button(&mut harness, "+ Add Tab");
    options(&mut harness, "Duplicate Workspace…");
    let naming = harness.state().content.naming.as_ref().expect("asked");
    assert_eq!(naming.text, "Wedding copy 2");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().content.draft().workspace().id, "wedding");
    done(&mut harness);
    let bench = harness.state();
    let draft = bench.content.draft();
    assert_eq!(draft.workspace().id, "wedding-copy-2");
    assert_eq!(
        draft.tabs().len(),
        3,
        "the tab added and not done is copied"
    );
    let [
        Output::WorkspaceOp {
            op: Op::Add { layout, .. },
            ..
        },
    ] = &bench.outputs[..]
    else {
        panic!("one output: {:?}", bench.outputs);
    };
    assert_eq!(layout.tabs.len(), 3);
    assert_eq!(layout.name.as_deref(), Some("Wedding copy 2"));
    // The workspace it was made from is untouched.
    let listed = draft.listed().iter();
    let original = listed.clone().find(|w| w.id == "wedding").expect("listed");
    assert_eq!(original.layout.tabs.len(), 2);
}

/// Rename… of the person's own workspace asks with its name, keeps the edits not yet done
/// under the new id, and Done then writes the arrangement under it.
#[test]
fn rename_moves_the_workspace_and_keeps_the_edits() {
    let mut harness = window_among(with_own(), "wedding");
    button(&mut harness, "+ Add Tab");
    options(&mut harness, "Rename…");
    let active = harness.state_mut().content.naming.as_mut().expect("asked");
    assert_eq!(active.text, "Wedding");
    active.text = "Vows".to_owned();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().content.draft().workspace().id, "wedding");
    done(&mut harness);
    let draft = harness.state().content.draft();
    assert_eq!(draft.workspace().id, "vows");
    assert_eq!(draft.tabs().len(), 3, "the edit is kept");
    let ids: Vec<_> = draft.listed().iter().map(|l| l.id.as_str()).collect();
    assert!(ids.contains(&"vows") && !ids.contains(&"wedding"));
    button(&mut harness, "Done");
    let outputs = &harness.state().outputs;
    let [
        Output::WorkspaceOp {
            op: Op::Rename { from, to, name },
            ..
        },
        Output::Workspace(written),
    ] = &outputs[..]
    else {
        panic!("a rename, then Done: {outputs:?}");
    };
    assert_eq!(
        (from.as_str(), to.as_str(), name.as_str()),
        ("wedding", "vows", "Vows")
    );
    assert_eq!(written.workspace, "vows");
}

/// A file the app could not make or move changes nothing in the window: the name field
/// stays open under the name with the reason, a new name typed clears it, and the next Return
/// asks again.
#[test]
fn a_file_not_done_keeps_the_name_field_and_says_why() {
    let mut harness = window_among(with_own(), "wedding");
    for (item, text) in [
        ("New Workspace…", "Brides"),
        ("Duplicate Workspace…", "Wedding copy 2"),
        ("Rename…", "Vows"),
    ] {
        options(&mut harness, item);
        harness.state_mut().content.naming.as_mut().unwrap().text = text.to_owned();
        harness.key_press(Key::Enter);
        harness.run();
        let Some(Output::WorkspaceOp { ticket, op }) = harness.state().outputs.last().cloned()
        else {
            panic!("asked");
        };
        let why = "Permission denied".to_owned();
        let not_done = Handed::WorkspaceNotDone { ticket, op, why };
        harness.state_mut().content.hand(not_done);
        harness.run();
        let bench = harness.state();
        let active = bench.content.naming.as_ref().expect("the field stays");
        assert!(active.pending.is_none(), "{item}");
        assert_eq!(bench.content.draft().workspace().id, "wedding", "{item}");
        let said = "The workspace’s file could not be changed: Permission denied";
        assert!(harness.query_by_label(said).is_some(), "{item}");
        // Asked again: Return sends it once more.
        let asked = harness.state().outputs.len();
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(harness.state().outputs.len(), asked + 1, "{item}");
        // Cancel waits while the name is asked for, and closes the field once answered.
        harness.key_press(Key::Escape);
        harness.run();
        assert!(harness.state().content.naming.is_some(), "{item}");
        let Some(Output::WorkspaceOp { ticket, op }) = harness.state().outputs.last().cloned()
        else {
            panic!("asked again");
        };
        let why = "Permission denied".to_owned();
        harness
            .state_mut()
            .content
            .hand(Handed::WorkspaceNotDone { ticket, op, why });
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
        assert!(harness.state().content.naming.is_none());
    }
}

/// A deletion whose file could not be removed changes nothing in the window, a warning
/// button beside the Workspace choice saying why.
#[test]
fn a_deletion_not_done_leaves_the_workspace_and_says_why() {
    let mut harness = window_among(with_own(), "wedding");
    let op = Op::Delete {
        id: "wedding".to_owned(),
    };
    let why = "Permission denied".to_owned();
    let ticket = Ticket::next();
    harness
        .state_mut()
        .content
        .hand(Handed::WorkspaceNotDone { ticket, op, why });
    harness.run();
    let bench = harness.state();
    assert_eq!(bench.content.draft().workspace().id, "wedding");
    assert_eq!(
        bench.content.not_deleted.as_deref(),
        Some("Permission denied")
    );
}

/// A name that is the workspace's own is no rename.
#[test]
fn renaming_to_the_same_name_does_nothing() {
    let mut harness = window_among(with_own(), "wedding");
    options(&mut harness, "Rename…");
    harness.key_press(Key::Enter);
    harness.run();
    let bench = harness.state();
    assert!(bench.content.naming.is_none());
    assert!(bench.outputs.is_empty());
}

/// Delete… asks the app to ask first, changing nothing here; once the app has deleted it,
/// the window shows the first built-in workspace.
#[test]
fn delete_asks_the_app_and_shows_the_first_built_in_once_done() {
    let mut harness = window_among(with_own(), "wedding");
    options(&mut harness, "Delete…");
    let bench = harness.state();
    let [Output::DeleteWorkspace { id, name }] = &bench.outputs[..] else {
        panic!("one output: {:?}", bench.outputs);
    };
    assert_eq!((id.as_str(), name.as_str()), ("wedding", "Wedding"));
    assert_eq!(bench.content.draft().workspace().id, "wedding");
    let done = Op::Delete { id: id.clone() };
    harness.state_mut().content.hand(deleted(done));
    harness.run();
    let draft = harness.state().content.draft();
    assert_eq!(draft.workspace().id, "complete");
    assert!(draft.listed().iter().all(|w| w.id != "wedding"));
}

/// A deletion done while a rename's name is still being typed closes the field, so Return
/// cannot rename the built-in workspace shown after it.
#[test]
fn a_deletion_done_closes_a_name_being_typed() {
    let mut harness = window_among(with_own(), "wedding");
    options(&mut harness, "Rename…");
    assert!(harness.state().content.naming.is_some());
    let done = Op::Delete {
        id: "wedding".to_owned(),
    };
    harness.state_mut().content.hand(deleted(done));
    harness.run();
    assert!(harness.state().content.naming.is_none());
}

/// A deletion of another workspace, handed meanwhile, leaves the one arranged.
#[test]
fn another_workspace_deleted_leaves_the_one_arranged() {
    let mut harness = window_among(with_own(), "wedding");
    let done = Op::Delete {
        id: "wedding-copy".to_owned(),
    };
    harness.state_mut().content.hand(deleted(done));
    harness.run();
    assert_eq!(harness.state().content.draft().workspace().id, "wedding");
}

/// A deletion done, as the app hands it, under a ticket of its own: it is the app that asks.
fn deleted(op: Op) -> Handed {
    let ticket = Ticket::next();
    Handed::Workspace { ticket, op }
}

/// An import this window asks for, as its ⋯'s item does: the ticket the app answers with.
fn asked_import(harness: &mut Harness<'static, Bench>) -> Ticket {
    let ticket = Ticket::next();
    harness.state_mut().content.importing.push(ticket);
    ticket
}

/// A workspace file the app imported for the import asked with `ticket`, as the app hands
/// it: the addition of the workspace `name`, whose file named the tools `left_out` that this
/// build lacks.
fn imported(ticket: Ticket, name: &str, left_out: &[&str]) -> Handed {
    let mut layout = Layout::started(name, "New tab", Panels::default());
    layout.name = Some(name.to_owned());
    let op = Op::Add {
        id: crate::workspaces::Workspaces::builtin().unused_id(name, None),
        layout,
    };
    let left_out = left_out.iter().map(|id| (*id).to_owned()).collect();
    Handed::WorkspaceImported {
        ticket,
        op,
        left_out,
    }
}

/// Import Workspace… asks the app for the system's open dialog and changes nothing in the
/// window; its tooltip says what it does.
#[test]
fn import_asks_the_app_for_a_file() {
    use egui::accesskit::Role;
    let mut harness = window_among(with_own(), "wedding");
    click(&mut harness, Role::Button, "Workspace options");
    harness
        .get_by_role_and_label(Role::MenuItem, "Import Workspace…")
        .hover();
    harness.run();
    harness.get_by_label("Add a workspace from a file");
    click(&mut harness, Role::MenuItem, "Import Workspace…");
    let bench = harness.state();
    let [Output::ImportWorkspace { ticket }] = bench.outputs[..] else {
        panic!("one output: {:?}", bench.outputs);
    };
    assert_eq!(bench.content.importing, [ticket]);
    assert_eq!(bench.content.draft().workspace().id, "wedding");
}

/// Export Workspace… hands the app the workspace as the window arranges it now, edits not
/// yet done included, with the file name it offers; a person's own is as it is kept, and its
/// tooltip says it is saved to share or move.
#[test]
fn export_hands_the_app_the_workspace_with_the_edits_not_yet_done() {
    use egui::accesskit::Role;
    let mut harness = window_among(with_own(), "wedding");
    button(&mut harness, "+ Add Tab");
    click(&mut harness, Role::Button, "Workspace options");
    harness
        .get_by_role_and_label(Role::MenuItem, "Export Workspace…")
        .hover();
    harness.run();
    harness
        .get_by_label("Save this workspace to a file, to share it or move it to another computer");
    click(&mut harness, Role::MenuItem, "Export Workspace…");
    let [Output::ExportWorkspace { file, text }] = &harness.state().outputs[..] else {
        panic!("one output: {:?}", harness.state().outputs);
    };
    assert_eq!(file, "Wedding.toml");
    let (layout, warnings) = Layout::parse(text).expect("a workspace");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(layout.name.as_deref(), Some("Wedding"));
    // The tab added and not yet done is in it; the draft is untouched.
    let draft = harness.state().content.draft();
    assert_eq!(layout.tabs.len(), draft.tabs().len());
    assert_eq!(layout.tabs.len(), 3);
}

/// A built-in workspace's export is a copy that names itself with the name the window shows
/// it by, and its tooltip says so.
#[test]
fn a_built_in_workspace_exports_a_copy_that_names_itself() {
    use egui::accesskit::Role;
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    click(&mut harness, Role::Button, "Workspace options");
    let export = harness.get_by_role_and_label(Role::MenuItem, "Export Workspace…");
    export.hover();
    harness.run();
    harness.get_by_label("Save a copy of this workspace to a file, as one of your own");
    click(&mut harness, Role::MenuItem, "Export Workspace…");
    let [Output::ExportWorkspace { file, text }] = &harness.state().outputs[..] else {
        panic!("one output: {:?}", harness.state().outputs);
    };
    assert_eq!(file, "Essentials.toml");
    let layout = Layout::parse(text).expect("a workspace").0;
    assert_eq!(layout.name.as_deref(), Some("Essentials"));
}

/// A workspace imported is shown in the window at once; the tools its file names that this
/// build lacks are named by a warning button beside the Workspace choice, in its tooltip,
/// until the window closes, never as text in the panel.
#[test]
fn an_imported_workspace_is_shown_and_names_the_tools_left_out_in_a_warning_button() {
    use egui::accesskit::Role;
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let ticket = asked_import(&mut harness);
    let none = |harness: &Harness<'static, Bench>| {
        harness
            .query_by_label_contains("tools this version doesn’t have")
            .is_none()
    };
    assert!(none(&harness));
    let handed = imported(ticket, "Street", &["retouch", "chromatic_aberrations"]);
    harness.state_mut().content.hand(handed);
    harness.run();
    assert_eq!(harness.state().content.draft().workspace().id, "street");
    assert!(
        harness.state().outputs.is_empty(),
        "the app has done it already"
    );
    let text = "Street names 2 tools this version doesn’t have, Retouch and Chromatic aberrations: they were left out";
    harness.get_by_role_and_label(Role::Button, text);
    harness.get_by_role_and_label(Role::Status, text);
    // Not as text in the panel: the only label with the words is the button's and its
    // live region.
    harness.event(egui::Event::PointerGone);
    harness.run();
    // Another workspace chosen keeps it until the window closes; a clean import clears it.
    let ticket = asked_import(&mut harness);
    harness
        .state_mut()
        .content
        .hand(imported(ticket, "Plain", &[]));
    harness.run();
    assert!(none(&harness));
}

/// The names join as the language does, one tool or three.
#[test]
fn the_warning_names_one_tool_alone_and_three_with_an_and() {
    let mut harness = window_of("complete", Builtin::Dark, Locale::EnGb);
    let ticket = asked_import(&mut harness);
    harness
        .state_mut()
        .content
        .hand(imported(ticket, "One", &["retouch"]));
    harness.run();
    let words = apertrust_ui::translator(&harness.ctx);
    let text = harness
        .state()
        .content
        .left_out_text(&words)
        .expect("a warning");
    assert_eq!(
        text,
        "One names 1 tool this version doesn’t have, Retouch: it was left out"
    );
    let ticket = asked_import(&mut harness);
    let handed = imported(ticket, "Three", &["a_b", "c", "d-e"]);
    harness.state_mut().content.hand(handed);
    let text = harness
        .state()
        .content
        .left_out_text(&words)
        .expect("a warning");
    assert_eq!(
        text,
        "Three names 3 tools this version doesn’t have, A b, C and D e: they were left out"
    );
}

/// The window with the warning button, in both themes.
#[test]
fn the_warning_button_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "customise-workspace-left-out-dark"),
        (Builtin::Light, "customise-workspace-left-out-light"),
    ] {
        let mut harness = window_of("essentials", which, Locale::EnGb);
        let ticket = asked_import(&mut harness);
        let handed = imported(ticket, "Street", &["retouch", "chromatic_aberrations"]);
        harness.state_mut().content.hand(handed);
        harness.run();
        harness.event(egui::Event::PointerGone);
        harness.run();
        harness.fit_contents();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// The Main controls first row's switch, by its accessible name.
fn main_controls_switch<'h>(harness: &'h Harness<'static, Bench>) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(egui::accesskit::Role::Switch, "Main controls first")
}

/// The row under the Workspace choice shows the workspace's setting, its tooltip says what it
/// does, a click sets it in the draft and Done sends it; Cancel drops it.
#[test]
fn the_main_controls_first_row_sets_the_draft_and_done_sends_it() {
    let mut harness = window_among(with_own(), "wedding");
    let toggled = |harness: &Harness<'static, Bench>| {
        main_controls_switch(harness).accesskit_node().toggled()
    };
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::False));
    assert!(
        !main_controls_switch(&harness)
            .accesskit_node()
            .is_disabled()
    );
    main_controls_switch(&harness).hover();
    harness.run();
    harness.get_by_label("Each tool shows its main controls first; More shows the rest.");
    main_controls_switch(&harness).click();
    harness.run();
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::True));
    let draft = harness.state().content.draft();
    assert!(draft.workspace().main_controls_first());
    assert!(harness.state().outputs.is_empty(), "nothing before Done");
    button(&mut harness, "Done");
    let [Output::Workspace(written)] = &harness.state().outputs[..] else {
        panic!("one output: {:?}", harness.state().outputs);
    };
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert!(arranged.main_controls_first);
    // Cancel drops it.
    let mut harness = window_among(with_own(), "wedding");
    main_controls_switch(&harness).click();
    harness.run();
    button(&mut harness, "Cancel");
    assert!(harness.state().outputs.is_empty());
}

/// A built-in workspace's switch is drawn disabled, Essentials on and Complete off, its
/// tooltip saying why too, and takes no click.
#[test]
fn the_main_controls_first_row_is_disabled_for_a_built_in_saying_why() {
    for (id, on) in [("essentials", true), ("complete", false)] {
        let mut harness = window_of(id, Builtin::Dark, Locale::EnGb);
        let node = main_controls_switch(&harness);
        assert!(node.accesskit_node().is_disabled(), "{id}");
        let state = if on {
            egui::accesskit::Toggled::True
        } else {
            egui::accesskit::Toggled::False
        };
        assert_eq!(node.accesskit_node().toggled(), Some(state), "{id}");
        node.click();
        harness.run();
        assert_eq!(
            main_controls_switch(&harness).accesskit_node().toggled(),
            Some(state),
            "{id}"
        );
        button(&mut harness, "Done");
        assert!(harness.state().outputs.is_empty(), "{id}");
    }
    let mut harness = window_of("essentials", Builtin::Dark, Locale::EnGb);
    harness.hover_at(main_controls_switch(&harness).rect().center());
    harness.run();
    harness.get_by_label_contains("A built-in workspace keeps this setting");
}

/// A rename awaiting its file holds the window's other input: Done, Restore Defaults and the
/// columns are disabled, so Done cannot write under an id the file is leaving, and
/// an edit asked all the same is dropped; the answer gives the input back.
#[test]
fn input_is_held_while_a_name_awaits_its_file() {
    use egui::accesskit::Role;
    let mut harness = window_among(with_own(), "wedding");
    let disabled = |harness: &Harness<'static, Bench>, role: Role, name: &str| {
        let node = harness.get_by_role_and_label(role, name);
        node.accesskit_node().is_disabled()
    };
    assert!(!disabled(&harness, Role::Button, "Done"));
    options(&mut harness, "Rename…");
    harness.state_mut().content.naming.as_mut().unwrap().text = "Vows".to_owned();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().content.busy());
    assert!(disabled(&harness, Role::Button, "Done"));
    assert!(disabled(&harness, Role::Button, "+ Add Tab"));
    // Cancel stays: the person can still leave.
    assert!(!disabled(&harness, Role::Button, "Cancel"));
    // An edit that gets through anyway changes nothing.
    let tabs = harness.state().content.draft().tabs().len();
    let ctx = harness.ctx.clone();
    harness.state_mut().content.take(Edit::AddTab, &ctx);
    assert_eq!(harness.state().content.draft().tabs().len(), tabs);
    button(&mut harness, "Done");
    let bench = harness.state();
    assert_eq!(bench.closes, 0);
    assert_eq!(bench.outputs.len(), 1, "{:?}", bench.outputs);
    done(&mut harness);
    assert!(!harness.state().content.busy());
    assert_eq!(harness.state().content.draft().workspace().id, "vows");
    assert!(!disabled(&harness, Role::Button, "Done"));
    assert!(!disabled(&harness, Role::Button, "+ Add Tab"));
}

/// An answer takes in only for the window that asked: one for a name this window never asked
/// leaves its field as it is, whether the file was done or not, though a rename done moves
/// the draft with its workspace; a workspace imported counts only where the window asked for
/// an import.
#[test]
fn an_answer_for_another_window_is_not_taken_in() {
    let mut harness = window_among(with_own(), "wedding");
    let renamed = Op::Rename {
        from: "wedding".to_owned(),
        to: "vows".to_owned(),
        name: "Vows".to_owned(),
    };
    let ticket = Ticket::next();
    let handed = Handed::Workspace {
        ticket,
        op: renamed.clone(),
    };
    assert!(harness.state_mut().content.hand(handed), "drawn again");
    assert_eq!(harness.state().content.draft().workspace().id, "vows");
    options(&mut harness, "Rename…");
    let why = "Permission denied".to_owned();
    let not_done = Handed::WorkspaceNotDone {
        ticket,
        op: renamed,
        why,
    };
    assert!(!harness.state_mut().content.hand(not_done));
    let active = harness.state().content.naming.as_ref().expect("the field");
    assert!(active.failed.is_none() && active.pending.is_none());
    let handed = imported(Ticket::next(), "Street", &[]);
    assert!(!harness.state_mut().content.hand(handed));
    assert_eq!(harness.state().content.draft().workspace().id, "vows");
    // A name asked for another is no answer to this one.
    harness.state_mut().content.naming.as_mut().unwrap().text = "Bride".to_owned();
    harness.key_press(Key::Enter);
    harness.run();
    let other = Op::Rename {
        from: "vows".to_owned(),
        to: "other".to_owned(),
        name: "Other".to_owned(),
    };
    harness.state_mut().content.hand(deleted(other));
    assert!(harness.state().content.busy());
}
