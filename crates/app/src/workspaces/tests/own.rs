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

//! A person's own workspaces made, copied, renamed and deleted: their names and ids, the
//! list, and the files.

use super::*;

/// A new workspace as the window makes it, on the Complete's panels.
fn started(name: &str) -> Layout {
    Layout::started(name, "New tab", Panels::default())
}

/// The workspaces read from `folder`, with a person's own workspace `name` added, and the
/// operation that added it.
fn added(folder: &Folder, name: &str) -> (Workspaces, Op) {
    let (mut workspaces, _) = Workspaces::read(Some(&folder.0));
    let id = workspaces.unused_id(name, None);
    let op = Op::Add {
        id,
        layout: started(name),
    };
    assert!(workspaces.apply(&op));
    (workspaces, op)
}

#[test]
fn a_name_is_offered_numbered_where_it_is_taken() {
    let taken = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(free_name("New workspace", &[]), "New workspace");
    let some = taken(&["New workspace"]);
    assert_eq!(free_name("New workspace", &some), "New workspace 2");
    let more = taken(&["New workspace", "New workspace 2", "New workspace 4"]);
    assert_eq!(free_name("New workspace", &more), "New workspace 3");
    let copies = taken(&["Wedding copy", "Wedding copy 2"]);
    assert_eq!(free_name("Wedding copy", &copies), "Wedding copy 3");
}

#[test]
fn an_id_comes_from_the_name_by_the_id_rules_and_is_never_taken() {
    let folder = Folder::new("workspace-ids");
    let (mut workspaces, _) = Workspaces::read(Some(&folder.0));
    let id = workspaces.unused_id("  My  Wedding: Day 1! ", None);
    assert_eq!(id, "my-wedding-day-1");
    assert!(valid_id(&id));
    // A name with no letter of the ids' alphabet still has one.
    assert_eq!(workspaces.unused_id("Весілля", None), "workspace");
    // The workspace being renamed gives its own id up.
    assert_eq!(
        workspaces.unused_id("Complete", Some("complete")),
        "complete"
    );
    // A built-in's id, and an own workspace's, are taken.
    assert_eq!(workspaces.unused_id("Complete", None), "complete-2");
    let op = Op::Add {
        id: id.clone(),
        layout: started("My Wedding Day 1"),
    };
    assert!(workspaces.apply(&op));
    assert_eq!(
        workspaces.unused_id("my wedding day 1", None),
        format!("{id}-2")
    );
    // A file no workspace was read from, here one listing no tab, is taken too.
    std::fs::write(folder.0.join("odd.toml"), "name = \"Odd\"\n").expect("a file");
    let (workspaces, warnings) = Workspaces::read(Some(&folder.0));
    assert!(!warnings.is_empty());
    assert_eq!(workspaces.unused_id("Odd", None), "odd-2");
}

#[test]
fn a_new_workspace_keeps_collections_export_and_one_empty_tab() {
    let folder = Folder::new("workspace-started");
    let (workspaces, _) = added(&folder, "Culling");
    let (workspace, warnings) = workspaces.open("culling");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!workspace.builtin);
    let tabs: Vec<_> = workspace.tabs().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(tabs, ["photos", "tab-1"]);
    let photos = shown_tab(&workspace, "photos");
    assert_eq!(photos.pinned, ["collections"]);
    assert_eq!(photos.order, ["export"]);
    let new_tab = shown_tab(&workspace, "tab-1");
    assert_eq!(new_tab.tools().count(), 0);
    assert_eq!(new_tab.icon, Icon::Sliders);
    assert_eq!(new_tab.title, Title::Own("New tab".to_owned()));
    // Every other tool is hidden, Simple tools aside which does not exist yet.
    let known = known();
    assert_eq!(workspace.shown.hidden.len(), known.len() - 2);
    holds_the_invariants(&workspace.shown, &known);
}

#[test]
fn a_new_workspace_takes_the_panels_it_was_given() {
    let panels = Panels {
        tools_panel: Some(ToolsPanelPosition::Left),
        browser: Some(BrowserPosition::Bottom),
    };
    let layout = Layout::started("Culling", "New tab", panels);
    assert_eq!(layout.panels, panels);
}

#[test]
fn the_list_keeps_built_in_workspaces_first_and_the_rest_by_name() {
    let folder = Folder::new("workspace-order");
    let (mut workspaces, _) = Workspaces::read(Some(&folder.0));
    for name in ["Zebra", "apple", "Mango"] {
        let id = workspaces.unused_id(name, None);
        let layout = started(name);
        assert!(workspaces.apply(&Op::Add { id, layout }));
    }
    let ids: Vec<_> = workspaces.listed().iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["complete", "essentials", "apple", "mango", "zebra"]);
    let rename = Op::Rename {
        from: "zebra".into(),
        to: "ant".into(),
        name: "Ant".into(),
    };
    assert!(workspaces.apply(&rename));
    let ids: Vec<_> = workspaces.listed().iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["complete", "essentials", "ant", "apple", "mango"]);
}

#[test]
fn a_built_in_workspace_is_never_renamed_or_deleted() {
    let mut workspaces = Workspaces::builtin();
    let rename = Op::Rename {
        from: COMPLETE.into(),
        to: "mine".into(),
        name: "Mine".into(),
    };
    assert!(!workspaces.apply(&rename));
    assert!(!workspaces.apply(&Op::Delete {
        id: COMPLETE.into()
    }));
    assert_eq!(workspaces, Workspaces::builtin());
}

