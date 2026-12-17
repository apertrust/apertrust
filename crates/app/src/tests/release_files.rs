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

//! The files a user keeps, as each release wrote them (decision 148): every folder of
//! `tests/fixtures/releases` is read by this build without a warning, every tool id in
//! it is one this build knows, and a write keeps what the file held, a key no build knows
//! included.

use std::path::{Path, PathBuf};

use apertrust_base::settings::FileStorage;
use apertrust_engine::sidecar;

use crate::recents::Recents;
use crate::settings::Keeper;
use crate::testing::settings::Folder;
use crate::workspaces;

/// The release folders, each with its name.
fn releases() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/releases");
    let mut found: Vec<_> = std::fs::read_dir(root)
        .expect("the fixtures folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_dir())
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                path,
            )
        })
        .collect();
    found.sort();
    assert!(!found.is_empty(), "no release fixtures");
    found
}

/// A copy of `release` in a folder of its own, since reading may set a file aside and
/// a write changes it.
fn copy(kind: &str, name: &str, release: &Path) -> Folder {
    let folder = Folder::new(&format!("release-{kind}-{name}"));
    for from in files(release) {
        let to = folder.0.join(from.strip_prefix(release).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&from, &to).unwrap();
    }
    folder
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The workspace ids a release's files may name: the built-in ones and its own workspaces'.
fn workspace_ids(release: &Path) -> Vec<String> {
    let own = files(&release.join("workspaces"));
    let own = own
        .iter()
        .filter_map(|file| Some(file.file_stem()?.to_string_lossy().into_owned()));
    (workspaces::builtin_ids().map(str::to_owned))
        .chain(own)
        .collect()
}

fn table(path: &Path) -> toml::Table {
    std::fs::read_to_string(path).unwrap().parse().unwrap()
}

#[test]
fn settings_read_without_a_warning_and_a_write_keeps_the_rest() {
    for (name, release) in releases() {
        let Some(file) = Some(release.join("settings.toml")).filter(|f| f.exists()) else {
            continue;
        };
        let folder = copy("settings", &name, &release);
        // Opened as the app opens them, so what the app itself cannot use is a warning too.
        let (mut keeper, _) = Keeper::open(Box::new(FileStorage::new(folder.settings())));
        assert_eq!(keeper.warnings(), Vec::<String>::new(), "{name}");
        // The file reads a workspace id as text and a `[tools.<id>]` table as unknown data, so
        // a rename that left either behind is no warning: they are checked here.
        let before = table(&file);
        if let Some(workspace) = before.get("workspace").and_then(toml::Value::as_str) {
            assert!(
                workspace_ids(&release).iter().any(|id| id == workspace),
                "{name}: workspace = {workspace}, a workspace no build knows"
            );
        }
        let tools = workspaces::known();
        let own = before.get("tools").and_then(toml::Value::as_table);
        for tool in own.into_iter().flatten().map(|(tool, _)| tool) {
            assert!(
                tools.contains(&tool.as_str()),
                "{name}: [tools.{tool}], a tool no build knows"
            );
        }
        let budget = apertrust_engine::settings::registry::ENGINE_MEMORY_BUDGET;
        assert!(keeper.set_text(&budget, "8192"), "{name}");
        keeper.flush();
        let mut after = table(&folder.settings());
        assert_eq!(
            after["engine"]["memory_budget"].as_integer(),
            Some(8192),
            "{name}"
        );
        assert!(after.get("version").unwrap().as_integer() >= before["version"].as_integer());
        after["engine"]["memory_budget"] = before["engine"]["memory_budget"].clone();
        after["version"] = before["version"].clone();
        assert_eq!(
            after, before,
            "{name}: a write changed more than the setting"
        );
    }
}

#[test]
fn state_reads_without_a_warning_and_a_write_keeps_the_rest() {
    for (name, release) in releases() {
        let Some(file) = Some(release.join("state.toml")).filter(|f| f.exists()) else {
            continue;
        };
        let folder = copy("state", &name, &release);
        let path = folder.0.join("state.toml");
        let (mut recents, warnings) = Recents::open(path.clone(), Vec::new);
        assert_eq!(warnings, Vec::<String>::new(), "{name}");
        assert_eq!(
            recents.entries().count(),
            table(&file)["recent"].as_array().unwrap().len()
        );
        // The keys of `[tab]` are workspaces: a built-in's or one of the release's own.
        let known = workspace_ids(&release);
        for workspace in table(&file)["tab"]
            .as_table()
            .into_iter()
            .flatten()
            .map(|(k, _)| k)
        {
            assert!(
                known.contains(workspace),
                "{name}: [tab] holds {workspace}, a workspace no build knows"
            );
        }
        recents.set_grid(false);
        recents.flush();
        let (before, mut after) = (table(&file), table(&path));
        assert_eq!(after["browser"]["grid"].as_bool(), Some(false), "{name}");
        after["browser"]["grid"] = before["browser"]["grid"].clone();
        assert_eq!(after, before, "{name}: a write changed more than Grid");
    }
}

/// Whether `new` still holds all of `old`: scalars and tables of tabs the same, a table each
/// of its keys, an empty table may go. A list of ids keeps its ids, a newer build adding the
/// tools it knows; the lists a person arranges (`order`, `pinned`, `toolbar`) keep them in
/// the order they had.
fn survives(old: &toml::Value, new: &toml::Value, ordered: bool) -> bool {
    use toml::Value::{Array, Table};
    match (old, new) {
        (Table(old), Table(new)) => old.iter().all(|(key, old)| {
            let ordered = ordered || matches!(key.as_str(), "order" | "pinned" | "toolbar");
            new.get(key)
                .map_or(is_empty(old), |new| survives(old, new, ordered))
        }),
        (Array(old), Array(new)) if old.iter().all(toml::Value::is_str) && ordered => {
            let mut rest = new.iter();
            old.iter().all(|id| rest.any(|kept| kept == id))
        }
        (Array(old), Array(new)) if old.iter().all(toml::Value::is_str) => {
            old.iter().all(|id| new.contains(id))
        }
        _ => old == new,
    }
}

fn is_empty(value: &toml::Value) -> bool {
    value.as_table().is_some_and(toml::Table::is_empty)
}

#[test]
fn survives_holds_the_order_of_arranged_lists() {
    let table = |text: &str| -> toml::Value { text.parse::<toml::Table>().unwrap().into() };
    let old = table("hidden = [\"a\", \"b\"]\n[order]\nadjust = [\"x\", \"y\", \"z\"]\n");
    // A tool added in the middle, and the sets read in any order: kept.
    let added =
        table("hidden = [\"b\", \"a\"]\n[order]\nadjust = [\"x\", \"new\", \"y\", \"z\"]\n");
    assert!(survives(&old, &added, false));
    // Two ids swapped, or one lost: not.
    let swapped = table("hidden = [\"a\", \"b\"]\n[order]\nadjust = [\"y\", \"x\", \"z\"]\n");
    assert!(!survives(&old, &swapped, false));
    let lost = table("hidden = [\"a\"]\n[order]\nadjust = [\"x\", \"y\", \"z\"]\n");
    assert!(!survives(&old, &lost, false));
}

/// The tool ids a workspace's file lists: what it hides and has seen, and each tab's pinned
/// and ordered tools. The Toolbar's items are not tools.
fn tool_ids(file: &toml::Value) -> Vec<String> {
    let strings = |value: Option<&toml::Value>| -> Vec<String> {
        let list = value.and_then(toml::Value::as_array).into_iter().flatten();
        list.filter_map(|id| id.as_str().map(str::to_owned))
            .collect()
    };
    let mut ids = strings(file.get("hidden"));
    ids.extend(strings(file.get("seen")));
    for lists in ["pinned", "order"] {
        let tabs = file.get(lists).and_then(toml::Value::as_table);
        for list in tabs.into_iter().flat_map(toml::Table::values) {
            ids.extend(strings(Some(list)));
        }
    }
    ids
}

#[test]
fn workspaces_read_without_a_warning_and_a_save_keeps_what_they_hold() {
    for (name, release) in releases() {
        let folder = copy("workspaces", &name, &release);
        for file in files(&release.join("workspaces")) {
            // Read from the copy: reading sets a damaged file aside, which must not move a
            // committed one.
            let saved = folder.0.join("workspaces").join(file.file_name().unwrap());
            let (layout, warnings) = workspaces::read(&saved);
            assert!(layout.is_some(), "{name}: {} not read", file.display());
            assert_eq!(warnings, Vec::<String>::new(), "{name}");
            // Reading skips a tool id it does not know, so the file's own lists are checked.
            let known = workspaces::known();
            for id in tool_ids(&toml::Value::Table(table(&file))) {
                assert!(
                    known.contains(&id.as_str()),
                    "{name}: {} holds {id}, a tool no build knows",
                    file.display()
                );
            }
            // The writer the app saves through, with no move: it reads the file again and
            // writes it whole.
            let id = file.file_stem().unwrap().to_string_lossy().into_owned();
            let mut kept = workspaces::files::Kept::default();
            workspaces::files::write(&saved, &id, false, &[], &mut kept).unwrap();
            let (before, after) = (table(&file), table(&saved));
            let (before, after) = (toml::Value::Table(before), toml::Value::Table(after));
            assert!(
                survives(&before, &after, false),
                "{name}: {id} lost something it held"
            );
        }
    }
}

#[test]
fn edits_read_without_a_warning_and_write_back_the_same_bytes() {
    for (name, release) in releases() {
        let file = release.join("photo.apxmp");
        if !file.exists() {
            continue;
        }
        let ops = apertrust_operations::OPERATIONS;
        let loaded = sidecar::read(&file, ops, apertrust_tools::TOOLS, apertrust_tools::RETIRED)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(loaded.warnings, Vec::<String>::new(), "{name}");
        assert!(loaded.view_only().is_none(), "{name}: view only");
        // Written back as the engine saves it, by the build that wrote it: the same bytes.
        let folder = copy("edits", &name, &release);
        let saved = folder.0.join("photo.apxmp");
        let build = loaded.build.clone().expect("the build that wrote it");
        let tools = apertrust_tools::TOOLS;
        let log = &loaded.log;
        sidecar::write_log(
            &saved,
            &loaded.file,
            log,
            loaded.clocks(),
            (ops, tools),
            &build,
        )
        .unwrap();
        let (before, after) = (
            std::fs::read(&file).unwrap(),
            std::fs::read(&saved).unwrap(),
        );
        assert!(before == after, "{name}: a write changed the edit");
    }
}
