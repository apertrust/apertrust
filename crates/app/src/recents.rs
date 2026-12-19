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

//! The recents (`docs/gui.md`, File › Open Recent; `docs/settings.md`, `state.toml`): the
//! one list of what was opened, which Open Recent, Collections and the start window all
//! read.
//!
//! - [`Recents`] holds the [`Entry`]s, newest first, at most [`MOST`]: one opened goes to
//!   the top, after the newest even when the clock was set back; [`Recents::remove`] is
//!   Remove from the List, [`Recents::repoint`] what Locate… does once a path is chosen,
//!   [`Recents::clear`] Clear Menu.
//! - They are kept in `state.toml` in the user data folder, beside `settings.toml` and
//!   apart from it, since they name photos' places. A writer thread of the list's own
//!   writes them through the safe write ([`apertrust_base::fs`]), merging each change made
//!   since its last write into the file as it then is, so two Apertrusts on one folder
//!   keep each other's entries; the file's other keys stay. A change it could not write
//!   is kept and merged again with the next one, and on exit.
//! - An entry this build cannot read, of a kind it lacks or malformed, stays in the file
//!   and in its place, unshown.
//! - Whether an entry's path is there is asked by [`Recents::check`] on a thread an entry,
//!   never the caller's, so a slow share never holds it, and a path still being asked is
//!   not asked again; an entry found missing is marked ([`Recents::missing`]), one not yet
//!   answered is not, and an answer to a question asked before the entry was opened again
//!   is dropped.
//! - **What was open last** ([`Last`]) is kept beside the list, as `[last]`, for the next
//!   start to reopen (`docs/gui.md`, The start window): the folder a way in opened, the
//!   folder chosen in its tree and the photo active as the app ended, never a photo opened
//!   alone; File › Close takes it out ([`Recents::set_last`]). A write merges it as it does the list, the newest winning;
//!   one this build cannot read is read as none and left in the file until replaced.
//! - **The tab last shown in each workspace** is kept beside them, as `[tab]` keyed by
//!   workspace id (decision 96), set only when the person chooses a tab
//!   ([`Recents::set_tab`]) and merged as what was open last is; one this build cannot read
//!   is read as none and left in the file until replaced.
//! - **Whether Grid is on** (`docs/gui.md`, Grid) is kept beside them, as `grid` under
//!   `[browser]`, set as the person turns it on or off ([`Recents::set_grid`]) and merged
//!   as what was open last is; one that is no boolean is read as off and left in the file
//!   until replaced.
//! - **Whether Welcome shows** (decision 155) is kept beside them, as `[welcome]`: its `step`,
//!   written at each Next, and `done`, once anything has opened ([`Welcome`],
//!   [`Recents::decide_welcome`]). `done` is never taken back, so another process's stays;
//!   one that cannot be read is read as none and left in the file until replaced.
//! - A damaged `state.toml`, one that is not TOML or not UTF-8, is set aside as
//!   `state.toml.bak` with a warning naming no path in it: read at the start, the list
//!   starts empty; met by a later write, what the last write left is written, the list,
//!   the tabs, Grid and Welcome's record. One a newer
//!   Apertrust wrote is read as empty and never written.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use apertrust_ui::i18n::{Args, Translator};
use toml::{Table, Value};

/// How many entries are kept, Open Recent's ten (`docs/gui.md`, File).
pub const MOST: usize = 10;

/// The file's version: what this build writes, and the newest it reads.
const VERSION: i64 = 1;

/// The key of the list in the file.
const KEY: &str = "recent";

/// The key of what was open last.
const LAST: &str = "last";

/// The key of the tab last shown in each workspace.
const TAB: &str = "tab";

/// The table of Welcome's record.
const WELCOME: &str = "welcome";

/// The table of the Browser's state, and its key of whether Grid is on.
const BROWSER: &str = "browser";
const GRID: &str = "grid";

/// What an entry is, an open kind: what a window holds, which one photo opened alone is
/// not. Libraries and projects join folders in Phase 5, each with its label in
/// [`OpenKind::label`] and its name in [`OpenKind::name`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenKind {
    Folder,
}

impl OpenKind {
    /// What one of this kind called `name` is called where a recent or what is open is
    /// named by itself, "Folder: 2026-10 Lisbon": Open Recent's items, and Collections' top
    /// line and its recents, to screen readers too.
    pub fn label(self, words: &Translator, name: &str) -> String {
        let id = match self {
            OpenKind::Folder => "open-kind-folder",
        };
        let mut args = Args::new();
        args.set("name", name);
        words.text_with(id, Some(&args))
    }

