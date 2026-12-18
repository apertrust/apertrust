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

//! The moves of Customise Workspace: a tool added to a tab it is not in, removed from one,
//! and the tabs arranged whole, with the file that keeps them.

use super::*;

/// The tab ids `workspace` shows, in order.
fn shown_ids(workspace: &Workspace) -> Vec<&str> {
    workspace.tabs().iter().map(|tab| tab.id.as_str()).collect()
}

/// The `Arranged` of `workspace`, as the editor takes it.
fn arranged(workspace: &Workspace) -> Arranged {
    let tabs = workspace.layout.tabs.clone();
    Arranged {
        tabs,
        shown: workspace.shown.clone(),
        dropped: Vec::new(),
        main_controls_first: workspace.layout.main_controls_first,
        panels: workspace.layout.panels,
    }
}

/// A tool in another tab can be added to one that has none of it, and stays where it was:
/// a tool may be in several tabs.
#[test]
fn a_tool_added_to_another_tab_stays_in_its_own() {
    let mut workspace = complete_workspace();
    let add = Move::Add {
        tool: "exposure",
        tab: "detail".to_owned(),
    };
    moved(&mut workspace, add);
    assert!(shown_tab(&workspace, "detail").holds("exposure"));
    assert!(shown_tab(&workspace, "adjust").holds("exposure"));
}

/// A hidden tool added to a tab leaves the Hidden tab for it.
#[test]
fn a_hidden_tool_added_leaves_the_hidden_tab() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, Move::Hide { tool: "grain" });
    assert!(workspace.hides("grain"));
    let add = Move::Add {
        tool: "grain",
        tab: "adjust".to_owned(),
    };
    moved(&mut workspace, add);
    assert!(!workspace.hides("grain"));
    assert!(shown_tab(&workspace, "adjust").holds("grain"));
}

/// A tool added goes to the end of the tab's scrolling list, whatever its place in the
/// pipeline and after Export too, as the editor's Add Tool shows it; a tool moved onto a tab
/// from another keeps its place as a drop on the tab's icon puts it, before Export.
#[test]
fn a_tool_added_goes_to_the_end_of_the_list() {
    let mut workspace = complete_workspace();
    // Hidden, then added at the end of Adjust's list, though it comes late in the pipeline
    // and Adjust holds tools after it; and added to Photos, after Export.
    moved(&mut workspace, Move::Hide { tool: "demosaic" });
    for tab in ["adjust", "photos"] {
        let add = Move::Add {
            tool: "demosaic",
            tab: tab.to_owned(),
        };
        moved(&mut workspace, add);
        let order = &shown_tab(&workspace, tab).order;
        assert_eq!(order.last(), Some(&"demosaic"), "{tab}: {order:?}");
    }
    let photos = &shown_tab(&workspace, "photos").order;
    let at = |id: &str| {
        photos
            .iter()
            .position(|tool| *tool == id)
            .expect("in Photos")
    };
    assert!(at(EXPORT) < at("demosaic"), "after Export: {photos:?}");
    // The same tool moved onto Photos lands before Export.
    let mut workspace = complete_workspace();
    moved(&mut workspace, to_tab("grain", "effects", "photos"));
    let photos = &shown_tab(&workspace, "photos").order;
    let at = |id: &str| {
        photos
            .iter()
            .position(|tool| *tool == id)
            .expect("in Photos")
    };
    assert!(at("grain") < at(EXPORT), "{photos:?}");
}

