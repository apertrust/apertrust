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

use super::*;
use crate::workspaces::{COMPLETE, ESSENTIALS, Layout, Op, Title};
use apertrust_ui::Icon;
use apertrust_ui::components::{BrowserPosition, ToolsPanelPosition};

fn draft(id: &str) -> Draft {
    Draft::new(Workspaces::builtin(), id)
}

/// The ids of the tabs the draft shows, in order.
fn ids(draft: &Draft) -> Vec<String> {
    draft.tabs().iter().map(|tab| tab.id.clone()).collect()
}

/// An untouched draft writes nothing, and one that changed writes the workspace's one
/// move.
#[test]
fn a_draft_writes_only_what_changed() {
    let mut draft = draft(COMPLETE);
    assert_eq!(draft.written(), None);
    draft.rename_tab(0, "Mine", None);
    let written = draft.written().expect("a rename");
    assert_eq!(written.workspace, COMPLETE);
    assert!(matches!(written.moves[..], [Move::Arrange(_)]));
    // Put back as it was, it writes nothing again.
    draft.rename_tab(0, "", None);
    assert_eq!(draft.written(), None);
}

/// A new tab goes last, takes an id no tab has, is chosen and cannot be added past twelve.
#[test]
fn a_new_tab_is_last_chosen_and_at_most_twelve() {
    let mut draft = draft(ESSENTIALS);
    let before = draft.tabs().len();
    assert!(draft.add_tab("New tab"));
    assert_eq!(draft.tabs().len(), before + 1);
    let added = draft.tabs().last().expect("a tab");
    assert_eq!(added.title, Title::Own("New tab".to_owned()));
    assert_eq!(draft.chosen(), Chosen::Tab(before));
    while draft.can_add_tab() {
        assert!(draft.add_tab("More"));
    }
    assert_eq!(draft.tabs().len(), MOST_TABS);
    assert!(!draft.add_tab("One too many"));
    let all = ids(&draft);
    let mut once = all.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), all.len(), "every id once");
}

/// A tab renamed shows its new name; emptied, or named as the build names it in the
/// language, a tab a build knows has its own name again, following the language.
#[test]
fn a_tab_renamed_and_emptied_has_its_name_again() {
    let mut draft = draft(COMPLETE);
    assert!(draft.rename_tab(1, " Light ", Some("Adjust")));
    assert_eq!(draft.tabs()[1].title, Title::Own("Light".to_owned()));
    assert!(draft.rename_tab(1, "", Some("Adjust")));
    assert_eq!(
        draft.tabs()[1].title,
        Title::Message("tab-adjust".to_owned())
    );
}

/// The name the build gives a tab, typed as it is, is not stored: the tab keeps following
/// the interface's language. A tab of a person's own keeps what is typed.
#[test]
fn a_name_the_build_gives_is_not_stored() {
    let mut draft = draft(COMPLETE);
    draft.rename_tab(1, "Light", Some("Adjust"));
    assert!(draft.rename_tab(1, " Adjust ", Some("Adjust")));
    assert_eq!(
        draft.tabs()[1].title,
        Title::Message("tab-adjust".to_owned())
    );
    assert_eq!(draft.written(), None, "as it was");
    draft.add_tab("New tab");
    let last = draft.tabs().len() - 1;
    draft.rename_tab(last, "Adjust", None);
    assert_eq!(draft.tabs()[last].title, Title::Own("Adjust".to_owned()));
}

/// A tab takes the icon chosen for it and Done writes it; chosen back, it is as it was and
/// nothing is written.
#[test]
fn a_tab_takes_the_icon_chosen_and_chosen_back_writes_nothing() {
    let mut draft = draft(COMPLETE);
    let (first, given) = (draft.tabs()[0].icon, draft.tabs()[1].icon);
    assert_ne!(given, Icon::Palette);
    assert!(draft.set_tab_icon(1, Icon::Palette));
    assert_eq!(draft.tabs()[1].icon, Icon::Palette);
    let written = draft.written().expect("an arrangement");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.tabs[1].icon.as_deref(), Some("palette"));
    assert_eq!(draft.tabs()[0].icon, first, "the others are as they were");
    // Back to the icon it had: as it was, so nothing is written.
    assert!(draft.set_tab_icon(1, given));
    assert_eq!(draft.written(), None);
    // A place no tab has changes nothing.
    assert!(!draft.set_tab_icon(99, Icon::Palette));
}

