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

//! Where each workspace puts the Tools panel and the Browser (decision 96, The panels'
//! positions): laid out as a workspace is shown, changed in the workspace's file and never
//! in settings, over by `--conf`, and never moved there from settings.

use apertrust_ui::components::{
    BrowserBarAction, BrowserEdgeAction, BrowserPosition, ToolsPanelPosition,
};

use super::*;
use crate::testing::actions::registry;
use crate::testing::settings::Folder;
use crate::workspaces::Positions;

/// A person's own workspace `id`, in `folder`'s `workspaces`, with `layout` as its
/// `[layout]` table's lines.
fn own_workspace(folder: &Folder, id: &str, version: u32, layout: &str) {
    let files = folder.0.join("workspaces");
    std::fs::create_dir_all(&files).expect("made");
    let text = format!(
        "version = {version}\n{layout}\n[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"collections\", \"export\"]\n"
    );
    std::fs::write(files.join(format!("{id}.toml")), text).expect("written");
}

/// Runs the action `id` as a person's choice of its menu item does.
fn run(harness: &mut Harness<'_, Bench>, id: ActionId) {
    let ctx = harness.ctx.clone();
    let shell = &mut harness.state_mut().shell;
    let state = shell.state(&ctx, false, false);
    shell.run(id, &state, &ctx, &[]);
    harness.run();
}

/// Where the shell has the panels now.
fn at(harness: &Harness<'_, Bench>) -> (ToolsPanelPosition, BrowserPosition) {
    let shell = &harness.state().shell;
    (shell.panel_position, shell.browser.position)
}

/// Writes what the shell's workspaces have waiting, and what settings have, as the app does
/// when it ends.
fn kept(harness: &mut Harness<'_, Bench>) {
    let ctx = harness.ctx.clone();
    let bench = harness.state_mut();
    let settings = bench.shell.to_settings(&ctx);
    bench.keeper.frame(Instant::now(), &settings);
    bench.keeper.flush();
    bench.shell.workspace.files.write_now();
    bench.shell.workspace.files.wait();
}

/// The text of the workspace `id`'s file in `folder`.
fn file(folder: &Folder, id: &str) -> String {
    let file = folder.0.join("workspaces").join(format!("{id}.toml"));
    std::fs::read_to_string(file).unwrap_or_default()
}

/// The text of `settings.toml`, none where nothing was written.
fn settings_text(folder: &Folder) -> String {
    std::fs::read_to_string(folder.settings()).unwrap_or_default()
}

/// Choosing a workspace lays the Tools panel and the Browser out as its `[layout]` says and
/// leaves their sizes: the Tools panel's width, the Browser's columns and rows.
#[test]
fn switching_workspace_lays_out_its_panels() {
    let folder = Folder::new("panels-switching");
    own_workspace(
        &folder,
        "culling",
        1,
        "[layout]\ntools_panel = \"left\"\nbrowser = \"bottom\"",
    );
    let mut harness = bench_started_in(&folder, &[]);
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Right, BrowserPosition::Left)
    );
    let shell = &mut harness.state_mut().shell;
    (shell.panel_width, shell.browser.rows, shell.browser.columns) = (Some(333.0), 3, 4);
    run(&mut harness, actions::workspace("culling"));
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Left, BrowserPosition::Bottom)
    );
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.shown.id, "culling");
    assert_eq!(
        (shell.panel_width, shell.browser.rows, shell.browser.columns),
        (Some(333.0), 3, 4)
    );
    // Back in Complete, which the app ships with the Tools panel at the right.
    run(&mut harness, actions::workspace("complete"));
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Right, BrowserPosition::Left)
    );
    let shell = &harness.state().shell;
    assert_eq!(
        (shell.panel_width, shell.browser.rows, shell.browser.columns),
        (Some(333.0), 3, 4)
    );
}