/// A tool a tab holds already, or a tab not shown, adds nothing.
#[test]
fn adding_what_is_held_or_to_no_tab_moves_nothing() {
    let mut workspace = complete_workspace();
    let held = Move::Add {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    assert!(!workspace.apply(&held));
    let nowhere = Move::Add {
        tool: "exposure",
        tab: "no-such-tab".to_owned(),
    };
    assert!(!workspace.apply(&nowhere));
}

/// A tool removed from the only tab that holds it is hidden; from one of several, it stays
/// in the others and is not hidden. Export is never removed.
#[test]
fn a_tool_removed_from_its_last_tab_is_hidden() {
    let mut workspace = complete_workspace();
    let remove = |tool, tab: &str| Move::Remove {
        tool,
        tab: tab.to_owned(),
    };
    moved(&mut workspace, remove("grain", "effects"));
    assert!(workspace.hides("grain"));
    let add = Move::Add {
        tool: "crop",
        tab: "adjust".to_owned(),
    };
    moved(&mut workspace, add);
    moved(&mut workspace, remove("crop", "adjust"));
    assert!(!workspace.hides("crop"), "still in Geometry");
    assert!(shown_tab(&workspace, "geometry").holds("crop"));
    assert!(!workspace.apply(&remove("export", "photos")));
    assert!(shown_tab(&workspace, "photos").holds("export"));
}

/// The tabs arranged whole: a new tab, a name, an order, in one move, which the layout
/// keeps as the tabs shown.
#[test]
fn arranging_takes_the_tabs_as_given() {
    let mut workspace = complete_workspace();
    let mut now = arranged(&workspace);
    now.tabs.reverse();
    now.shown.tabs.reverse();
    now.tabs[0].title = Some("Mine".to_owned());
    now.tabs.push(TabEntry {
        id: "extra".to_owned(),
        title: Some("Extra".to_owned()),
        icon: None,
    });
    let mut expected: Vec<String> = shown_ids(&workspace)
        .into_iter()
        .map(String::from)
        .collect();
    expected.reverse();
    assert!(workspace.apply(&Move::Arrange(Box::new(now))));
    let ids = shown_ids(&workspace);
    assert_eq!(&ids[..expected.len()], expected);
    assert_eq!(ids.last(), Some(&"extra"));
    let first = &workspace.tabs()[0];
    assert_eq!(first.title, Title::Own("Mine".to_owned()));
    // The same arrangement again moves nothing.
    assert!(!workspace.apply(&Move::Arrange(Box::new(arranged(&workspace)))));
}

/// The file written for an arrangement lists the tabs in their order with their names and
/// icons, and reads back as the layout the editor left.
#[test]
fn the_tabs_arranged_are_written_to_the_file() {
    let folder = Folder::new("workspace-arranged");
    let file = folder.0.join("complete.toml");
    let mut workspace = complete_workspace();
    let mut now = arranged(&workspace);
    now.tabs.swap(0, 1);
    now.shown.tabs.swap(0, 1);
    now.tabs[1].title = Some("Library".to_owned());
    let change = Move::Arrange(Box::new(now));
    moved(&mut workspace, change.clone());
    let mut kept = files::Kept::default();
    let wrote = files::write(&file, COMPLETE, true, &[change], &mut kept).unwrap();
    assert_eq!(wrote, files::Wrote::Written);
    let layout = written(&folder, COMPLETE);
    assert_eq!(tab_ids(&layout)[..2], ["adjust", "photos"]);
    assert_eq!(layout.tabs[1].title.as_deref(), Some("Library"));
    // Read as the workspace again, it shows what the editor left.
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    let (again, _) = workspaces.open(COMPLETE);
    assert_eq!(again.shown, workspace.shown);
}

/// A file for the Complete workspace with its tabs swapped, which a restore is to delete.
fn arranged_file(folder: &Folder) -> (std::path::PathBuf, Move) {
    let file = folder.0.join("complete.toml");
    let mut now = arranged(&complete_workspace());
    now.tabs.swap(0, 1);
    now.shown.tabs.swap(0, 1);
    let change = Move::Arrange(Box::new(now));
    let wrote = files::write(
        &file,
        COMPLETE,
        true,
        std::slice::from_ref(&change),
        &mut files::Kept::default(),
    );
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    (file, change)
}

/// A restore deletes a built-in workspace's file, and read again it is its bundled layout;
/// in memory it puts that layout back, and a person's own has nothing to put back.
#[test]
fn a_restore_deletes_the_file_and_the_built_in_follows_its_bundle() {
    let folder = Folder::new("workspace-restored");
    let (file, change) = arranged_file(&folder);
    let mut workspace = complete_workspace();
    moved(&mut workspace, change);
    assert_ne!(workspace.shown, complete_workspace().shown);
    moved(&mut workspace, Move::Restore);
    assert_eq!(workspace.shown, complete_workspace().shown);
    let moves = [Move::Restore];
    let wrote = files::write(&file, COMPLETE, true, &moves, &mut files::Kept::default());
    assert_eq!(wrote.unwrap(), files::Wrote::Deleted);
    assert!(!file.exists(), "the file is gone");
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    assert_eq!(
        workspaces.open(COMPLETE).0.shown,
        complete_workspace().shown
    );
    // Nothing to delete the second time, and nothing is written.
    let wrote = files::write(&file, COMPLETE, true, &moves, &mut files::Kept::default());
    assert_eq!(wrote.unwrap(), files::Wrote::Deleted);
    assert!(!file.exists());
    let mut own = complete_workspace();
    own.builtin = false;
    assert!(!own.apply(&Move::Restore));
}

/// What a write is handed after a restore is applied to the bundled file, not to the file
/// that was deleted, and what came before it is dropped.
#[test]
fn a_move_after_a_restore_writes_a_file_from_the_bundle() {
    let folder = Folder::new("workspace-restored-then-moved");
    let (file, change) = arranged_file(&folder);
    let hide = Move::Hide { tool: "grain" };
    let moves = [change, Move::Restore, hide];
    let wrote = files::write(&file, COMPLETE, true, &moves, &mut files::Kept::default());
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    let layout = written(&folder, COMPLETE);
    // The bundled order, not the swapped one the file had, with grain hidden.
    assert_eq!(
        tab_ids(&layout)[..2],
        tab_ids(&complete_workspace().layout)[..2]
    );
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    assert!(workspaces.open(COMPLETE).0.hides("grain"));
}

/// A restore followed by the arrangement of an edit, as Done sends them, writes the bundled
/// file with the edit: the Toolbar the file had is gone with the file, and the tab renamed
/// stays.
#[test]
fn a_restore_then_an_arrangement_writes_the_bundle_with_the_edit_and_no_toolbar() {
    let folder = Folder::new("workspace-restored-then-arranged");
    let (file, _) = arranged_file(&folder);
    let toolbar = Move::Toolbar(vec!["export".to_owned()]);
    let wrote = files::write(
        &file,
        COMPLETE,
        true,
        std::slice::from_ref(&toolbar),
        &mut files::Kept::default(),
    );
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    assert!(written(&folder, COMPLETE).toolbar.is_some());
    let mut now = arranged(&complete_workspace());
    now.tabs[0].title = Some("Mine".to_owned());
    let moves = [Move::Restore, Move::Arrange(Box::new(now))];
    let wrote = files::write(&file, COMPLETE, true, &moves, &mut files::Kept::default());
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    let layout = written(&folder, COMPLETE);
    assert_eq!(layout.toolbar, None, "the bundled Toolbar");
    assert_eq!(layout.tabs[0].title.as_deref(), Some("Mine"));
    // The bundled order, not the swapped one the file had.
    assert_eq!(
        tab_ids(&layout)[..2],
        tab_ids(&complete_workspace().layout)[..2]
    );
}

/// A newer build's file is never deleted, and a person's own is not by a restore.
#[test]
fn a_restore_never_deletes_a_newer_build_s_or_a_person_s_own_file() {
    let folder = Folder::new("workspace-restore-kept");
    let newer = folder.0.join("complete.toml");
    let text = "version = 99\n[[tabs]]\nid = \"photos\"\n";
    std::fs::write(&newer, text).unwrap();
    let wrote = files::write(
        &newer,
        COMPLETE,
        true,
        &[Move::Restore],
        &mut files::Kept::default(),
    );
    assert_eq!(wrote.unwrap(), files::Wrote::Newer);
    assert_eq!(std::fs::read_to_string(&newer).unwrap(), text);
    let own = folder.0.join("mine.toml");
    let text = "version = 1\nname = \"Mine\"\n[[tabs]]\nid = \"photos\"\n";
    std::fs::write(&own, text).unwrap();
    let wrote = files::write(
        &own,
        "mine",
        false,
        &[Move::Restore],
        &mut files::Kept::default(),
    );
    assert!(own.exists(), "{wrote:?}");
}