    /// The kind's own name, "Folder": the start window's caption at a recent's row's end,
    /// and what screen readers hear of the row's kind.
    pub fn name(self, words: &Translator) -> String {
        words.text(match self {
            OpenKind::Folder => "start-kind-folder",
        })
    }

    /// Its id in the file.
    const fn id(self) -> &'static str {
        match self {
            OpenKind::Folder => "folder",
        }
    }

    fn from_id(id: &str) -> Option<OpenKind> {
        match id {
            "folder" => Some(OpenKind::Folder),
            _ => None,
        }
    }
}

/// One thing opened: its kind, its path and when it was last opened, in whole seconds
/// since 1970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: OpenKind,
    pub path: PathBuf,
    pub opened: u64,
}

/// What was open last, for the next start to reopen: a folder a way in opened, the tree's
/// root, never a photo opened alone; the folder of its tree active as the app ended where
/// it was another, chosen in the tree; and the file name of the photo active then, in the
/// active folder, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub kind: OpenKind,
    pub path: PathBuf,
    pub folder: Option<PathBuf>,
    pub photo: Option<String>,
}

impl Last {
    /// What `value` holds, or None where this build cannot read it.
    fn read(value: &Value) -> Option<Last> {
        let table = value.as_table()?;
        let kind = OpenKind::from_id(table.get("kind")?.as_str()?)?;
        let path = PathBuf::from(table.get("path")?.as_str()?);
        let folder = match table.get("folder") {
            Some(folder) => Some(PathBuf::from(folder.as_str()?)),
            None => None,
        };
        let photo = match table.get("photo") {
            Some(photo) => Some(photo.as_str()?.to_owned()),
            None => None,
        };
        Some(Last {
            kind,
            path,
            folder,
            photo,
        })
    }

    fn value(&self) -> Value {
        let mut table = Table::new();
        table.insert("kind".into(), self.kind.id().into());
        let path = self.path.to_string_lossy().into_owned();
        table.insert("path".into(), path.into());
        if let Some(folder) = &self.folder {
            let folder = folder.to_string_lossy().into_owned();
            table.insert("folder".into(), folder.into());
        }
        if let Some(photo) = &self.photo {
            table.insert("photo".into(), photo.clone().into());
        }
        Value::Table(table)
    }
}

/// Welcome's record (decision 155; `docs/gui.md`, The start window): the page its last Next
/// went to, and whether something has opened since the app was first used, which ends it
/// for good. A record with neither is one nothing was written for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Welcome {
    /// The page the assistant is on, by its id, while it is not done.
    pub step: Option<String>,
    pub done: bool,
}

impl Welcome {
    /// The record `value` holds, or None where it is no table.
    fn read(value: &Value) -> Option<Welcome> {
        let table = value.as_table()?;
        Some(Welcome {
            step: table.get("step").and_then(Value::as_str).map(str::to_owned),
            done: table.get("done").and_then(Value::as_bool) == Some(true),
        })
    }

    /// The record as the file holds it: a finished one keeps no step.
    fn value(&self) -> Value {
        let mut table = Table::new();
        match (&self.step, self.done) {
            (_, true) => {
                table.insert("done".into(), true.into());
            }
            (Some(step), false) => {
                table.insert("step".into(), step.clone().into());
            }
            (None, false) => {}
        }
        Value::Table(table)
    }
}

/// An entry as the file holds it: one this build reads, or one it cannot, kept as it is.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Known(Entry),
    Unknown(Value),
}

impl Item {
    /// The entry `value` holds, or None where it is one this build cannot read: of a kind
    /// it lacks, or malformed.
    fn known(value: &Value) -> Option<Entry> {
        let table = value.as_table()?;
        let kind = OpenKind::from_id(table.get("kind")?.as_str()?)?;
        let path = PathBuf::from(table.get("path")?.as_str()?);
        let opened = u64::try_from(table.get("opened")?.as_integer()?).ok()?;
        Some(Entry { kind, path, opened })
    }

    fn value(&self) -> Value {
        match self {
            Item::Known(entry) => {
                let mut table = Table::new();
                table.insert("kind".into(), entry.kind.id().into());
                let path = entry.path.to_string_lossy().into_owned();
                table.insert("path".into(), path.into());
                let opened = i64::try_from(entry.opened).unwrap_or(i64::MAX);
                table.insert("opened".into(), opened.into());
                Value::Table(table)
            }
            Item::Unknown(value) => value.clone(),
        }
    }

