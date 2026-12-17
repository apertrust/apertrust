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

//! A workspace's `[layout]`: where it puts the Tools panel and the Browser (decision 96,
//! The panels' positions), read, written and restored with the file.

use super::*;

/// What the app-wide settings say, where a workspace says nothing.
const APP: Positions = Positions {
    tools_panel: ToolsPanelPosition::Left,
    browser: BrowserPosition::Bottom,
};

/// The two keys are read; a key left out, or whose value this build does not know, is none
/// and follows the app-wide setting, the unknown one with a warning.
#[test]
fn the_layout_table_is_read_key_by_key() {
    let tabs = "[[tabs]]\nid = \"photos\"\n";
    let both = parsed(&format!(
        "[layout]\ntools_panel = \"left\"\nbrowser = \"bottom\"\n{tabs}"
    ));
    assert_eq!(
        both.panels,
        Panels {
            tools_panel: Some(ToolsPanelPosition::Left),
            browser: Some(BrowserPosition::Bottom),
        }
    );
    let (one, warnings) = Layout::parse(&format!("[layout]\nbrowser = \"right\"\n{tabs}")).unwrap();
    assert_eq!(one.panels.tools_panel, None);
    assert_eq!(one.panels.browser, Some(BrowserPosition::Right));
    assert!(warnings.is_empty(), "{warnings:?}");
    // A value of no option, a number and a table that is none.
    let text = format!("[layout]\ntools_panel = \"top\"\nbrowser = 3\n{tabs}");
    let (bad, warnings) = Layout::parse(&text).unwrap();
    assert_eq!(bad.panels, Panels::default());
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("layout.tools_panel"), "{warnings:?}");
    let (wrong, warnings) = Layout::parse(&format!("layout = 1\n{tabs}")).unwrap();
    assert_eq!(wrong.panels, Panels::default());
    assert!(warnings[0].contains("layout"), "{warnings:?}");
}

/// A key a workspace leaves out takes the app-wide setting, a key it has overrides it.
#[test]
fn a_workspace_without_layout_takes_the_app_wide_positions() {
    let own = "[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    let folder = Folder::new("workspace-no-layout");
    std::fs::write(folder.0.join("mine.toml"), own).unwrap();
    let (workspace, warnings) = Workspace::open(Some(&folder.0), "mine");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(workspace.layout.panels, Panels::default());
    assert_eq!(workspace.positions(APP), APP);
    let half = Panels {
        tools_panel: None,
        browser: Some(BrowserPosition::Right),
    };
    assert_eq!(
        half.or(APP),
        Positions {
            tools_panel: ToolsPanelPosition::Left,
            browser: BrowserPosition::Right,
        }
    );
}

/// The built-in files write today's defaults, the Tools panel at the right and the Browser
/// at the left.
#[test]
fn the_built_in_files_write_the_default_positions() {
    for id in builtin_ids() {
        let layout = Layout::defaults(id).expect("built in");
        assert_eq!(
            layout.panels,
            Panels {
                tools_panel: Some(ToolsPanelPosition::Right),
                browser: Some(BrowserPosition::Left),
            },
            "{id}"
        );
        assert_eq!(layout.panels.or(APP), Positions::default(), "{id}");
    }
}

/// A move of a panel changes the workspace's positions, an equal one nothing; the layout
/// shown, the tabs and the tools stay as they were.
#[test]
fn a_panel_move_changes_the_positions_alone() {
    let mut workspace = complete_workspace();
    let shown = workspace.shown.clone();
    assert!(!workspace.apply(&Move::ToolsPanel(ToolsPanelPosition::Right)));
    moved(&mut workspace, Move::ToolsPanel(ToolsPanelPosition::Left));
    moved(&mut workspace, Move::Browser(BrowserPosition::Bottom));
    let at = workspace.positions(Positions::default());
    assert_eq!(at, APP);
    assert_eq!(workspace.shown, shown);
}

/// A write puts the keys in `[layout]` and keeps the rest of the file, a key this build does
/// not know of the table and a value it does not read included.
#[test]
fn a_write_keeps_the_layout_table_and_the_rest() {
    let folder = Folder::new("workspace-layout-write");
    let file = folder.0.join("mine.toml");
    let own = "mood = \"calm\"\n[layout]\nbrowser = \"top\"\nsize = 3\n\
               [[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    std::fs::write(&file, own).unwrap();
    let side = [Move::ToolsPanel(ToolsPanelPosition::Left)];
    let wrote = files::write(&file, "mine", false, &side, &mut files::Kept::default());
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    let table: Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    assert_eq!(table["layout"]["tools_panel"].as_str(), Some("left"));
    // The value this build cannot read stays, the key it does not know too.
    assert_eq!(table["layout"]["browser"].as_str(), Some("top"));
    assert_eq!(table["layout"]["size"].as_integer(), Some(3));
    assert_eq!(table["mood"].as_str(), Some("calm"));
    let place = [Move::Browser(BrowserPosition::Bottom)];
    let kept = &mut files::Kept::default();
    files::write(&file, "mine", false, &place, kept).unwrap();
    let table: Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    assert_eq!(table["layout"]["browser"].as_str(), Some("bottom"));
    assert_eq!(table["layout"]["tools_panel"].as_str(), Some("left"));
}

/// A built-in's first write starts from its bundled file, so the positions it writes with a
/// move of one panel are the bundled other's; Restore deletes the file and the bundled
/// positions apply again.
#[test]
fn a_built_in_writes_its_bundled_positions_and_restore_brings_them_back() {
    let folder = Folder::new("workspace-layout-restore");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Browser(BrowserPosition::Bottom),
        Instant::now(),
    );
    files.flush();
    let file = folder.0.join("complete.toml");
    let table: Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    assert_eq!(table["layout"]["browser"].as_str(), Some("bottom"));
    assert_eq!(table["layout"]["tools_panel"].as_str(), Some("right"));
    let (read, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert_eq!(
        read.positions(Positions::default()).browser,
        BrowserPosition::Bottom
    );
    // Restore Defaults deletes the file: the bundled positions again, in memory too.
    let wrote = files::write(
        &file,
        COMPLETE,
        true,
        &[Move::Restore],
        &mut files::Kept::default(),
    );
    assert_eq!(wrote.unwrap(), files::Wrote::Deleted);
    assert!(!file.exists());
    moved(&mut workspace, Move::Restore);
    assert_eq!(
        workspace.positions(APP),
        Positions::default(),
        "the bundled file's keys, over the app-wide setting"
    );
}

/// A newer build's file takes the move in memory and is never written.
#[test]
fn a_newer_build_s_layout_is_never_written() {
    let folder = Folder::new("workspace-layout-newer");
    let newer = "version = 2\n[layout]\nbrowser = \"bottom\"\n[[tabs]]\nid = \"photos\"\n\
                 [order]\nphotos = [\"export\"]\n";
    let file = folder.0.join("complete.toml");
    std::fs::write(&file, newer).unwrap();
    let (mut workspace, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(workspace.newer);
    assert_eq!(
        workspace.layout.panels.browser,
        Some(BrowserPosition::Bottom)
    );
    let mut files = Files::new(folder.0.clone());
    let side = Move::ToolsPanel(ToolsPanelPosition::Left);
    move_in(&mut files, &mut workspace, side, Instant::now());
    files.flush();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}