/// A tab whose file names no icon shows the one a build gives its id; choosing that one
/// writes nothing, another is written, and putting the first back leaves none written.
#[test]
fn a_tab_whose_file_names_no_icon_is_left_naming_none_by_the_icon_it_shows() {
    let (layout, _) = Layout::parse("version = 1\n[[tabs]]\nid = \"adjust\"\n").expect("a file");
    let mut workspaces = Workspaces::builtin();
    assert!(workspaces.apply(&Op::Add {
        id: "mine".to_owned(),
        layout,
    }));
    let mut draft = Draft::new(workspaces, "mine");
    assert_eq!(draft.tabs()[0].icon, Icon::Sliders);
    assert!(!draft.set_tab_icon(0, Icon::Sliders), "nothing to change");
    assert_eq!(draft.written(), None);
    assert!(draft.set_tab_icon(0, Icon::Heart));
    assert!(draft.written().is_some());
    assert!(draft.set_tab_icon(0, Icon::Sliders));
    assert_eq!(draft.written(), None);
}

/// A tab of a person's own, whose id a build gives no icon, stores the icon chosen.
#[test]
fn a_tab_of_one_s_own_stores_the_icon_chosen() {
    let mut draft = draft(ESSENTIALS);
    draft.add_tab("New tab");
    let last = draft.tabs().len() - 1;
    assert!(draft.set_tab_icon(last, Icon::Heart));
    assert_eq!(draft.tabs()[last].icon, Icon::Heart);
    let written = draft.written().expect("an arrangement");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.tabs[last].icon.as_deref(), Some("heart"));
}

/// Restore Defaults gives the tab its icon back.
#[test]
fn restore_defaults_puts_back_the_icon() {
    let mut draft = draft(COMPLETE);
    let given = draft.tabs()[1].icon;
    draft.set_tab_icon(1, Icon::Palette);
    draft.restore_defaults();
    assert_eq!(draft.tabs()[1].icon, given);
}

/// A tab moved stands where it was put, chosen, the others in their order; a place out of
/// range, or its own, moves nothing.
#[test]
fn a_tab_moves_to_its_place() {
    let mut draft = draft(COMPLETE);
    let before = ids(&draft);
    assert!(draft.move_tab(0, 2));
    let mut expected = before.clone();
    let moved = expected.remove(0);
    expected.insert(2, moved);
    assert_eq!(ids(&draft), expected);
    assert_eq!(draft.chosen(), Chosen::Tab(2));
    assert!(!draft.move_tab(2, 2));
    assert!(!draft.move_tab(0, 99));
    assert_eq!(ids(&draft), expected);
}

/// A tool moved within its list by steps: pinned stays pinned, and the list's order is the
/// one asked for.
#[test]
fn a_tool_moves_within_its_list() {
    let mut draft = draft(COMPLETE);
    let at = draft.workspace().position("adjust").expect("adjust");
    let order = draft.tabs()[at].order.clone();
    let tool = order[0];
    assert!(draft.move_tool(at, tool, 2));
    let now = &draft.tabs()[at].order;
    assert_eq!(now[2], tool);
    assert_eq!(now.len(), order.len());
    assert!(draft.move_tool(at, tool, 0));
    assert_eq!(draft.tabs()[at].order, order);
}

/// Choosing another workspace drops the edits not yet done.
#[test]
fn another_workspace_drops_the_edits_not_done() {
    let mut draft = draft(COMPLETE);
    draft.rename_tab(0, "Mine", None);
    draft.open(ESSENTIALS);
    assert_eq!(draft.workspace().id, ESSENTIALS);
    assert_ne!(draft.tabs()[0].title, Title::Own("Mine".to_owned()));
    assert_eq!(draft.written(), None);
    // A workspace there is none of leaves the draft as it is.
    draft.open("no-such-workspace");
    assert_eq!(draft.workspace().id, ESSENTIALS);
}

/// Restore Defaults is for a built-in workspace that differs from its defaults.
#[test]
fn restore_defaults_puts_back_the_tabs() {
    let mut draft = draft(ESSENTIALS);
    assert!(!draft.can_restore());
    let before = ids(&draft);
    draft.add_tab("Extra");
    assert!(draft.can_restore());
    draft.restore_defaults();
    assert_eq!(ids(&draft), before);
    assert!(!draft.can_restore());
}