/// Moving a panel from its menus writes the workspace shown, its file, and leaves
/// `settings.toml`'s positions as they were; resizing one still writes settings.
#[test]
fn moving_a_panel_writes_the_current_workspace() {
    let folder = Folder::new("panels-moving");
    let mut harness = bench_started_in(&folder, &[]);
    run(&mut harness, ActionId::BROWSER_POSITION[2]);
    run(&mut harness, ActionId::TOOLS_PANEL_POSITION[0]);
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Left, BrowserPosition::Bottom)
    );
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .shell
        .resize_browser(&ctx, BrowserEdgeAction::Resize(3));
    kept(&mut harness);
    let workspace = file(&folder, "complete");
    assert!(workspace.contains("browser = \"bottom\""), "{workspace}");
    assert!(workspace.contains("tools_panel = \"left\""), "{workspace}");
    let settings = settings_text(&folder);
    assert!(!settings.contains("position"), "{settings}");
    assert!(settings.contains("rows = 3"), "{settings}");
    // Read again, as the next start does.
    let again = bench_started_in(&folder, &[]);
    assert_eq!(
        at(&again),
        (ToolsPanelPosition::Left, BrowserPosition::Bottom)
    );
}

/// A workspace with no `[layout]` follows the app-wide settings: the positions of the
/// workspace left are not carried to it.
#[test]
fn a_workspace_without_layout_takes_the_app_wide_settings() {
    let folder = Folder::new("panels-app-wide");
    own_workspace(&folder, "plain", 1, "");
    own_workspace(
        &folder,
        "culling",
        1,
        "[layout]\ntools_panel = \"right\"\nbrowser = \"bottom\"",
    );
    own_workspace(&folder, "half", 1, "[layout]\nbrowser = \"left\"");
    let mut harness = bench_started_in(&folder, &[]);
    let app = Positions {
        tools_panel: ToolsPanelPosition::Left,
        browser: BrowserPosition::Right,
    };
    harness
        .state_mut()
        .shell
        .workspace
        .workspaces
        .set_app_wide(app);
    run(&mut harness, actions::workspace("culling"));
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Right, BrowserPosition::Bottom)
    );
    run(&mut harness, actions::workspace("plain"));
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Left, BrowserPosition::Right)
    );
    // A key alone overrides its own setting.
    run(&mut harness, actions::workspace("half"));
    assert_eq!(
        at(&harness),
        (ToolsPanelPosition::Left, BrowserPosition::Left)
    );
}

/// `--conf` setting a position holds it over every workspace, the items disabled and
/// running one changing nothing, nothing written.
#[test]
fn conf_overrides_every_workspace_s_layout() {
    let folder = Folder::new("panels-conf");
    own_workspace(
        &folder,
        "culling",
        1,
        "[layout]\ntools_panel = \"right\"\nbrowser = \"right\"",
    );
    let given = ["tools_panel.position=left", "browser.position=bottom"];
    let mut harness = bench_started_in(&folder, &given);
    let held = (ToolsPanelPosition::Left, BrowserPosition::Bottom);
    assert_eq!(at(&harness), held);
    run(&mut harness, actions::workspace("culling"));
    assert_eq!(at(&harness), held);
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let items = ActionId::BROWSER_POSITION
        .into_iter()
        .chain(ActionId::TOOLS_PANEL_POSITION);
    for id in items {
        assert!(!registry().action(id).unwrap().enabled(&state), "{}", id.0);
        let why = actions::why_unavailable(id, &state);
        assert_eq!(why, Some(actions::SET_BY_CONF), "{}", id.0);
    }
    run(&mut harness, ActionId::BROWSER_POSITION[0]);
    run(&mut harness, ActionId::TOOLS_PANEL_POSITION[1]);
    // The browser bar's own menu runs the same intent, which `--conf` holds too.
    let bar = actions::Intent::BrowserBar(BrowserBarAction::Position(BrowserPosition::Right));
    harness.state_mut().shell.apply(bar, &ctx, &[]);
    assert_eq!(at(&harness), held);
    assert_eq!(
        harness.state().shell.workspace.files.pending_workspaces(),
        0
    );
}

/// A newer build's file takes the move for the session and is never written.
#[test]
fn a_newer_build_s_workspace_keeps_its_layout_unwritten() {
    let folder = Folder::new("panels-newer");
    own_workspace(&folder, "later", 2, "[layout]\nbrowser = \"left\"");
    let before = file(&folder, "later");
    let mut harness = bench_started_in(&folder, &[]);
    run(&mut harness, actions::workspace("later"));
    run(&mut harness, ActionId::BROWSER_POSITION[2]);
    assert_eq!(at(&harness).1, BrowserPosition::Bottom);
    assert_eq!(
        harness.state().shell.workspace.files.pending_workspaces(),
        0
    );
    kept(&mut harness);
    assert_eq!(file(&folder, "later"), before);
}