    fn opened(&self) -> u64 {
        match self {
            Item::Known(entry) => entry.opened,
            Item::Unknown(value) => value
                .get("opened")
                .and_then(Value::as_integer)
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(0),
        }
    }

    fn is(&self, kind: OpenKind, path: &Path) -> bool {
        matches!(self, Item::Known(e) if e.kind == kind && e.path == path)
    }
}

/// What changed in the list, as its writer merges it into the file.
#[derive(Clone, Debug, PartialEq)]
enum Change {
    Opened(Entry),
    Removed(OpenKind, PathBuf),
    Repointed(OpenKind, PathBuf, PathBuf),
    Cleared,
    /// The list written as it is, even empty: the move of the old setting's.
    Kept,
    /// What was open last, or none.
    Last(Option<Last>),
    /// The tab last shown in a workspace, by their ids.
    Tab(String, String),
    /// A workspace gone, or renamed to another id: its tab is no more kept.
    TabGone(String),
    /// The tab an earlier build kept in settings, moved as a workspace's: written only
    /// where the file holds none for it as it is merged, so another process's tab stays.
    FirstTab(String, String),
    /// Whether Grid is on.
    Grid(bool),
    /// Welcome's record.
    Welcome(Welcome),
}

/// Applies `change` to `items`, newest first, keeping at most [`MOST`]. An entry opened
/// goes to the top: after the newest of the others, should the clock have been set back.
fn apply(items: &mut Vec<Item>, change: &Change) {
    match change {
        Change::Opened(entry) => {
            items.retain(|item| !item.is(entry.kind, &entry.path));
            let newest = items.iter().map(Item::opened).max();
            let opened = newest.map_or(entry.opened, |n| entry.opened.max(n.saturating_add(1)));
            let entry = Entry {
                opened,
                ..entry.clone()
            };
            items.insert(0, Item::Known(entry));
        }
        Change::Removed(kind, path) => items.retain(|item| !item.is(*kind, path)),
        Change::Repointed(kind, from, to) => {
            if from == to || !items.iter().any(|item| item.is(*kind, from)) {
                return;
            }
            items.retain(|item| !item.is(*kind, to));
            for item in items.iter_mut() {
                if let Item::Known(entry) = item
                    && entry.kind == *kind
                    && entry.path == *from
                {
                    entry.path.clone_from(to);
                }
            }
        }
        Change::Cleared => items.retain(|item| matches!(item, Item::Unknown(_))),
        Change::Kept
        | Change::Last(_)
        | Change::Tab(..)
        | Change::TabGone(_)
        | Change::FirstTab(..)
        | Change::Grid(_)
        | Change::Welcome(_) => {}
    }
    // Newest first; the sort is stable, so an entry opened in the same second as another
    // stays where it was put.
    items.sort_by_key(|item| std::cmp::Reverse(item.opened()));
    items.truncate(MOST);
}

/// What the file holds.
#[derive(Debug, Default)]
struct Read {
    table: Table,
    /// None where the file has no list yet.
    items: Option<Vec<Item>>,
    /// What was open last, where the file holds one this build reads.
    last: Option<Last>,
    /// The tab last shown in each workspace, those this build reads.
    tabs: BTreeMap<String, String>,
    /// Whether Grid is on, where the file holds a boolean for it.
    grid: bool,
    /// Welcome's record, where the file holds one this build reads.
    welcome: Option<Welcome>,
    /// Whether there was no file: a damaged one set aside before a write that failed
    /// leaves none, so the retry starts from what the last write left.
    missing: bool,
    /// Whether it was damaged, and set aside.
    damaged: bool,
    /// Whether it may be written: not one a newer Apertrust wrote, nor one that could not
    /// be read.
    writable: bool,
    /// An initial I/O failure may recover; the worker retains changes and retries.
    retryable: bool,
    warnings: Vec<String>,
}