/// The built-in workspace `id` as a file with `grain` hidden would have left it, which
/// differs from its bundled file, and the draft of it.
fn changed(id: &str, newer: bool) -> Draft {
    let mut workspaces = Workspaces::builtin();
    let mut workspace = workspaces.open(id).0;
    assert!(workspace.apply(&Move::Hide { tool: "grain" }));
    workspaces.keep(&workspace);
    if newer {
        workspaces.mark_newer(id);
    }
    Draft::new(workspaces, id)
}

/// Restore Defaults then Done, with nothing changed after it, writes the one move that
/// deletes the file; an edit after it writes the restore and then the arrangement, so the
/// Toolbar and panels come back as well as the edit.
#[test]
fn a_restore_is_written_first_and_an_edit_after_it_follows() {
    let mut draft = changed(COMPLETE, false);
    assert!(draft.can_restore());
    assert_eq!(draft.written(), None);
    draft.restore_defaults();
    let written = draft.written().expect("a restore");
    assert_eq!(written.workspace, COMPLETE);
    assert_eq!(written.moves, [Move::Restore]);
    draft.add_tab("Extra");
    let written = draft.written().expect("an edit");
    assert!(matches!(
        written.moves[..],
        [Move::Restore, Move::Arrange(_)]
    ));
    // The hiding done again after the restore is an edit of the bundled file: the restore
    // still comes first, for the Toolbar and the panels.
    let mut draft = changed(COMPLETE, false);
    draft.restore_defaults();
    assert!(draft.apply(&Move::Hide { tool: "grain" }));
    let written = draft.written().expect("an edit");
    assert!(matches!(
        written.moves[..],
        [Move::Restore, Move::Arrange(_)]
    ));
}

/// Restore Defaults, then an edit, as Done writes it, leaves the workspace as the restore
/// alone would and then the edit: the bundled Toolbar and panels, not the ones the file had.
#[test]
fn a_restore_then_an_edit_brings_back_the_toolbar_and_the_panels() {
    let mut workspaces = Workspaces::builtin();
    let mut workspace = workspaces.open(COMPLETE).0;
    let default_toolbar = workspace.shown.toolbar.clone();
    let default_panels = workspace.layout.panels;
    assert!(workspace.apply(&Move::Toolbar(vec!["export".to_owned()])));
    assert!(workspace.apply(&Move::Browser(BrowserPosition::Bottom)));
    assert_ne!(workspace.shown.toolbar, default_toolbar);
    workspaces.keep(&workspace);
    let mut draft = Draft::new(workspaces, COMPLETE);
    draft.restore_defaults();
    assert!(draft.rename_tab(0, "Else", None));
    let written = draft.written().expect("an edit");
    assert!(matches!(
        written.moves[..],
        [Move::Restore, Move::Arrange(_)]
    ));
    for change in &written.moves {
        assert!(workspace.apply(change), "{change:?}");
    }
    assert_eq!(workspace.shown.toolbar, default_toolbar);
    assert_eq!(workspace.layout.panels, default_panels);
    assert_eq!(workspace.tabs()[0].title, Title::Own("Else".to_owned()));
}

/// Tabs a person added, then Restore Defaults and an edit: the restore comes first, so they
/// do not come back from the file.
#[test]
fn tabs_restore_defaults_took_away_do_not_come_back() {
    let mut workspaces = Workspaces::builtin();
    let mut first = draft(COMPLETE);
    assert!(first.add_tab("Mine"));
    let written = first.written().expect("a new tab");
    let mut workspace = workspaces.open(COMPLETE).0;
    for change in &written.moves {
        assert!(workspace.apply(change));
    }
    workspaces.keep(&workspace);
    let mut draft = Draft::new(workspaces, COMPLETE);
    assert!(draft.can_restore());
    draft.restore_defaults();
    assert!(draft.rename_tab(0, "Else", None));
    let written = draft.written().expect("an edit");
    assert!(matches!(
        written.moves[..],
        [Move::Restore, Move::Arrange(_)]
    ));
    for change in &written.moves {
        assert!(workspace.apply(change));
    }
    let shown: Vec<&str> = workspace.tabs().iter().map(|t| t.id.as_str()).collect();
    assert!(!shown.contains(&"tab-1"), "{shown:?}");
    assert_eq!(shown.len(), ids(&draft).len());
}

