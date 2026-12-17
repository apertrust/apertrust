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

//! A workspace's switch, Main controls first (decision 152): the key as a file holds it,
//! the built-ins' values, and what each way of making a workspace does with it.

use super::*;
use crate::workspaces::share::import;

/// The tabs every file below needs, to read as a workspace.
const TABS: &str = "tabs = [{ id = \"photos\" }]\n";

/// A person's own workspace `name` among `workspaces`, from a new one, shown.
fn own_in(workspaces: &mut Workspaces, name: &str) -> Workspace {
    let id = workspaces.unused_id(name, None);
    let layout = Layout::started(name, "New tab", Panels::default());
    assert!(workspaces.apply(&Op::Add {
        id: id.clone(),
        layout
    }));
    workspaces.open(&id).0
}

#[test]
fn the_key_is_read_and_a_file_without_it_reads_off() {
    let on = parsed(&format!("main_controls_first = true\n{TABS}"));
    assert!(on.main_controls_first);
    let off = parsed(&format!("main_controls_first = false\n{TABS}"));
    assert!(!off.main_controls_first);
    // A missing key is off, with no warning, and the version is still 1.
    let (missing, warnings) = Layout::parse(TABS).expect("a workspace");
    assert!(!missing.main_controls_first);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(missing.version, VERSION);
    // A value that is no true or false reads as off, with a warning.
    let (odd, warnings) =
        Layout::parse(&format!("main_controls_first = \"yes\"\n{TABS}")).expect("a workspace");
    assert!(!odd.main_controls_first);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn the_key_is_written_and_the_version_stays() {
    for on in [true, false] {
        let mut layout = default_layout();
        layout.main_controls_first = on;
        let table = layout.table();
        assert_eq!(
            table.get("main_controls_first").and_then(Value::as_bool),
            Some(on)
        );
        assert_eq!(table.get("version").and_then(Value::as_integer), Some(1));
        let text = toml::to_string_pretty(&table).expect("a table");
        assert_eq!(parsed(&text).main_controls_first, on);
    }
}

#[test]
fn the_built_ins_are_essentials_on_and_complete_off() {
    let workspaces = Workspaces::builtin();
    assert!(workspaces.open(ESSENTIALS).0.main_controls_first());
    assert!(!workspaces.open(COMPLETE).0.main_controls_first());
    assert!(!Workspace::builtin_complete().main_controls_first());
}

/// A built-in's value is fixed: a changed copy in the user data folder that leaves the key
/// out, or says the other, is read at its bundled value, and so is what a write keeps.
#[test]
fn a_changed_copy_of_a_built_in_keeps_its_value() {
    let folder = Folder::new("workspace-main-controls-built-in");
    let text = format!("main_controls_first = false\n{TABS}");
    std::fs::write(folder.0.join("essentials.toml"), text).expect("a file");
    let text = format!("main_controls_first = true\n{TABS}");
    std::fs::write(folder.0.join("complete.toml"), text).expect("a file");
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    assert!(workspaces.open(ESSENTIALS).0.main_controls_first());
    assert!(!workspaces.open(COMPLETE).0.main_controls_first());
    // A write of a move keeps it, whatever the file said.
    let mut files = Files::new(folder.0.clone());
    let mut workspace = workspaces.open(ESSENTIALS).0;
    let add = Move::Add {
        tool: "exposure",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut workspace, add, Instant::now());
    files.write_now();
    files.wait();
    assert!(written(&folder, ESSENTIALS).main_controls_first);
}

#[test]
fn a_built_in_s_switch_cannot_be_moved() {
    let mut workspace = Workspaces::builtin().open(ESSENTIALS).0;
    assert!(!workspace.apply(&Move::MainControlsFirst(false)));
    assert!(workspace.main_controls_first());
}

/// A person's own workspace takes it either way, and its file holds it: a move is written
/// whole through the writer, as the window's Done does.
#[test]
fn an_own_workspace_s_switch_is_written() {
    let folder = Folder::new("workspace-main-controls-own");
    let layout = Layout::started("Street", "New tab", Panels::default());
    let text = toml::to_string_pretty(&layout.table()).expect("a table");
    std::fs::write(folder.0.join("street.toml"), text).expect("a file");
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    let mut workspace = workspaces.open("street").0;
    assert!(!workspace.main_controls_first());
    let mut files = Files::new(folder.0.clone());
    let now = Instant::now();
    move_in(
        &mut files,
        &mut workspace,
        Move::MainControlsFirst(true),
        now,
    );
    assert!(workspace.main_controls_first());
    files.write_now();
    files.wait();
    let text = std::fs::read_to_string(folder.0.join("street.toml")).expect("written");
    assert!(text.contains("main_controls_first = true"), "{text}");
    // Turned off again, the file says so.
    move_in(
        &mut files,
        &mut workspace,
        Move::MainControlsFirst(false),
        now,
    );
    files.write_now();
    files.wait();
    assert!(!written(&folder, "street").main_controls_first);
}

#[test]
fn a_new_workspace_starts_off() {
    let layout = Layout::started("Street", "New tab", Panels::default());
    assert!(!layout.main_controls_first);
}

/// A copy keeps it, a built-in's too, and an export carries it for an import to read, a
/// built-in's included.
#[test]
fn a_copy_an_export_and_an_import_keep_it() {
    let mut workspaces = Workspaces::builtin();
    let essentials = workspaces.open(ESSENTIALS).0;
    assert!(essentials.copied("Essentials copy").main_controls_first);
    let complete = workspaces.open(COMPLETE).0;
    assert!(!complete.copied("Complete copy").main_controls_first);
    let mut street = own_in(&mut workspaces, "Street");
    moved(&mut street, Move::MainControlsFirst(true));
    assert!(street.copied("Street copy").main_controls_first);
    for (workspace, name, on) in [
        (&street, "Street", true),
        (&essentials, "Essentials", true),
        (&complete, "Complete", false),
    ] {
        let text = workspace.exported(name);
        let imported = import(text.as_bytes()).expect("a workspace");
        assert_eq!(imported.layout.main_controls_first, on, "{name}: {text}");
        let mut elsewhere = Workspaces::builtin();
        let op = elsewhere.imported(imported.layout, "file", &[]);
        assert!(elsewhere.apply(&op));
        let Op::Add { id, .. } = op else {
            panic!("an addition");
        };
        assert_eq!(elsewhere.open(&id).0.main_controls_first(), on, "{name}");
    }
}
