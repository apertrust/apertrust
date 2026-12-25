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

//! A workspace exported and imported: what the file holds, what it is refused for, the
//! tools it names that this build lacks, and the name and id it comes in under.

use super::*;
use crate::workspaces::share::{Imported, file_name, import, tool_name};

/// `exported`, imported into `workspaces` as the app does, and opened: the workspace the
/// window then shows, and the tools left out.
fn imported_into(
    workspaces: &mut Workspaces,
    text: &str,
    taken: &[String],
) -> (Workspace, Vec<String>) {
    let Imported { layout, left_out } = import(text.as_bytes()).expect("a workspace");
    let op = workspaces.imported(layout, "street", taken);
    assert!(workspaces.apply(&op));
    let Op::Add { id, .. } = op else {
        panic!("an addition");
    };
    (workspaces.open(&id).0, left_out)
}

/// A person's own workspace `name`, read from a folder, arranged as the window can.
fn own(folder: &Folder, name: &str) -> (Workspaces, Workspace) {
    let (mut workspaces, _) = Workspaces::read(Some(&folder.0));
    let id = workspaces.unused_id(name, None);
    let layout = Layout::started(name, "New tab", Panels::default());
    assert!(workspaces.apply(&Op::Add {
        id: id.clone(),
        layout
    }));
    let mut workspace = workspaces.open(&id).0;
    let add = Move::Add {
        tool: "exposure",
        tab: "tab-1".to_owned(),
    };
    moved(&mut workspace, add);
    moved(&mut workspace, Move::Browser(BrowserPosition::Bottom));
    (workspaces, workspace)
}

fn names(workspaces: &Workspaces) -> Vec<String> {
    let name = |listed: &Listed| match listed.name() {
        Title::Message(id) => id,
        Title::Own(name) => name,
    };
    workspaces.listed().iter().map(name).collect()
}

#[test]
fn an_own_workspace_exports_and_imports_as_it_is_with_its_edits() {
    let folder = Folder::new("workspace-share-own");
    let (_, mut workspace) = own(&folder, "Street");
    // An edit not yet done to a workspace whose file has none of it.
    let pin = Move::Pin {
        tool: "exposure",
        tab: "tab-1".to_owned(),
    };
    moved(&mut workspace, pin);
    let text = workspace.exported("Street");
    let mut elsewhere = Workspaces::builtin();
    let (back, left_out) = imported_into(&mut elsewhere, &text, &["Street".to_owned()]);
    assert!(left_out.is_empty());
    assert_eq!(back.shown.tabs, workspace.shown.tabs);
    assert_eq!(back.shown.hidden, workspace.shown.hidden);
    assert_eq!(back.shown.toolbar, workspace.shown.toolbar);
    assert_eq!(back.layout.panels, workspace.layout.panels);
    assert_eq!(
        back.layout.panels.browser,
        Some(BrowserPosition::Bottom),
        "the panels' places travel"
    );
    assert!(back.shown.hidden.contains(&"grain"));
    assert!(!back.builtin && back.file && !back.newer);
}

#[test]
fn a_built_in_workspace_exports_a_copy_that_names_itself_and_stands_alone() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, Move::Hide { tool: "grain" });
    let text = workspace.exported("Complete");
    let layout = parsed(&text);
    assert_eq!(layout.name.as_deref(), Some("Complete"));
    assert_eq!(layout.toolbar.as_ref(), Some(&workspace.shown.toolbar));
    assert_eq!(layout.version, VERSION);
    // Where it is imported, "Complete" is a built-in's name, so it comes in numbered.
    let mut elsewhere = Workspaces::builtin();
    let taken = names_shown(&elsewhere);
    let (back, _) = imported_into(&mut elsewhere, &text, &taken);
    assert_eq!(back.layout.name.as_deref(), Some("Complete 2"));
    assert_eq!(back.id, "complete-2");
    assert_eq!(back.shown.tabs, workspace.shown.tabs);
    assert_eq!(back.shown.toolbar, workspace.shown.toolbar);
    assert!(!back.builtin);
}

/// The names the window shows for `workspaces`, a built-in's as its English message says.
fn names_shown(workspaces: &Workspaces) -> Vec<String> {
    names(workspaces)
        .into_iter()
        .map(|name| match name.strip_prefix("workspace-") {
            Some(id) => id[..1].to_uppercase() + &id[1..],
            None => name,
        })
        .collect()
}

#[test]
fn a_file_that_is_no_workspace_is_refused_and_says_why() {
    assert_eq!(
        import(&[0xff, 0xfe, 0x00]),
        Err(Refused::Damaged("not UTF-8".into()))
    );
    assert!(matches!(
        import(b"name = \"Oops"),
        Err(Refused::Damaged(why)) if !why.is_empty()
    ));
    assert_eq!(import(b"name = \"Odd\"\n"), Err(Refused::NoTab));
    let hidden_only = "[[tabs]]\nid = \"hidden\"\n";
    assert_eq!(import(hidden_only.as_bytes()), Err(Refused::NoTab));
}