/// After Restore Defaults the icon baseline is the bundled tab's: where the file named no
/// icon, the restore alone deletes the file, and so does choosing another icon and then the
/// bundled one again.
#[test]
fn after_a_restore_the_icon_baseline_is_the_bundled_tab_s() {
    let mut workspaces = Workspaces::builtin();
    let mut workspace = workspaces.open(COMPLETE).0;
    workspace.file = true;
    workspace.layout.tabs[1].icon = None;
    workspaces.keep(&workspace);
    let mut draft = Draft::new(workspaces, COMPLETE);
    let given = draft.tabs()[1].icon;
    draft.restore_defaults();
    let written = draft.written().expect("a restore");
    assert_eq!(written.moves, [Move::Restore]);
    assert!(draft.set_tab_icon(1, Icon::Heart));
    assert!(draft.set_tab_icon(1, given));
    let written = draft.written().expect("a restore");
    assert_eq!(written.moves, [Move::Restore]);
}

/// A built-in with a file can be restored whatever the file holds, and Done after it is a
/// restore even where the layout it has equals the defaults.
#[test]
fn restore_defaults_is_for_a_built_in_with_a_file() {
    let mut workspaces = Workspaces::builtin();
    assert!(!Draft::new(workspaces.clone(), COMPLETE).can_restore());
    let mut workspace = workspaces.open(COMPLETE).0;
    workspace.file = true;
    workspaces.keep(&workspace);
    let mut draft = Draft::new(workspaces, COMPLETE);
    assert!(draft.can_restore());
    assert_eq!(draft.written(), None);
    draft.restore_defaults();
    assert!(!draft.can_restore());
    let written = draft.written().expect("a restore");
    assert_eq!(written.moves, [Move::Restore]);
}

/// A newer build's file is never deleted: its Restore Defaults is off.
#[test]
fn restore_defaults_is_off_for_a_newer_build_s_workspace() {
    assert!(!changed(COMPLETE, true).can_restore());
    assert!(changed(COMPLETE, false).can_restore());
}

/// The tab chosen follows the tabs: past the last, it is the last.
#[test]
fn the_chosen_tab_is_never_past_the_last() {
    let mut draft = draft(COMPLETE);
    draft.choose(Chosen::Tab(99));
    assert_eq!(draft.chosen(), Chosen::Tab(draft.tabs().len() - 1));
    draft.choose(Chosen::Hidden);
    assert_eq!(draft.chosen(), Chosen::Hidden);
    assert!(draft.tab().is_none());
}

/// The panels' positions are the draft's like its tabs: set in the copy, written by Done as
/// the arrangement, nothing where they are put back, and the draft shows the workspace's
/// keys over the app-wide settings.
#[test]
fn the_panels_positions_are_set_in_the_draft_and_written_as_the_arrangement() {
    let mut draft = draft(COMPLETE);
    assert_eq!(draft.positions(), Positions::default());
    assert!(draft.set_browser(BrowserPosition::Bottom));
    assert!(draft.set_tools_panel(ToolsPanelPosition::Left));
    assert!(!draft.set_tools_panel(ToolsPanelPosition::Left));
    assert_eq!(draft.positions().browser, BrowserPosition::Bottom);
    let written = draft.written().expect("positions");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.panels.browser, Some(BrowserPosition::Bottom));
    assert_eq!(arranged.panels.tools_panel, Some(ToolsPanelPosition::Left));
    // The tabs are as they were.
    assert_eq!(arranged.tabs.len(), draft.tabs().len());
    // Put back, nothing is written.
    draft.set_browser(BrowserPosition::Left);
    draft.set_tools_panel(ToolsPanelPosition::Right);
    assert_eq!(draft.written(), None);
}

/// Where a workspace says nothing the draft shows the app-wide setting, and writes a key only
/// for what was chosen.
#[test]
fn the_draft_shows_the_app_wide_setting_where_the_file_says_nothing() {
    let mut workspaces = Workspaces::builtin();
    workspaces.set_app_wide(Positions {
        tools_panel: ToolsPanelPosition::Left,
        browser: BrowserPosition::Bottom,
    });
    let folder = crate::testing::settings::Folder::new("draft-app-wide");
    let own = "[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    std::fs::write(folder.0.join("mine.toml"), own).unwrap();
    let (mut read, _) = Workspaces::read(Some(&folder.0));
    read.set_app_wide(workspaces.app_wide());
    let mut draft = Draft::new(read, "mine");
    assert_eq!(draft.positions(), workspaces.app_wide());
    assert!(draft.set_browser(BrowserPosition::Right));
    let written = draft.written().expect("an arrangement");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement");
    };
    assert_eq!(arranged.panels.browser, Some(BrowserPosition::Right));
    assert_eq!(arranged.panels.tools_panel, None);
}