/// Reads `file`. A file that is not there holds no list; a damaged one, not TOML or not
/// UTF-8, is set aside as `state.toml.bak`.
fn read(file: &Path) -> Read {
    let mut read = Read {
        writable: true,
        ..Read::default()
    };
    let text = match std::fs::read(file) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| "not UTF-8".to_owned()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            read.missing = true;
            return read;
        }
        Err(e) => {
            read.warnings
                .push(format!("not read: {e}; nothing written to it"));
            read.writable = false;
            read.retryable = true;
            read.items = Some(Vec::new());
            return read;
        }
    };
    // What the error says, never `Display`'s quote of the line, which may name a photo's
    // folder.
    let table = text.and_then(|text| {
        text.parse::<Table>()
            .map_err(|e| e.message().replace('\n', " "))
    });
    let table = match table {
        Ok(table) => table,
        Err(why) => {
            let aside = beside(file, ".bak");
            let moved = match std::fs::rename(file, &aside) {
                Ok(()) => format!("set aside as {}", aside.display()),
                Err(e) => format!("could not be set aside: {}", e.kind()),
            };
            read.warnings.push(format!("damaged, {moved}: {why}"));
            read.damaged = true;
            read.items = Some(Vec::new());
            return read;
        }
    };
    let version = table.get("version").and_then(Value::as_integer);
    if let Some(version) = version.filter(|v| *v > VERSION) {
        let warning = format!("version {version} is newer than this build's; never written");
        read.warnings.push(warning);
        read.writable = false;
        read.items = Some(Vec::new());
        return read;
    }
    if let Some(list) = table.get(KEY) {
        let mut items = Vec::new();
        for (i, value) in list.as_array().into_iter().flatten().enumerate() {
            items.push(match Item::known(value) {
                Some(entry) => Item::Known(entry),
                None => {
                    let known = value
                        .get("kind")
                        .and_then(Value::as_str)
                        .and_then(OpenKind::from_id);
                    if known.is_some() {
                        read.warnings
                            .push(format!("{KEY}[{i}] cannot be read; kept as it is"));
                    }
                    Item::Unknown(value.clone())
                }
            });
        }
        if !list.is_array() {
            read.warnings
                .push(format!("{KEY} is no list; read as empty"));
        }
        items.sort_by_key(|item| std::cmp::Reverse(item.opened()));
        items.truncate(MOST);
        read.items = Some(items);
    }
    read.last = table.get(LAST).and_then(Last::read);
    read.tabs = tabs(&table);
    read.grid = grid(&table);
    read.welcome = table.get(WELCOME).and_then(Welcome::read);
    read.table = table;
    read
}

/// Whether `table` holds Grid on.
fn grid(table: &Table) -> bool {
    let browser = table.get(BROWSER).and_then(Value::as_table);
    (browser.and_then(|browser| browser.get(GRID))).and_then(Value::as_bool) == Some(true)
}

/// The tab last shown in each workspace that `table` holds, each a text.
fn tabs(table: &Table) -> BTreeMap<String, String> {
    let tabs = table
        .get(TAB)
        .and_then(Value::as_table)
        .into_iter()
        .flatten();
    let text =
        |(workspace, tab): (&String, &Value)| Some((workspace.clone(), tab.as_str()?.to_owned()));
    tabs.filter_map(text).collect()
}

/// `path` with `suffix` after its whole name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// What a write left in the file: the list, the tab last shown in each workspace, whether
/// Grid is on and Welcome's record.
#[derive(Clone, Debug, Default)]
struct Written {
    items: Vec<Item>,
    tabs: BTreeMap<String, String>,
    grid: bool,
    welcome: Option<Welcome>,
}