#[test]
fn a_copy_holds_the_workspace_as_arranged_with_its_edits() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, Move::Hide { tool: "grain" });
    let pin = Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    moved(&mut workspace, pin);
    let layout = workspace.copied("Complete copy");
    assert_eq!(layout.name.as_deref(), Some("Complete copy"));
    let mut workspaces = Workspaces::builtin();
    let op = Op::Add {
        id: "default-copy".into(),
        layout,
    };
    assert!(workspaces.apply(&op));
    let (copy, warnings) = workspaces.open("default-copy");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(copy.shown, workspace.shown);
    assert_eq!(copy.layout.panels, workspace.layout.panels);
    assert!(!copy.builtin);
}

#[test]
fn files_are_made_renamed_and_deleted_at_once() {
    let folder = Folder::new("workspace-files");
    let (_, add) = added(&folder, "Culling");
    let mut files = Files::new(folder.0.clone());
    files.operate(Ticket::next(), &add);
    files.wait();
    let file = folder.0.join("culling.toml");
    assert!(file.exists());
    // Read back as the person's own, named as typed.
    let (workspaces, warnings) = Workspaces::read(Some(&folder.0));
    assert!(warnings.is_empty(), "{warnings:?}");
    let listed = workspaces.listed().iter().find(|l| l.id == "culling");
    assert_eq!(
        listed.expect("listed").layout.name.as_deref(),
        Some("Culling")
    );
    // Renamed, the file moves to the new id with the new name, and the old one is gone.
    let rename = Op::Rename {
        from: "culling".into(),
        to: "selects".into(),
        name: "Selects".into(),
    };
    files.operate(Ticket::next(), &rename);
    files.wait();
    assert!(!file.exists());
    assert_eq!(folder.files(), ["selects.toml"]);
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    let listed = workspaces.listed().iter().find(|l| l.id == "selects");
    assert_eq!(
        listed.expect("listed").layout.name.as_deref(),
        Some("Selects")
    );
    files.operate(
        Ticket::next(),
        &Op::Delete {
            id: "selects".into(),
        },
    );
    files.wait();
    assert_eq!(folder.files(), Vec::<String>::new());
}

#[test]
fn a_rename_that_keeps_the_id_writes_the_name_in_the_same_file() {
    let folder = Folder::new("workspace-rename-same-id");
    let (workspaces, add) = added(&folder, "Street");
    let mut files = Files::new(folder.0.clone());
    files.operate(Ticket::next(), &add);
    let (mut workspace, _) = workspaces.open("street");
    for name in ["STREET", "Street!"] {
        files.operate(
            Ticket::next(),
            &Op::Rename {
                from: "street".into(),
                to: "street".into(),
                name: name.into(),
            },
        );
        files.wait();
        assert_eq!(folder.files(), ["street.toml"]);
        assert_eq!(written(&folder, "street").name.as_deref(), Some(name));
    }
    // A move after it goes to the same file and keeps the name.
    let now = Instant::now();
    let add = Move::Add {
        tool: "metadata",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut workspace, add, now);
    let pin = Move::Pin {
        tool: "metadata",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut workspace, pin, now);
    files.save();
    let layout = written(&folder, "street");
    assert_eq!(layout.name.as_deref(), Some("Street!"));
    assert!(layout.pinned["photos"].iter().any(|t| t == "metadata"));
}

#[test]
fn moves_waiting_are_written_before_a_rename_moves_the_file() {
    let folder = Folder::new("workspace-rename-moves");
    let (workspaces, add) = added(&folder, "Culling");
    let mut files = Files::new(folder.0.clone());
    files.operate(Ticket::next(), &add);
    let (mut workspace, _) = workspaces.open("culling");
    let now = Instant::now();
    let add = Move::Add {
        tool: "metadata",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut workspace, add, now);
    let pin = Move::Pin {
        tool: "metadata",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut workspace, pin, now);
    files.operate(
        Ticket::next(),
        &Op::Rename {
            from: "culling".into(),
            to: "selects".into(),
            name: "Selects".into(),
        },
    );
    files.wait();
    let layout = written(&folder, "selects");
    assert_eq!(layout.name.as_deref(), Some("Selects"));
    assert!(layout.pinned["photos"].iter().any(|t| t == "metadata"));
    assert!(!folder.0.join("culling.toml").exists());
}

#[test]
fn an_operation_never_overwrites_a_file_or_touches_a_newer_one() {
    let folder = Folder::new("workspace-never");
    let mut files = Files::new(folder.0.clone());
    let (_, add) = added(&folder, "Culling");
    // A file there already, whatever it holds, stays as it is.
    std::fs::write(folder.0.join("culling.toml"), "mine = 1\n").expect("a file");
    files.operate(Ticket::next(), &add);
    files.wait();
    let held = std::fs::read_to_string(folder.0.join("culling.toml")).expect("read");
    assert_eq!(held, "mine = 1\n");
    // A newer build's is neither renamed nor deleted.
    let newer = "version = 99\nname = \"Later\"\n[[tabs]]\nid = \"adjust\"\n";
    std::fs::write(folder.0.join("later.toml"), newer).expect("a file");
    files.operate(
        Ticket::next(),
        &Op::Rename {
            from: "later".into(),
            to: "earlier".into(),
            name: "Earlier".into(),
        },
    );
    files.operate(Ticket::next(), &Op::Delete { id: "later".into() });
    files.wait();
    assert_eq!(
        std::fs::read_to_string(folder.0.join("later.toml")).expect("read"),
        newer
    );
    assert!(!folder.0.join("earlier.toml").exists());
}