/// Restore Defaults puts a built-in's bundled positions back with its tabs; a choice after
/// it is written, and one before it is dropped.
#[test]
fn restore_defaults_puts_the_bundled_positions_back() {
    let mut draft = draft(ESSENTIALS);
    draft.set_browser(BrowserPosition::Bottom);
    draft.restore_defaults();
    assert_eq!(draft.positions(), Positions::default());
    let written = draft.written().expect("a restore");
    assert_eq!(written.moves, [Move::Restore]);
    draft.set_tools_panel(ToolsPanelPosition::Left);
    let written = draft.written().expect("positions after the restore");
    assert!(matches!(
        written.moves[..],
        [Move::Restore, Move::Arrange(_)]
    ));
}

/// Choosing another workspace in the window drops the positions not yet done.
#[test]
fn choosing_another_workspace_drops_the_positions_not_done() {
    let mut draft = draft(COMPLETE);
    draft.set_browser(BrowserPosition::Bottom);
    draft.open(ESSENTIALS);
    assert_eq!(draft.positions(), Positions::default());
    assert_eq!(draft.written(), None);
}

/// The draft of the built-in workspace `id`.
fn built_in_draft(id: &str) -> Draft {
    Draft::new(Workspaces::builtin(), id)
}

/// Main controls first is set in the draft of a person's own workspace and written at Done
/// with the arrangement; a built-in's is fixed, so the draft refuses it and writes nothing.
#[test]
fn main_controls_first_is_set_in_the_draft_and_written_at_done() {
    let mut workspaces = Workspaces::builtin();
    let layout = Layout::started("Street", "New tab", Panels::default());
    assert!(workspaces.apply(&Op::Add {
        id: "street".to_owned(),
        layout
    }));
    let mut draft = Draft::new(workspaces, "street");
    assert!(!draft.workspace().main_controls_first());
    assert_eq!(draft.written(), None);
    assert!(draft.set_main_controls_first(true));
    assert!(draft.workspace().main_controls_first());
    let written = draft.written().expect("a change");
    let [Move::Arrange(arranged)] = &written.moves[..] else {
        panic!("an arrangement: {:?}", written.moves);
    };
    assert!(arranged.main_controls_first);
    // Put back as it was, it writes nothing again.
    assert!(draft.set_main_controls_first(false));
    assert_eq!(draft.written(), None);
    // A built-in's is fixed.
    for id in [COMPLETE, ESSENTIALS] {
        let mut draft = built_in_draft(id);
        let on = draft.workspace().main_controls_first();
        assert!(!draft.set_main_controls_first(!on), "{id}");
        assert_eq!(draft.workspace().main_controls_first(), on, "{id}");
        assert_eq!(draft.written(), None, "{id}");
    }
}

/// New starts with it off, Duplicate keeps it as the draft has it now, edits not yet done
/// included.
#[test]
fn new_starts_off_and_duplicate_keeps_it() {
    let mut workspaces = Workspaces::builtin();
    let layout = Layout::started("Street", "New tab", Panels::default());
    assert!(workspaces.apply(&Op::Add {
        id: "street".to_owned(),
        layout
    }));
    let mut draft = Draft::new(workspaces, "street");
    assert!(draft.set_main_controls_first(true));
    let Op::Add { layout, .. } = draft.op(Naming::New, "Fresh", "New tab") else {
        panic!("an addition");
    };
    assert!(!layout.main_controls_first);
    let Op::Add { layout, .. } = draft.op(Naming::Duplicate, "Street copy", "New tab") else {
        panic!("an addition");
    };
    assert!(layout.main_controls_first);
    // A built-in's copy takes its fixed value.
    let essentials = built_in_draft(ESSENTIALS);
    let Op::Add { layout, .. } = essentials.op(Naming::Duplicate, "Mine", "New tab") else {
        panic!("an addition");
    };
    assert!(layout.main_controls_first);
}