/// Merges `changes` into `file` as it is now and writes it through the safe write, its
/// other keys kept. A damaged file, set aside, gives way to `last`, what the last write
/// left, its list, its tabs, Grid and Welcome's record, and so does a missing one, as a damaged one set aside
/// before a write that failed leaves; one that may not be written is an error. Returns
/// what it wrote.
fn merge(file: &Path, changes: &[Change], last: &Written) -> io::Result<Written> {
    let read = read(file);
    for warning in &read.warnings {
        tracing::warn!(target: "settings", "{}: {warning}", file.display());
    }
    if !read.writable {
        return Err(io::Error::other("it may not be written"));
    }
    let (mut table, mut items) = if read.damaged || read.missing {
        let mut table = Table::new();
        if !last.tabs.is_empty() {
            let tabs = last
                .tabs
                .iter()
                .map(|(w, t)| (w.clone(), Value::from(t.clone())));
            table.insert(TAB.into(), Value::Table(tabs.collect()));
        }
        if last.grid {
            set_grid(&mut table, true);
        }
        if let Some(welcome) = &last.welcome {
            table.insert(WELCOME.into(), welcome.value());
        }
        (table, last.items.clone())
    } else {
        (read.table, read.items.unwrap_or_default())
    };
    for change in changes {
        apply(&mut items, change);
        match change {
            Change::Last(Some(last)) => {
                table.insert(LAST.into(), last.value());
            }
            Change::Last(None) => {
                table.remove(LAST);
            }
            Change::Tab(workspace, tab) | Change::FirstTab(workspace, tab) => {
                let tabs = table
                    .entry(TAB)
                    .or_insert_with(|| Value::Table(Table::new()));
                if !tabs.is_table() {
                    *tabs = Value::Table(Table::new());
                }
                let first = matches!(change, Change::FirstTab(..));
                if let Value::Table(tabs) = tabs
                    && !(first && tabs.get(workspace).is_some_and(Value::is_str))
                {
                    tabs.insert(workspace.clone(), tab.clone().into());
                }
            }
            Change::TabGone(workspace) => {
                if let Some(Value::Table(tabs)) = table.get_mut(TAB) {
                    tabs.remove(workspace);
                }
            }
            Change::Grid(on) => set_grid(&mut table, *on),
            Change::Welcome(welcome) => {
                // Done stays done, whichever process finished it.
                let finished = table
                    .get(WELCOME)
                    .and_then(Welcome::read)
                    .is_some_and(|w| w.done);
                let welcome = Welcome {
                    done: welcome.done || finished,
                    ..welcome.clone()
                };
                table.insert(WELCOME.into(), welcome.value());
            }
            _ => {}
        }
    }
    table.insert("version".into(), VERSION.into());
    let list = items.iter().map(Item::value);
    table.insert(KEY.into(), Value::Array(list.collect()));
    let text = toml::to_string(&table).map_err(io::Error::other)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    apertrust_base::fs::write(file, text.as_bytes())?;
    Ok(Written {
        items,
        tabs: tabs(&table),
        grid: grid(&table),
        welcome: table.get(WELCOME).and_then(Welcome::read),
    })
}

/// Writes whether Grid is on into `table`, under `[browser]`, the table's other keys
/// kept, one that is no table replaced.
fn set_grid(table: &mut Table, on: bool) {
    let browser = table
        .entry(BROWSER)
        .or_insert_with(|| Value::Table(Table::new()));
    if !browser.is_table() {
        *browser = Value::Table(Table::new());
    }
    if let Value::Table(browser) = browser {
        browser.insert(GRID.into(), on.into());
    }
}

/// What the writer thread is asked.
enum Ask {
    Merge(Vec<Change>),
    /// Answer once everything asked before has been written, or tried again.
    Done(Sender<()>),
}

/// The thread that writes the file, one merge at a time, so two of this process's never
/// overlap. It keeps the changes it could not write, for the next merge.
struct Writer {
    asks: Option<Sender<Ask>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// A writer of `file`, whose last write left `last`.
    fn start(file: PathBuf, last: Written) -> Option<Writer> {
        let (asks, asked) = mpsc::channel::<Ask>();
        let thread = std::thread::Builder::new()
            .name("recents writer".into())
            .spawn(move || {
                let mut last = last;
                let mut unwritten: Vec<Change> = Vec::new();
                let mut write = |unwritten: &mut Vec<Change>| {
                    match merge(&file, unwritten, &last) {
                        Ok(written) => {
                            last = written;
                            unwritten.clear();
                        }
                        Err(e) => {
                            let file = file.display();
                            tracing::warn!(target: "settings", "{file}: not written, kept for the next write: {e}");
                        }
                    }
                };
                for ask in asked {
                    match ask {
                        Ask::Merge(changes) => {
                            unwritten.extend(changes);
                            write(&mut unwritten);
                        }
                        Ask::Done(done) => {
                            if !unwritten.is_empty() {
                                write(&mut unwritten);
                            }
                            let _ = done.send(());
                        }
                    }
                }
            });
        match thread {
            Ok(thread) => Some(Writer {
                asks: Some(asks),
                thread: Some(thread),
            }),
            Err(e) => {
                tracing::warn!(target: "settings", "recents never written: no thread: {e}");
                None
            }
        }
    }

    fn send(&self, ask: Ask) -> bool {
        self.asks
            .as_ref()
            .is_some_and(|asks| asks.send(ask).is_ok())
    }
}