#[test]
fn tools_this_build_lacks_stay_out_and_are_named_once_in_order() {
    let text = r#"
name = "Street"
hidden = ["chromatic_aberrations", "grain", "retouch_pro"]

[[tabs]]
id = "adjust"

[[tabs]]
id = "photos"

[pinned]
adjust = ["exposure", "retouch_pro"]
photos = ["collections"]

[order]
adjust = ["chromatic_aberrations", "tones"]
# A list for a tab the file does not declare is read by nothing.
nowhere = ["ghost"]
"#;
    let imported = import(text.as_bytes()).expect("a workspace");
    assert_eq!(imported.left_out, ["retouch_pro", "chromatic_aberrations"]);
    let mut workspaces = Workspaces::builtin();
    let (back, left_out) = imported_into(&mut workspaces, text, &[]);
    assert_eq!(left_out, imported.left_out);
    // Shown nowhere, as `resolve` leaves them out, but kept in the file's lists.
    let shown: Vec<&str> = back.shown.tabs.iter().flat_map(Tab::tools).collect();
    assert!(!shown.contains(&"retouch_pro") && !shown.contains(&"chromatic_aberrations"));
    assert!(
        back.layout
            .hidden
            .iter()
            .any(|id| id == "chromatic_aberrations")
    );
    // A tool the file does not mention follows `seen`: it lists none, so the defaults
    // place it where its default tab is, and none is missing.
    let all: Vec<&str> = back.shown.tabs.iter().flat_map(Tab::tools).collect();
    assert!(all.contains(&"exposure") && all.contains(&"collections"));
    // The Import sheet's tool is this build's, never reported as lacking.
    let sheet = "[[tabs]]\nid = \"adjust\"\n[order]\nadjust = [\"import\"]\n";
    assert!(
        import(sheet.as_bytes())
            .expect("a workspace")
            .left_out
            .is_empty()
    );
}

#[test]
fn an_unknown_tool_is_named_by_its_id_as_words() {
    assert_eq!(tool_name("chromatic_aberrations"), "Chromatic aberrations");
    assert_eq!(tool_name("retouch"), "Retouch");
    assert_eq!(tool_name("colour-zones"), "Colour zones");
    assert_eq!(tool_name("  "), "");
}

#[test]
fn an_imported_workspace_takes_a_free_name_and_a_fresh_id() {
    let folder = Folder::new("workspace-share-names");
    let (mut workspaces, workspace) = own(&folder, "Street");
    let text = workspace.exported("Street");
    let mut shown = names_shown(&workspaces);
    // The same workspace again: "Street" is taken.
    let (second, _) = imported_into(&mut workspaces, &text, &shown);
    assert_eq!(second.layout.name.as_deref(), Some("Street 2"));
    assert_eq!(second.id, "street-2");
    shown = names_shown(&workspaces);
    let (third, _) = imported_into(&mut workspaces, &text, &shown);
    assert_eq!(third.layout.name.as_deref(), Some("Street 3"));
    assert_eq!(third.id, "street-3");
    // A file of the folder no workspace was read from keeps its id out of reach.
    std::fs::write(folder.0.join("odd.toml"), "name = \"Odd\"\n").expect("a file");
    let (again, _) = Workspaces::read(Some(&folder.0));
    let nameless = "[[tabs]]\nid = \"adjust\"\n";
    let imported = import(nameless.as_bytes()).expect("a workspace");
    let op = again.imported(imported.layout, "Odd", &[]);
    let Op::Add { id, layout } = &op else {
        panic!("an addition");
    };
    assert_eq!(
        (id.as_str(), layout.name.as_deref()),
        ("odd-2", Some("Odd"))
    );
    // With no name in the file or its name, "workspace".
    let imported = import(nameless.as_bytes()).expect("a workspace");
    let op = again.imported(imported.layout, " ", &[]);
    let Op::Add { layout, .. } = op else {
        panic!("an addition");
    };
    assert_eq!(layout.name.as_deref(), Some("workspace"));
}

#[test]
fn a_file_name_offers_the_name_with_what_file_names_cannot_hold_replaced() {
    assert_eq!(file_name("Street"), "Street.toml");
    assert_eq!(file_name("Весілля 2"), "Весілля 2.toml");
    assert_eq!(file_name("a/b\\c: d?"), "a-b-c- d-.toml");
    assert_eq!(file_name(" .. "), "workspace.toml");
    assert_eq!(file_name(""), "workspace.toml");
}

#[test]
fn a_newer_builds_file_is_refused_so_none_is_made_that_could_not_be_changed() {
    let text = "version = 99\nname = \"Later\"\nfuture = 1\n[[tabs]]\nid = \"adjust\"\n";
    assert_eq!(import(text.as_bytes()), Err(Refused::Newer));
    // This build's own version, and a file naming none, are taken.
    let now = format!("version = {VERSION}\n[[tabs]]\nid = \"adjust\"\n");
    assert!(import(now.as_bytes()).is_ok());
}

#[test]
fn a_very_long_name_is_cut_and_makes_an_id_a_file_can_have() {
    let text = format!(
        "name = \"{}\"\n[[tabs]]\nid = \"adjust\"\n",
        "Street walks ".repeat(80)
    );
    let workspaces = Workspaces::builtin();
    let imported = import(text.as_bytes()).expect("a workspace");
    let Op::Add { id, layout } = workspaces.imported(imported.layout, "x", &[]) else {
        panic!("an addition");
    };
    let name = layout.name.expect("a name");
    assert!(name.chars().count() <= 64 && !name.ends_with(' '), "{name}");
    assert!(
        id.len() <= 64 && valid_id(&id) && !id.ends_with('-'),
        "{id}"
    );
    // A name of letters the ids' alphabet has none of, and one with a hyphen at the cut.
    let latin = format!("{}-{}", "a".repeat(63), "b".repeat(300));
    let Op::Add { id, .. } =
        workspaces.imported(Layout::started(&latin, "t", Panels::default()), "x", &[])
    else {
        panic!("an addition");
    };
    assert!(
        id.len() <= 64 && valid_id(&id) && !id.ends_with('-'),
        "{id}"
    );
}
