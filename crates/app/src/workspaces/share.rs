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

//! A workspace as a file to share (decision 96; `docs/gui.md`, Customise Workspace): what
//! Export Workspace… writes and what Import Workspace… takes in. Both are the workspace's
//! own file, as the app writes and reads it, with the checks a file from elsewhere needs.
//!
//! - **Export** ([`Workspace::exported`]) is the workspace as the window arranges it now,
//!   edits not yet done included, written whole. A person's own keeps its file's `name`; a
//!   built-in one's copy names itself, so whoever imports it gets a workspace of their own.
//! - **Import** ([`import`]) reads the text as a workspace file is read, refusing what
//!   [`Layout::parse`] refuses and never moving the file chosen, as reading the user data
//!   folder sets a damaged file aside; the tools this build does not have stay in the lists
//!   as any file keeps them, shown nowhere, and are named ([`Imported::left_out`]); a newer
//!   build's file is refused ([`Refused::Newer`]), as its workspace could be neither renamed
//!   nor deleted. The workspace becomes one of the person's own ([`Workspaces::imported`]):
//!   a fresh id and a name no workspace has, cut to [`NAME_MAX`] characters and numbered
//!   where it is taken.

use toml::Table;

use super::own::NAME_MAX;
use super::{Layout, Op, Refused, VERSION, Workspace, Workspaces, free_name, in_the_sheet, known};

/// A workspace file taken in: its layout, and the tools it names that this build lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub layout: Layout,
    /// The ids of the tools its tabs and its hidden list name that this build does not
    /// have, first mention first, each once.
    pub left_out: Vec<String>,
}

/// The workspace file `bytes` hold: refused where they are not UTF-8 or TOML, or list no
/// tab ([`Layout::parse`]), or where a newer build made them.
pub fn import(bytes: &[u8]) -> Result<Imported, Refused> {
    let text = std::str::from_utf8(bytes).map_err(|_| Refused::Damaged("not UTF-8".into()))?;
    let (layout, _) = Layout::parse(text)?;
    if layout.version > VERSION {
        return Err(Refused::Newer);
    }
    let left_out = layout.lacking();
    Ok(Imported { layout, left_out })
}

/// The name a tool this build lacks goes by in words, its id as the interface's English
/// labels make ids (decision 136): "lens_correction" is "Lens correction".
pub fn tool_name(id: &str) -> String {
    let words = id.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A file name for a workspace named `name`: the name as it is, with the characters file
/// names cannot hold, and the dots and spaces they cannot end in, made hyphens or taken
/// off, then `.toml`; "workspace" where none is left.
pub fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let safe = safe.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if safe.is_empty() { "workspace" } else { safe };
    format!("{stem}.toml")
}

impl Layout {
    /// The file's table: the name, then `write_into`'s and `write_tabs_into`'s. A newer
    /// build's `version` is kept, as the file says it is that build's.
    pub(super) fn table(&self) -> Table {
        let mut table = Table::new();
        if let Some(name) = &self.name {
            table.insert("name".into(), name.as_str().into());
        }
        self.write_into(&mut table);
        self.write_tabs_into(&mut table);
        if self.version > VERSION {
            table.insert("version".into(), self.version.into());
        }
        table
    }

    /// The tools its tabs shown and its hidden list name that this build lacks, in the
    /// order they are named, each once.
    fn lacking(&self) -> Vec<String> {
        let known = known();
        let tabs = self.tabs.iter().filter(|tab| tab.id != super::HIDDEN);
        let lists = tabs.flat_map(|tab| {
            let pinned = self.pinned.get(&tab.id).into_iter().flatten();
            pinned.chain(self.order.get(&tab.id).into_iter().flatten())
        });
        let mut lacking: Vec<String> = Vec::new();
        for id in lists.chain(&self.hidden) {
            let has = known.contains(&id.as_str()) || in_the_sheet(id);
            if !has && !lacking.contains(id) {
                lacking.push(id.clone());
            }
        }
        lacking
    }
}

impl Workspace {
    /// The file Export Workspace… writes, `name` being the name the window shows for it:
    /// the workspace as it is arranged now, edits not yet done included. A person's own is
    /// as it is kept, named `name` where its file names none. A built-in one's is a copy
    /// that names itself `name`, its Toolbar written out, so it stands alone.
    pub fn exported(&self, name: &str) -> String {
        let layout = if self.builtin {
            let mut layout = self.copied(name);
            layout
                .toolbar
                .get_or_insert_with(|| self.shown.toolbar.clone());
            layout
        } else {
            let mut layout = self.layout.settled(&self.shown, &known());
            layout.name.get_or_insert_with(|| name.to_owned());
            layout
        };
        toml::to_string_pretty(&layout.table()).expect("a workspace is a table of plain values")
    }
}

impl Workspaces {
    /// The operation that adds an imported `layout` as one of the person's own: named as
    /// its file names it, else `stem`, the file's name without its extension, and else
    /// "workspace", cut to [`NAME_MAX`] characters, made free of `taken`, the names the
    /// window shows, by a number; under a fresh id the name makes.
    pub fn imported(&self, mut layout: Layout, stem: &str, taken: &[String]) -> Op {
        let named = layout
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty());
        let base = named.or(Some(stem.trim()).filter(|s| !s.is_empty()));
        let base = base.unwrap_or("workspace");
        let cut = base
            .char_indices()
            .nth(NAME_MAX)
            .map_or(base, |(i, _)| &base[..i]);
        let name = free_name(cut.trim_end(), taken);
        let id = self.unused_id(&name, None);
        layout.name = Some(name);
        Op::Add { id, layout }
    }
}