impl Drop for Writer {
    /// Writes what was asked, then ends the thread.
    fn drop(&mut self) {
        self.asks.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A path asked about, with the question's answers still to come.
type Key = (OpenKind, PathBuf);

/// The list of what was opened, newest first, kept in `state.toml`.
pub struct Recents {
    items: Vec<Item>,
    /// What was open last.
    last: Option<Last>,
    /// The tab last shown in each workspace, by their ids.
    tabs: BTreeMap<String, String>,
    /// Whether Grid is on.
    grid: bool,
    /// Welcome's record as the file held it, which [`Recents::decide_welcome`] takes.
    welcome_read: Option<Welcome>,
    /// Whether the file was there at the start, damaged or not.
    state_found: bool,
    /// Welcome's record as it stands.
    welcome: Welcome,
    /// The workspaces whose tab in `tabs` is the old setting's, moved but not confirmed:
    /// the file may hold another process's ([`Recents::move_tab`]).
    moved: HashSet<String>,
    /// What changed since the last [`save`](Recents::save).
    changes: Vec<Change>,
    /// The entries a check found missing.
    missing: HashSet<Key>,
    /// The paths being asked about, each with whether its answer still counts: not once
    /// its entry was opened, removed or re-pointed after the question.
    asking: HashMap<Key, bool>,
    /// Where the checks' threads answer, and the end they answer to.
    answers: Receiver<(OpenKind, PathBuf, Option<bool>)>,
    answer: Sender<(OpenKind, PathBuf, Option<bool>)>,
    writer: Option<Writer>,
}

impl Recents {
    /// A list kept nowhere, empty: for a system with no user data folder, and for tests.
    pub fn nowhere() -> Recents {
        let (answer, answers) = mpsc::channel();
        Recents {
            items: Vec::new(),
            last: None,
            tabs: BTreeMap::new(),
            grid: false,
            welcome_read: None,
            state_found: false,
            // Kept nowhere, nothing shows it: no user data folder to keep its record in, and
            // the frame tests' bench, which is not a first start.
            welcome: Welcome {
                step: None,
                done: true,
            },
            moved: HashSet::new(),
            changes: Vec::new(),
            missing: HashSet::new(),
            asking: HashMap::new(),
            answers,
            answer,
            writer: None,
        }
    }

    /// The list `file` holds, with the warnings its reading gave, a writer thread started
    /// for it. Where the file holds no list yet, the folders of `old`, newest first, become
    /// it and are written at once: settings' `library.recent_folders`, read for the move,
    /// so it moves once.
    pub fn open(file: PathBuf, old: impl FnOnce() -> Vec<PathBuf>) -> (Recents, Vec<String>) {
        let Read {
            items,
            last,
            tabs,
            grid,
            welcome,
            missing,
            writable,
            retryable,
            warnings,
            ..
        } = read(&file);
        let mut recents = Recents::nowhere();
        recents.last = last;
        recents.tabs = tabs;
        recents.grid = grid;
        recents.welcome_read = welcome;
        recents.state_found = !missing;
        if writable || retryable {
            let last = Written {
                items: items.clone().unwrap_or_default(),
                tabs: recents.tabs.clone(),
                grid,
                welcome: recents.welcome_read.clone(),
            };
            recents.writer = Writer::start(file, last);
        }
        match items {
            Some(items) => recents.items = items,
            None => {
                let now = now();
                // Oldest first, a second apart, so the newest stays at the top.
                for (i, path) in old().into_iter().take(MOST).enumerate().rev() {
                    let opened = now.saturating_sub(i as u64);
                    recents.opened_at(OpenKind::Folder, path, opened);
                }
                // The list, even an empty one, so the old setting is never read again.
                recents.changes.push(Change::Kept);
                recents.save();
            }
        }
        (recents, warnings)
    }

    /// The entries this build reads, newest first.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.items.iter().filter_map(|item| match item {
            Item::Known(entry) => Some(entry),
            Item::Unknown(_) => None,
        })
    }

    /// `path` was opened now: it goes to the top, once, and is no longer missing.
    pub fn opened(&mut self, kind: OpenKind, path: PathBuf) {
        self.opened_at(kind, path, now());
    }

    /// `path` was opened at `opened`, in seconds since 1970, or after the newest entry
    /// where that is later.
    pub fn opened_at(&mut self, kind: OpenKind, path: PathBuf, opened: u64) {
        self.forget(kind, &path);
        self.change(Change::Opened(Entry { kind, path, opened }));
    }

    /// Remove from the List: takes `path` out. Returns whether it was there.
    pub fn remove(&mut self, kind: OpenKind, path: &Path) -> bool {
        let there = self.items.iter().any(|item| item.is(kind, path));
        self.forget(kind, path);
        self.change(Change::Removed(kind, path.to_owned()));
        there
    }

    /// What Locate… does once a new path is chosen: the entry at `from` points to `to`,
    /// keeping its place, no longer missing. Returns whether it was there; `to` the same as
    /// `from` changes nothing.
    pub fn repoint(&mut self, kind: OpenKind, from: &Path, to: PathBuf) -> bool {
        let there = self.items.iter().any(|item| item.is(kind, from));
        if !there || from == to {
            return there;
        }
        self.forget(kind, from);
        self.forget(kind, &to);
        self.change(Change::Repointed(kind, from.to_owned(), to));
        there
    }

    /// Clear Menu: every entry this build reads goes. What was open last stays.
    pub fn clear(&mut self) {
        self.missing.clear();
        for still in self.asking.values_mut() {
            *still = false;
        }
        self.change(Change::Cleared);
    }

    /// What was open last, as the file held it at the start or as last set.
    pub fn last(&self) -> Option<&Last> {
        self.last.as_ref()
    }

    /// What was open last is now `last`, or none: written with the list's next save, and
    /// not at all where it is the same.
    pub fn set_last(&mut self, last: Option<Last>) {
        if self.last != last {
            self.last.clone_from(&last);
            self.changes.push(Change::Last(last));
        }
    }

    /// The tab last shown in the workspace `workspace`, by its id, as the file held it at
    /// the start or as last set.
    pub fn tab(&self, workspace: &str) -> Option<&str> {
        self.tabs.get(workspace).map(String::as_str)
    }

    /// The tab last shown in `workspace` is now `tab`: written with the list's next save,
    /// and not at all where it is the same, but for a tab only the old setting's move gave,
    /// which the file may not hold.
    pub fn set_tab(&mut self, workspace: &str, tab: &str) {
        let moved = self.moved.remove(workspace);
        if moved || self.tab(workspace) != Some(tab) {
            self.tabs.insert(workspace.to_owned(), tab.to_owned());
            let change = Change::Tab(workspace.to_owned(), tab.to_owned());
            self.changes.push(change);
        }
    }

    /// The workspace `workspace` is gone, or has another id: no tab is kept for it, written
    /// with the list's next save.
    pub fn forget_tab(&mut self, workspace: &str) {
        self.moved.remove(workspace);
        if self.tabs.remove(workspace).is_some() {
            self.changes.push(Change::TabGone(workspace.to_owned()));
        }
    }

    /// Whether Grid is on, as the file held it at the start or as last set.
    pub fn grid(&self) -> bool {
        self.grid
    }

    /// Grid is now `on` or off: written with the list's next save, and not at all where it
    /// is the same.
    pub fn set_grid(&mut self, on: bool) {
        if self.grid != on {
            self.grid = on;
            self.changes.push(Change::Grid(on));
        }
    }

    /// Welcome's record as it stands: `done` once it need not show, else the page it is on.
    pub fn welcome(&self) -> &Welcome {
        &self.welcome
    }

    /// Decides at the start whether Welcome shows (decision 155), once, and writes what it
    /// decides. A record the file holds, with a page or `done`, stands. With none, a user
    /// data folder that had a `settings.toml` (`settings_found`) or a `state.toml` is a
    /// person updating, who is never shown it: done. Only a new folder starts it, on `first`,
    /// which the record keeps, so a start that did not finish it comes back to its page. What
    /// the command line or Finder opens finishes it once it is open
    /// ([`App::follow_welcome`](crate::App::follow_welcome)), so one that fails leaves it.
    pub fn decide_welcome(&mut self, settings_found: bool, first: &str) {
        let read = self.welcome_read.take();
        let finished = Welcome {
            step: None,
            done: true,
        };
        let decided = match &read {
            Some(record) if record.done => finished,
            Some(record) if record.step.is_some() => record.clone(),
            _ if settings_found || self.state_found => finished,
            _ => Welcome {
                step: Some(first.to_owned()),
                done: false,
            },
        };
        self.welcome = decided.clone();
        // Written only where it is a decision, not the file's own record read back.
        if read.as_ref() != Some(&decided) {
            self.changes.push(Change::Welcome(decided));
            self.save();
        }
    }

    /// Welcome has reached `step`: written with the next save, and not at all where it is
    /// there already or Welcome is done.
    pub fn set_welcome_step(&mut self, step: &str) {
        if !self.welcome.done && self.welcome.step.as_deref() != Some(step) {
            self.welcome.step = Some(step.to_owned());
            self.changes.push(Change::Welcome(self.welcome.clone()));
        }
    }

    /// Something has opened: Welcome is done, written with the next save, and never shows
    /// again.
    pub fn welcome_done(&mut self) {
        if !self.welcome.done {
            self.welcome = Welcome {
                step: None,
                done: true,
            };
            self.changes.push(Change::Welcome(self.welcome.clone()));
        }
    }

    /// Where the file holds no tab for `workspace`, takes `old`'s, the tab an earlier build
    /// kept in settings (`edit.tab`), read only for this move, and writes it at once, so it
    /// moves once; none moves nothing. The write keeps a tab another process wrote for the
    /// workspace meanwhile, where the user's choice ([`Recents::set_tab`]) replaces it.
    pub fn move_tab(&mut self, workspace: &str, old: impl FnOnce() -> Option<String>) {
        if self.tab(workspace).is_some() {
            return;
        }
        if let Some(old) = old() {
            self.tabs.insert(workspace.to_owned(), old.clone());
            self.moved.insert(workspace.to_owned());
            self.changes
                .push(Change::FirstTab(workspace.to_owned(), old));
            self.save();
        }
    }

    /// Marks `path` there or missing, as a check would.
    #[cfg(test)]
    pub fn mark(&mut self, kind: OpenKind, path: &Path, there: bool) {
        let key = (kind, path.to_owned());
        if there {
            self.missing.remove(&key);
        } else if self.items.iter().any(|item| item.is(kind, path)) {
            self.missing.insert(key);
        }
    }

    /// Whether a check found `path` missing.
    pub fn missing(&self, kind: OpenKind, path: &Path) -> bool {
        self.missing.contains(&(kind, path.to_owned()))
    }

    /// Asks whether each entry's path is there, each on a thread of its own, never the
    /// caller's, but none still being asked: [`take`](Recents::take) marks the answers as
    /// they come. A path that cannot be asked, as a share that refuses, leaves its entry
    /// unmarked. A share that hangs keeps its thread until it answers, and so does a drop's
    /// question of the disk (`dropped::Drops`), which asks the same way.
    pub fn check(&mut self) {
        let keys: Vec<Key> = self.entries().map(|e| (e.kind, e.path.clone())).collect();
        for key in keys {
            if self.asking.contains_key(&key) {
                continue;
            }
            let ((kind, path), answer) = (key.clone(), self.answer.clone());
            let asked = std::thread::Builder::new()
                .name("recents check".into())
                .spawn(move || {
                    let there = there(kind, &path);
                    let _ = answer.send((kind, path, there));
                });
            match asked {
                Ok(_) => {
                    self.asking.insert(key, true);
                }
                Err(e) => tracing::warn!(target: "settings", "recents not checked: no thread: {e}"),
            }
        }
    }

    /// Marks the answers that have come, without waiting for the others, but an answer to
    /// a question asked before its entry was opened, removed or re-pointed. Returns
    /// whether any marked something.
    pub fn take(&mut self) -> bool {
        let mut marked = false;
        while let Ok((kind, path, there)) = self.answers.try_recv() {
            let key = (kind, path);
            let counts = self.asking.remove(&key).unwrap_or(false);
            let listed = self.items.iter().any(|item| item.is(kind, &key.1));
            match there {
                Some(false) if counts && listed => marked |= self.missing.insert(key),
                Some(true) if counts => marked |= self.missing.remove(&key),
                _ => {}
            }
        }
        marked
    }

    /// Hands what changed since the last save to the writer thread, which merges it into
    /// the file; nothing waits for it.
    pub fn save(&mut self) {
        if self.changes.is_empty() {
            return;
        }
        let changes = std::mem::take(&mut self.changes);
        if let Some(writer) = &self.writer {
            writer.send(Ask::Merge(changes));
        }
    }

    /// Saves, and waits until the writer thread has written everything, or tried what it
    /// could not again: on exit, and in tests.
    pub fn flush(&mut self) {
        self.save();
        if let Some(writer) = &self.writer {
            let (done, wait) = mpsc::channel();
            if writer.send(Ask::Done(done)) {
                let _ = wait.recv();
            }
        }
    }

    /// Forgets what is known of `path`'s being there: it is no longer missing, and a
    /// question about it still under way no longer counts.
    fn forget(&mut self, kind: OpenKind, path: &Path) {
        let key = (kind, path.to_owned());
        self.missing.remove(&key);
        if let Some(still) = self.asking.get_mut(&key) {
            *still = false;
        }
    }

    fn change(&mut self, change: Change) {
        apply(&mut self.items, &change);
        self.changes.push(change);
    }
}

/// Whether `path` is there as a `kind`: a folder that is a folder. None where it cannot be
/// told.
fn there(kind: OpenKind, path: &Path) -> Option<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Some(match kind {
            OpenKind::Folder => metadata.is_dir(),
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

/// Now, in whole seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests;
