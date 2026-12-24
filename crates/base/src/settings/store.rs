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

//! The settings store (decision 43; `docs/gui.md`, Settings and workspace): [`Store`], its
//! writer thread, and the file's version and migrations.

use std::any::{Any, TypeId};
use std::collections::{BTreeMap, BTreeSet, VecDeque, btree_map};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use toml::{Table, Value};

use super::migrations::MIGRATIONS;
use super::stored::unreadable;
use super::{Declared, DefaultValue, Kind, Overrides, Setting, Storage, Stored};
use crate::fs::file_name;

/// The version this build writes, and the newest it changes: the first, 1, and one more
/// for each migration.
pub const VERSION: i64 = 1 + MIGRATIONS.len() as i64;

/// How long the settings stand still before they are written.
pub const DELAY: Duration = Duration::from_secs(1);

/// A change to what `settings.toml` holds, a key that changes meaning or moves, from one
/// version to the next, made on the file's table before it is read and before a write
/// merges into it. Adding a setting needs none: a missing key is its default.
pub struct Migration {
    /// The version it migrates from, to the next.
    pub from: i64,
    pub migrate: fn(&mut Table),
}

/// Migrates `table`, of `version`, through the `migrations` from that version on.
fn migrate(table: &mut Table, version: i64, migrations: &[Migration]) {
    for migration in migrations.iter().filter(|m| m.from >= version) {
        (migration.migrate)(table);
        tracing::debug!(
            target: "settings",
            "migrated version {} to {}",
            migration.from,
            migration.from + 1
        );
    }
}

/// The settings of a registry, read once from where they are stored and written back on a
/// thread of its own once they have stood still for [`DELAY`], and on exit.
///
/// [`get`](Store::get) and [`set`](Store::set) take a setting's static, so their values are
/// typed by it, owned for text, lists and tables: `store.get(&SCALE)` is an `f32`,
/// `store.get(&KEYS)` a `BTreeMap<String, Vec<String>>`.
///
/// **Reading** happens once, as the store opens, for the settings of the registry it is
/// given (an owner's generated `ALL`). A missing key is its default. A value that cannot be
/// read gets its default, with a warning, and stays in the file until that setting is
/// changed; a number out of range is read as the nearer end, with a warning; a table's
/// entry that cannot be read is left out the same way. Keys no setting reads stay too, and
/// `-d settings` names them. A file that is not TOML, or not text, is set aside as
/// `settings.toml.bak` and the defaults are used. A newer version's file is read for what
/// this build knows and never overwritten; one that cannot be read at all, as when its
/// permissions forbid it, gives the defaults and is never overwritten either, nor is a
/// read-only one, which is read, with one warning. An older version's is migrated before
/// it is read ([`MIGRATIONS`]). First, what writes left as their process ended is removed
/// ([`Storage::tidy`]).
///
/// **Writing** happens on a thread of its own, as the engine's edits are written (decision
/// 28), so a slow disk never delays a frame, once the settings have stood still for
/// [`DELAY`] ([`Store::poll`]), at once as the app leaves the screen on Android
/// ([`Store::save`], decision 122) and on exit ([`Store::flush`], or the store's drop). It reads
/// the file again and changes only the settings that changed since the last write, a
/// table's entries one by one, so a value this build cannot read, a key it does not know
/// and what another running Apertrust or a person changed meanwhile all stay; two that
/// change one setting leave the later's; settings that mean something only together are
/// declared a [`group`](Store::group) and written whole. A file damaged since the last write is set aside
/// and written as that write left it. [`FileStorage`](super::FileStorage) writes a
/// temporary file of its own with the file's permissions, syncs it and renames it into
/// place, following a symbolic link. A write that fails is tried again with the next
/// change and on exit. Nothing is
/// written while the settings are as the file has them, so opening and closing leaves the
/// file as it was.
///
/// **A store that never writes**, [`Store::read_only`], reads by the same rules but
/// changes nothing where the settings are stored, for a program that reads settings and
/// keeps none, as the CLI (decision 43).
///
/// **Values for one run**, `--conf KEY=VALUE` ([`Overrides`]), are held over the file once
/// the store opens ([`Store::with_overrides`]): each wins over the file and the default,
/// is never written, and is reported as overridden, so the Settings dialog draws its row
/// disabled. A set or a reset of one changes nothing.
pub struct Store {
    /// Each setting of the registry, by id.
    entries: BTreeMap<&'static str, Entry>,
    /// Where the settings are stored, for the log; None for nowhere.
    location: Option<String>,
    /// What reading could not use, and why.
    warnings: Vec<String>,
    /// Groups of settings written whole ([`group`](Store::group)), each by its ids.
    groups: Vec<Vec<&'static str>>,
    /// Whether a value changed since the last [`poll`](Store::poll).
    dirty: bool,
    /// Since when the values have changed unwritten.
    changed: Option<Instant>,
    /// None where nothing may be written: a newer version's file, one that cannot be read,
    /// or no storage at all.
    pub(crate) writer: Option<Writer>,
    /// Why changes are not saved, and who to wake as that changes; the writer's thread
    /// sets it too.
    unsaved: Arc<Saving>,
}

/// Why a store's changes are not saved, which the writer's thread sets after each write,
/// with what it calls when that changes ([`Store::wake_with`]).
#[derive(Default)]
struct Saving {
    /// None while the changes are saved.
    unsaved: Mutex<Option<Unsaved>>,
    /// Called on the writer's thread after a write changes `unsaved`; set once.
    wake: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

/// Why a store cannot save its changes, which Settings says (`docs/settings.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaved {
    /// The file is from a newer Apertrust: read, never written.
    Newer,
    /// The file cannot be written: read-only, one that cannot be read or set aside, or a
    /// write that failed (a full disk), until the next one succeeds.
    Unwritable,
}

/// One setting in the store.
struct Entry {
    setting: &'static dyn Declared,
    /// Its value, as its static's `Owned`; None while nothing is kept, so it is its
    /// default: none in the file, one that cannot be read, or an optional setting's None.
    value: Option<Box<dyn Any + Send>>,
    /// Its value as the file holds it since the last write, or as read; None for none.
    written: Option<Value>,
    /// Its value for this run alone, `--conf`'s, which wins over `value` and is never
    /// written; None for none.
    overridden: Option<Box<dyn Any + Send>>,
}

impl Store {
    /// Reads the settings `registry` lists from `storage`, logging what it could not use,
    /// and starts the writer unless the storage must not be written.
    pub fn open(mut storage: Box<dyn Storage>, registry: &[&'static dyn Declared]) -> Store {
        let location = storage.location();
        let removed = storage.tidy();
        if removed > 0 {
            let name = file_name(Path::new(&location));
            tracing::debug!(target: "settings", "{name}: removed {removed} stale temporary files");
        }
        let loaded = load(storage.as_mut(), registry);
        report(&location, &loaded, true);
        let unsaved = match (loaded.writable, loaded.newer) {
            (true, _) => None,
            (false, true) => Some(Unsaved::Newer),
            (false, false) => Some(Unsaved::Unwritable),
        };
        let unsaved = Arc::new(Saving {
            unsaved: Mutex::new(unsaved),
            wake: OnceLock::new(),
        });
        let writer = loaded
            .writable
            .then(|| Writer::start(storage, loaded.base, Arc::clone(&unsaved)));
        Store {
            entries: loaded.entries,
            location: Some(location),
            warnings: loaded.warnings,
            groups: Vec::new(),
            dirty: false,
            changed: None,
            writer,
            unsaved,
        }
    }

    /// Reads the settings `registry` lists from `storage` by the same rules as
    /// [`open`](Store::open), and never writes: for a program that reads settings and
    /// keeps none, as the CLI (decision 43). It borrows the storage, so it cannot write
    /// it, set a damaged file aside or remove what other writes left; a damaged file gives
    /// the defaults and stays as it is. What is set is kept for the run alone and never
    /// written.
    pub fn read_only(storage: &dyn Storage, registry: &[&'static dyn Declared]) -> Store {
        let location = storage.location();
        let loaded = match look(storage, registry, false) {
            Ok(loaded) => loaded,
            Err(why) => {
                let why = format!("{why}; defaults used, left as it is");
                Loaded::defaults(registry, Some(why), false)
            }
        };
        report(&location, &loaded, false);
        Store {
            entries: loaded.entries,
            location: Some(location),
            warnings: loaded.warnings,
            groups: Vec::new(),
            dirty: false,
            changed: None,
            writer: None,
            unsaved: Arc::default(),
        }
    }

    /// A store with nowhere to keep anything, for a system that gives no folder for
    /// settings: the defaults, never written.
    pub fn nowhere(registry: &[&'static dyn Declared]) -> Store {
        Store {
            entries: entries(registry, |_| None),
            location: None,
            warnings: Vec::new(),
            groups: Vec::new(),
            dirty: false,
            changed: None,
            writer: None,
            unsaved: Arc::default(),
        }
    }

    /// Where the settings are stored, as the log names it; None for nowhere.
    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    /// What reading could not use, and why, each as the log has it: the setting's id
    /// first.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Why changes are not saved, None while they are, or where nothing is meant to be
    /// written ([`nowhere`](Store::nowhere), [`read_only`](Store::read_only)): a newer
    /// file, one that cannot be written, or a write that failed since, until one succeeds.
    pub fn unsaved(&self) -> Option<Unsaved> {
        *self
            .unsaved
            .unsaved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Calls `wake` on the writer's thread each time a write changes
    /// [`unsaved`](Store::unsaved), a write failing or one succeeding after a failure, so
    /// a client that draws it looks again without waiting for other input. Set once: a
    /// later call is ignored.
    pub fn wake_with(&self, wake: impl Fn() + Send + Sync + 'static) {
        let _ = self.unsaved.wake.set(Box::new(wake));
    }

    /// Holds `overrides`, `--conf`'s values, over what the store read, for this run alone:
    /// [`get`](Store::get) and [`kept`](Store::kept) give each in place of the file's or
    /// the default, [`set`](Store::set) and [`reset`](Store::reset) of one change nothing,
    /// and nothing of them is written, so the file keeps its own values as they are. Each
    /// must be one of the store's settings: `overrides` are read against its registry.
    pub fn with_overrides(mut self, overrides: &Overrides) -> Store {
        for (id, value) in overrides.given() {
            let entry = self.entries.get_mut(id);
            let entry = entry.unwrap_or_else(|| unregistered(id));
            let read = entry.setting.read(value, &mut Vec::new());
            let read = read.unwrap_or_else(|| panic!("settings: {id}'s --conf was read before"));
            entry.overridden = Some(read);
        }
        self
    }

    /// Whether `--conf` sets `setting` for this run
    /// ([`with_overrides`](Store::with_overrides)): its value is then that one, which a set
    /// does not change, and the Settings dialog draws its row disabled.
    pub fn overridden(&self, setting: &dyn Declared) -> bool {
        let entry = self.entries.get(setting.id());
        let entry = entry.unwrap_or_else(|| unregistered(setting.id()));
        entry.overridden.is_some()
    }

    /// `setting`'s value: `--conf`'s for this run, else as kept, else its default.
    ///
    /// For a computed default, the value it is computed as now: `set(get())` then keeps
    /// it, so the setting no longer follows what it is computed from. A caller sets such a
    /// setting only on the user's action, as the app's dialog keeps the language chosen,
    /// and otherwise reads [`kept`](Store::kept).
    pub fn get<T: Stored>(&self, setting: &Setting<T>) -> T::Owned {
        self.kept(setting)
            .unwrap_or_else(|| setting.default().owned())
    }

    /// `setting`'s value as kept, or None while it is its default: none in the file, or
    /// one that cannot be read, which then stays there until the setting is set. One
    /// `--conf` gives for this run is kept for it.
    pub fn kept<T: Stored>(&self, setting: &Setting<T>) -> Option<T::Owned> {
        let entry = self.entry(setting);
        let value = entry.overridden.as_deref().or(entry.value.as_deref())?;
        Some(owned(setting, value).clone())
    }

    /// `setting`'s value as the store holds it apart from `--conf`: as read from the file,
    /// or as last [`set`](Store::set), written or not, never `--conf`'s for this run nor a
    /// default. For a key read once, before any set, to move it elsewhere, so a value given
    /// for one run never moves.
    pub fn kept_in_file<T: Stored>(&self, setting: &Setting<T>) -> Option<T::Owned> {
        let value = self.entry(setting).value.as_deref()?;
        Some(owned(setting, value).clone())
    }

    /// Keeps `value` for `setting`, written once the settings have stood still.
    ///
    /// A set that leaves the value as it is changes nothing: one equal to the value kept,
    /// or, while none is, to the schema's default. One back to the schema's default keeps
    /// nothing where the file holds none, so a change undone before it is written leaves
    /// the file as it is; where the file holds one, the default is written.
    ///
    /// A computed default is no value: it follows what it is computed from (the system's
    /// language, the theme), so a set keeps what it is given even when it is the computed
    /// one, and [`reset`](Store::reset) goes back to following it.
    ///
    /// A set checks no range: the caller's value is kept as it is, as a control within
    /// the setting's range gives it. Only what is read is clamped.
    ///
    /// A set of a setting `--conf` gives is refused: its value stays `--conf`'s for the
    /// run, as darktable keeps its override's (`_conf_set_if_not_overridden`), and
    /// the file keeps its own, where darktable would write the value set for later runs.
    pub fn set<T: Stored>(&mut self, setting: &Setting<T>, value: T::Owned) {
        let entry = self.entry_mut(setting);
        if entry.overridden.is_some() {
            return;
        }
        let unchanged = match (entry.value.as_deref(), setting.default) {
            (Some(kept), _) => *owned(setting, kept) == value,
            (None, DefaultValue::Value(default)) => default.owned() == value,
            (None, DefaultValue::Computed(_)) => false,
        };
        if unchanged {
            return;
        }
        // An optional setting's None keeps nothing, nor does the schema's default where the
        // file holds none: changed and changed back, the file stays as it is.
        let default = matches!(setting.default, DefaultValue::Value(d) if d.owned() == value);
        let written = T::write(&setting.kind, &value);
        let empty_default = default
            && written
                .as_ref()
                .and_then(Value::as_table)
                .is_some_and(Table::is_empty);
        let none = written.is_none() || default && entry.written.is_none() || empty_default;
        entry.value = (!none).then(|| Box::new(value) as Box<dyn Any + Send>);
        self.dirty = true;
    }

    /// Keeps nothing for `setting`, so it is its default again, and leaves the file
    /// without it once written. One that is its default already changes nothing, and so a
    /// value the file holds that cannot be read, which is not kept, stays there. A reset of
    /// a setting `--conf` gives is refused, as a set is.
    pub fn reset<T: Stored>(&mut self, setting: &Setting<T>) {
        let entry = self.entry_mut(setting);
        if entry.overridden.is_none() && entry.value.take().is_some() {
            self.dirty = true;
        }
    }

    /// `setting`'s value as [`get`](Store::get) gives it, as `settings.toml` keeps it,
    /// for a client that shows any setting without its type, as the Settings dialog draws
    /// its rows; None for an optional setting's none.
    pub fn value(&self, setting: &dyn Declared) -> Option<Value> {
        setting.value_in(self)
    }

    /// Sets `setting` to `value`, read by its kind as `settings.toml`'s is, then kept as
    /// [`set`](Store::set) keeps it. Returns false, changing nothing, for a value its kind
    /// cannot read.
    pub fn set_value(&mut self, setting: &dyn Declared, value: &Value) -> bool {
        setting.set_in(self, value)
    }

    /// Resets `setting` as [`reset`](Store::reset) does.
    pub fn reset_value(&mut self, setting: &dyn Declared) {
        setting.reset_in(self);
    }

    /// `setting`'s value as [`value`](Store::value) gives it, as text, as `--conf` takes
    /// it ([`Overrides`]): a text or a choice's id as it is, anything else
    /// as `settings.toml` writes it. For a utility's preset, which holds its settings as
    /// text (decision 106). None for an optional setting's none.
    pub fn text(&self, setting: &dyn Declared) -> Option<String> {
        Some(match self.value(setting)? {
            Value::String(text) => text,
            value => value.to_string(),
        })
    }

    /// Sets `setting` to `text`, read as `--conf` reads it, then kept as
    /// [`set_value`](Store::set_value) keeps it: the reverse of [`text`](Store::text).
    /// Returns false, changing nothing, for a text its kind cannot read.
    pub fn set_text(&mut self, setting: &dyn Declared, text: &str) -> bool {
        super::overrides::value(setting.kind(), text)
            .is_some_and(|value| self.set_value(setting, &value))
    }

    /// Declares `settings` a group written whole: once any of them has changed, the next
    /// write hands every one of them to the writer, changed or not, and the merge sets all
    /// of them in the file as this store holds them, so two Apertrusts that change
    /// different halves of a group leave the file one's whole group, never half of each
    /// (a reference's two settings, decision 88). A setting `--conf` gives is never
    /// written, so left out of its group's write. Declaring a group again changes nothing.
    ///
    /// Each must be one of the store's settings and a plain value: a table's entries are
    /// merged one by one, so a table is no member of a group.
    pub fn group(&mut self, settings: &[&'static dyn Declared]) {
        let ids: Vec<&'static str> = settings.iter().map(|setting| setting.id()).collect();
        for (&id, setting) in ids.iter().zip(settings) {
            if !self.entries.contains_key(id) {
                unregistered(id);
            }
            if matches!(setting.kind(), Kind::Table { .. }) {
                panic!("settings: {id} is a table, which no group holds");
            }
        }
        if !self.groups.contains(&ids) {
            self.groups.push(ids);
        }
    }

    /// Looks at the settings at `now`: hands what changed to the writer once they have
    /// stood still for [`DELAY`], and otherwise says how long until they will have, for a
    /// look then. A client calls it after each frame's sets.
    pub fn poll(&mut self, now: Instant) -> Option<Duration> {
        if std::mem::take(&mut self.dirty) {
            self.changed = Some(now);
        }
        let still = now.saturating_duration_since(self.changed?);
        if still < DELAY {
            return Some(DELAY - still);
        }
        self.take();
        None
    }

    /// Hands the writer what changed since the last write at once, without waiting for the
    /// settings to stand still, and waits until it has written it, or tried, the writer
    /// going on: when the app on Android leaves the screen (winit's `Suspended`), after
    /// which the system may end the process with no exit (decision 122).
    pub fn save(&mut self) {
        self.take();
        if let Some(writer) = &self.writer {
            writer.wait();
        }
    }

    /// On exit: hands over what changed since the last write, waits for the writer to
    /// finish, a failed write tried once more, and ends it. Nothing is written after.
    pub fn flush(&mut self) {
        self.take();
        self.writer = None;
    }

    /// Hands the writer what changed since the last write, if anything did.
    fn take(&mut self) {
        self.changed = None;
        let mut job = Job::default();
        let mut changed = BTreeSet::new();
        // `--conf`'s values are never written, and the file keeps its own.
        let entries = self.entries.iter_mut();
        for (id, entry) in entries.filter(|(_, entry)| entry.overridden.is_none()) {
            let now = entry
                .value
                .as_deref()
                .and_then(|value| entry.setting.write(value));
            if now != entry.written {
                let mut path = id.split('.').map(str::to_owned).collect();
                let kind = entry.setting.kind();
                diff(
                    kind,
                    &mut path,
                    entry.written.as_ref(),
                    now.as_ref(),
                    &mut job,
                );
                entry.written = now;
                changed.insert(*id);
            }
        }
        // A group with a change is written whole, its unchanged members as they are.
        for group in &self.groups {
            if group.iter().any(|id| changed.contains(id)) {
                for id in group {
                    let entry = &self.entries[id];
                    if entry.overridden.is_none() {
                        job.whole(id, entry.written.as_ref());
                    }
                }
            }
        }
        if let Some(writer) = &self.writer
            && !job.is_empty()
        {
            writer.send(job);
        }
    }

    /// `setting`'s entry, which must be of its type: a static of another under its id
    /// would otherwise keep what no writing can read, and so drop the setting from the
    /// file.
    fn entry<T: Stored>(&self, setting: &Setting<T>) -> &Entry {
        let entry = self.entries.get(setting.id);
        let entry = entry.unwrap_or_else(|| unregistered(setting.id));
        typed(setting, entry);
        entry
    }

    fn entry_mut<T: Stored>(&mut self, setting: &Setting<T>) -> &mut Entry {
        let entry = self.entries.get_mut(setting.id);
        let entry = entry.unwrap_or_else(|| unregistered(setting.id));
        typed(setting, entry);
        entry
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.flush();
    }
}

fn unregistered(id: &str) -> ! {
    panic!("settings: {id} is in no registry this store was opened with")
}

/// Checks that `entry`'s values are `setting`'s type.
fn typed<T: Stored>(setting: &Setting<T>, entry: &Entry) {
    if entry.setting.value_type() != TypeId::of::<T::Owned>() {
        panic!("settings: {} holds a value of another type", setting.id);
    }
}

/// A value of the store as `setting`'s `Owned`.
fn owned<'a, T: Stored>(setting: &Setting<T>, value: &'a (dyn Any + Send)) -> &'a T::Owned {
    value
        .downcast_ref()
        .unwrap_or_else(|| panic!("settings: {} holds a value of another type", setting.id))
}

/// The store's entries for `registry`, each with the value `read` gives it.
fn entries(
    registry: &[&'static dyn Declared],
    mut read: impl FnMut(&'static dyn Declared) -> Option<Box<dyn Any + Send>>,
) -> BTreeMap<&'static str, Entry> {
    let mut entries = BTreeMap::new();
    for &setting in registry {
        let value = read(setting);
        let written = value.as_deref().and_then(|value| setting.write(value));
        let entry = Entry {
            setting,
            value,
            written,
            overridden: None,
        };
        entries.insert(setting.id(), entry);
    }
    entries
}

/// What changed in the settings since the last write: each value's path in the file, with
/// the value it had then and has now, None for none.
#[derive(Default)]
struct Job {
    values: BTreeMap<Vec<String>, Change>,
    tables: BTreeMap<Vec<String>, TableChange>,
}

struct TableChange {
    before: bool,
    after: bool,
}

impl Job {
    /// Sets the value at `id`, a setting's dotted id, to be written as it is whatever the
    /// file holds, though unchanged: a group's (`Store::group`).
    fn whole(&mut self, id: &str, value: Option<&Value>) {
        let path = id.split('.').map(str::to_owned).collect();
        let before = self.values.get(&path).map(|change| change.before.clone());
        let change = Change {
            before: before.unwrap_or_else(|| value.cloned()),
            after: value.cloned(),
            whole: true,
        };
        self.values.insert(path, change);
    }

    fn is_empty(&self) -> bool {
        self.values.is_empty()
            && self
                .tables
                .values()
                .all(|change| change.before == change.after)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Change {
    before: Option<Value>,
    after: Option<Value>,
    /// Written though `before` is `after`: a group's setting (`Store::group`).
    whole: bool,
}

/// Puts in `job` the changes of a setting at `path`, of `kind`, from `before` to `after`:
/// a table's entries one by one, so its other entries, another Apertrust's and those this
/// build cannot read, stay; any other value whole.
fn diff(
    kind: &Kind,
    path: &mut Vec<String>,
    before: Option<&Value>,
    after: Option<&Value>,
    job: &mut Job,
) {
    if before == after {
        return;
    }
    let none = Table::new();
    let old = before.map_or(Some(&none), Value::as_table);
    let new = after.map_or(Some(&none), Value::as_table);
    if let (Kind::Table { of, .. }, Some(old), Some(new)) = (kind, old, new) {
        job.tables.insert(
            path.clone(),
            TableChange {
                before: before.is_some(),
                after: after.is_some(),
            },
        );
        let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for key in keys {
            path.push(key.clone());
            diff(of, path, old.get(key), new.get(key), job);
            path.pop();
        }
    } else if before != after {
        let change = Change {
            before: before.cloned(),
            after: after.cloned(),
            whole: false,
        };
        job.values.insert(path.clone(), change);
    }
}

/// `newer`'s changes after `older`'s: everything either changed, but what changed and
/// changed back since the last write, which then leaves the file as it is, unless it is a
/// group's, written whole.
fn join(older: Option<Job>, newer: Job) -> Job {
    let Some(mut job) = older else {
        return newer;
    };
    for (path, change) in newer.values {
        match job.values.entry(path) {
            btree_map::Entry::Vacant(entry) => _ = entry.insert(change),
            btree_map::Entry::Occupied(mut entry) => {
                let held = entry.get_mut();
                held.after = change.after;
                held.whole |= change.whole;
                if !held.whole && held.before == held.after {
                    entry.remove();
                }
            }
        }
    }
    for (path, change) in newer.tables {
        match job.tables.entry(path) {
            btree_map::Entry::Vacant(entry) => {
                entry.insert(change);
            }
            btree_map::Entry::Occupied(mut entry) => entry.get_mut().after = change.after,
        }
    }
    job
}

/// What reading the storage gave.
struct Loaded {
    entries: BTreeMap<&'static str, Entry>,
    /// The file's table as read, for a file damaged since.
    base: Table,
    warnings: Vec<String>,
    unknown: Vec<String>,
    /// Whether anything was stored.
    found: bool,
    /// Whether the storage may be written: not when it holds a newer version, nor when it
    /// could not be read.
    writable: bool,
    /// Whether it holds a newer version, which is why it is not writable.
    newer: bool,
}

impl Loaded {
    fn defaults(
        registry: &[&'static dyn Declared],
        warning: Option<String>,
        writable: bool,
    ) -> Loaded {
        Loaded {
            entries: entries(registry, |_| None),
            base: Table::new(),
            warnings: warning.into_iter().collect(),
            unknown: Vec::new(),
            found: false,
            writable,
            newer: false,
        }
    }
}

/// Logs what reading `location` gave, under `-d settings`, and each warning, which shows
/// without it: the whole path in the first line and in every warning, the file's name in
/// the domain's other lines. Keys no setting reads are named only by a store that `writes`,
/// which keeps them: one that never writes may read one owner's settings of several, as
/// the CLI reads the engine's in a file it shares with the app.
fn report(location: &str, loaded: &Loaded, writes: bool) {
    let never = if writes { "" } else { ", never written" };
    if loaded.found {
        tracing::debug!(target: "settings", "read {location}{never}");
    } else if loaded.warnings.is_empty() {
        tracing::debug!(target: "settings", "none yet, defaults: {location}{never}");
    }
    for warning in &loaded.warnings {
        tracing::warn!(target: "settings", "{location}: {warning}");
    }
    if writes && !loaded.unknown.is_empty() {
        tracing::debug!(
            target: "settings",
            "{}: unknown to this build, kept: {}",
            file_name(Path::new(location)),
            loaded.unknown.join(", ")
        );
    }
}

/// Reads the storage for a store that writes it, setting a damaged file aside.
fn load(storage: &mut dyn Storage, registry: &[&'static dyn Declared]) -> Loaded {
    match look(storage, registry, true) {
        Ok(loaded) => loaded,
        Err(why) => damaged(storage, registry, why),
    }
}

/// Reads what `storage` holds, changing nothing: its settings, or why it is damaged (not
/// text, or not TOML). `writes` says whether the store will write it, which a newer version
/// and, for a store that writes, a read-only file forbid.
fn look(
    storage: &dyn Storage,
    registry: &[&'static dyn Declared],
    writes: bool,
) -> Result<Loaded, String> {
    let text = match storage.read() {
        Ok(None) => return Ok(Loaded::defaults(registry, None, writes)),
        Ok(Some(text)) => text,
        Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(format!("not text ({e})")),
        Err(e) => {
            let not = if writes { ", file not overwritten" } else { "" };
            let why = format!("cannot read: {e}; defaults used{not}");
            return Ok(Loaded::defaults(registry, Some(why), false));
        }
    };
    let base: Table = match text.parse() {
        Ok(table) => table,
        Err(e) => {
            let e: toml::de::Error = e;
            let at = e.to_string().lines().next().unwrap_or_default().to_owned();
            return Err(format!("not TOML: {at}: {}", e.message()));
        }
    };
    let (version, warning) = version(&base);
    let mut warnings: Vec<String> = warning.into_iter().collect();
    let mut table = base.clone();
    migrate(&mut table, version, MIGRATIONS);
    let entries = read(&table, registry, &mut warnings);
    // Asked only of a storage the store will write.
    let read_only = writes && storage.read_only();
    if version > VERSION {
        warnings.push(format!(
            "version {version} is newer than this build's {VERSION}: read, never overwritten"
        ));
    } else if read_only {
        warnings.push("read-only: read, never overwritten".to_owned());
    }
    let writable = writes && version <= VERSION && !read_only;
    Ok(Loaded {
        entries,
        unknown: unknown(&table, registry),
        base,
        warnings,
        found: true,
        writable,
        newer: version > VERSION,
    })
}

/// Sets a damaged file aside, so that the defaults can be written in its place, unless it
/// is read-only: then it stays, never overwritten.
fn damaged(storage: &mut dyn Storage, registry: &[&'static dyn Declared], why: String) -> Loaded {
    if storage.read_only() {
        let why = format!("{why}; defaults used, read-only: never overwritten");
        return Loaded::defaults(registry, Some(why), false);
    }
    match storage.set_aside() {
        Ok(aside) => {
            let why = format!("{why}; kept as {aside}, defaults used");
            Loaded::defaults(registry, Some(why), true)
        }
        Err(e) => {
            let why = format!("{why}; defaults used, not overwritten: set aside failed: {e}");
            Loaded::defaults(registry, Some(why), false)
        }
    }
}

/// A file's version, the file's own and not a setting, and a warning when it has none
/// that can be read, as the first then, so every migration runs on it: a key a migration
/// moves is moved, and one already at its new place is left as it is.
fn version(table: &Table) -> (i64, Option<String>) {
    match table.get("version") {
        Some(Value::Integer(version)) if *version >= 1 => (*version, None),
        Some(other) => {
            let why = format!("version {other} is no version; read as version 1");
            (1, Some(why))
        }
        None => (1, Some("version missing; read as version 1".to_owned())),
    }
}

/// Reads each setting of `registry` from `table`, in the registry's order, noting what
/// cannot be read.
fn read(
    table: &Table,
    registry: &[&'static dyn Declared],
    warnings: &mut Vec<String>,
) -> BTreeMap<&'static str, Entry> {
    // The tables on settings' paths that are something else, each warned of once.
    let mut not_tables = BTreeSet::new();
    entries(registry, |setting| {
        let value = find(table, setting.id(), &mut not_tables, warnings)?;
        let read = setting.read(value, warnings);
        if read.is_none() {
            warnings.push(unreadable(setting.id(), value));
        }
        read
    })
}

/// The value at the dotted `id` in `table`, if there is one; a table on its path that is
/// something else, a value that cannot be read for every setting under it, is warned of
/// once, by `not_tables`.
fn find<'a>(
    table: &'a Table,
    id: &str,
    not_tables: &mut BTreeSet<String>,
    warnings: &mut Vec<String>,
) -> Option<&'a Value> {
    let (parents, key) = match id.rsplit_once('.') {
        Some((parents, key)) => (Some(parents), key),
        None => (None, id),
    };
    let mut within = table;
    let mut at = String::new();
    for part in parents.into_iter().flat_map(|parents| parents.split('.')) {
        if !at.is_empty() {
            at.push('.');
        }
        at.push_str(part);
        let value = within.get(part)?;
        within = match value.as_table() {
            Some(inner) => inner,
            None => {
                if not_tables.insert(at.clone()) {
                    warnings.push(unreadable(&at, value));
                }
                return None;
            }
        };
    }
    within.get(key)
}

/// The keys of `table` that no setting of `registry` reads, dotted: the shallowest first,
/// each level in alphabetical order, as `toml`'s tables keep keys. A table's own entries,
/// as `keys`' actions, are the setting's, never unknown.
fn unknown(table: &Table, registry: &[&'static dyn Declared]) -> Vec<String> {
    let ids: BTreeSet<&str> = registry.iter().map(|setting| setting.id()).collect();
    let holds_one = |prefix: &str| {
        ids.iter().any(|id| {
            id.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('.'))
        })
    };
    let mut unknown = Vec::new();
    let mut tables = VecDeque::from([(String::new(), table)]);
    while let Some((prefix, table)) = tables.pop_front() {
        for (key, value) in table {
            let id = match prefix.as_str() {
                "" => key.clone(),
                prefix => format!("{prefix}.{key}"),
            };
            if id == "version" || ids.contains(id.as_str()) {
                continue;
            }
            match value.as_table() {
                Some(inner) if holds_one(&id) => tables.push_back((id, inner)),
                // Something else where settings' table is: warned of as they are read.
                _ if holds_one(&id) => {}
                _ => unknown.push(id),
            }
        }
    }
    unknown
}

/// The file's text, from its table with `version` first, written by hand, where a person
/// looks for it.
fn text(table: &Table) -> String {
    let mut table = table.clone();
    table.remove("version");
    let text = toml::to_string(&table).expect("a table of plain values is TOML");
    format!(
        "# Apertrust's settings. Apertrust writes here only what changes, without comments;\n\
         # keys it does not know stay.\n\nversion = {VERSION}\n{text}"
    )
}

/// Sets each of `job`'s values in `table`, or removes it, with the tables its removal
/// leaves empty.
fn merge(table: &mut Table, job: &Job) {
    let present: BTreeSet<_> = job
        .tables
        .keys()
        .filter(|path| value_at(table, path).is_some_and(Value::is_table))
        .cloned()
        .collect();
    for (path, change) in &job.values {
        let Some((key, parents)) = path.split_last() else {
            continue;
        };
        match &change.after {
            Some(value) => {
                let within = parents
                    .iter()
                    .fold(&mut *table, |table, key| within(table, key));
                within.insert(key.clone(), value.clone());
            }
            None => remove(table, path),
        }
    }
    // Table shape is distinct from its entries, including across coalesced jobs.
    // Remove only an empty table, leaving entries added since it was read alone.
    for (path, change) in job.tables.iter().rev() {
        if change.before
            && !change.after
            && value_at(table, path)
                .and_then(Value::as_table)
                .is_some_and(Table::is_empty)
        {
            remove(table, path);
        }
    }
    // Leaf removal prunes parents; restore the tables explicitly kept by the change.
    for (path, change) in &job.tables {
        if change.after && (!change.before || present.contains(path)) {
            path.iter()
                .fold(&mut *table, |table, key| within(table, key));
        }
    }
}

fn value_at<'a>(table: &'a Table, path: &[String]) -> Option<&'a Value> {
    let (key, parents) = path.split_last()?;
    parents
        .iter()
        .try_fold(table, |table, key| table.get(key)?.as_table())?
        .get(key)
}

/// The table `key` of `table`, made one if it is missing or something else.
fn within<'a>(table: &'a mut Table, key: &str) -> &'a mut Table {
    let entry = table
        .entry(key.to_owned())
        .or_insert_with(|| Table::new().into());
    if !entry.is_table() {
        *entry = Table::new().into();
    }
    entry.as_table_mut().expect("made a table above")
}

/// Removes the value at `path`, and each table on it that is left empty.
fn remove(table: &mut Table, path: &[String]) {
    match path {
        [] => {}
        [key] => _ = table.remove(key),
        [key, rest @ ..] => {
            if let Some(inner) = table.get_mut(key).and_then(Value::as_table_mut) {
                remove(inner, rest);
                if inner.is_empty() {
                    table.remove(key);
                }
            }
        }
    }
}

/// The thread that writes, and the channel to it.
pub(crate) struct Writer {
    asks: Option<mpsc::Sender<Ask>>,
    thread: Option<JoinHandle<()>>,
}

/// What the writer thread is asked.
enum Ask {
    /// Writes these changes, joined with any a write could not write.
    Write(Job),
    /// Answers once everything asked before has been written, or tried.
    Done(mpsc::Sender<()>),
}

/// How a write went.
enum Wrote {
    /// The file now holds this table.
    Written(Table),
    /// Try again with the next changes, and on exit.
    Failed,
    /// The storage now holds a newer version, or a damaged file that could not be set
    /// aside, or is read-only: write nothing more, for this reason.
    Stop(Unsaved),
}

impl Writer {
    /// Starts writing to `storage`; `base` is the file as it was read, and then as last
    /// written, for a file damaged since, so a damage keeps this run's earlier writes.
    fn start(mut storage: Box<dyn Storage>, mut base: Table, saving: Arc<Saving>) -> Writer {
        let (asks, received) = mpsc::channel::<Ask>();
        let thread = std::thread::Builder::new()
            .name("settings writer".to_owned())
            .spawn(move || {
                let mut pending: Option<Job> = None;
                let mut open = true;
                while open {
                    // A job that failed stays, joined with the next; once the channel
                    // closes, it is tried once more.
                    let mut asked = Vec::new();
                    match received.recv() {
                        Ok(ask) => asked.push(ask),
                        Err(mpsc::RecvError) => open = false,
                    }
                    asked.extend(received.try_iter());
                    let mut waiting = Vec::new();
                    for ask in asked {
                        match ask {
                            Ask::Write(job) => pending = Some(join(pending.take(), job)),
                            Ask::Done(done) => waiting.push(done),
                        }
                    }
                    if let Some(job) = pending.take() {
                        let wrote = write(storage.as_mut(), &base, &job);
                        let mut state = saving
                            .unsaved
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        let before = *state;
                        let stop = match wrote {
                            Wrote::Written(table) => {
                                base = table;
                                *state = None;
                                false
                            }
                            Wrote::Failed => {
                                pending = Some(job);
                                *state = Some(Unsaved::Unwritable);
                                false
                            }
                            Wrote::Stop(why) => {
                                *state = Some(why);
                                true
                            }
                        };
                        let changed = *state != before;
                        drop(state);
                        if let Some(wake) = saving.wake.get().filter(|_| changed) {
                            wake();
                        }
                        if stop {
                            return;
                        }
                    }
                    for done in waiting {
                        let _ = done.send(());
                    }
                }
            })
            .expect("the settings writer starts");
        Writer {
            asks: Some(asks),
            thread: Some(thread),
        }
    }

    fn send(&self, job: Job) {
        if let Some(asks) = &self.asks {
            let _ = asks.send(Ask::Write(job));
        }
    }

    /// Waits until everything handed to the writer has been written, or tried; at once
    /// where the writer has stopped.
    fn wait(&self) {
        let (done, waited) = mpsc::channel();
        if let Some(asks) = &self.asks
            && asks.send(Ask::Done(done)).is_ok()
        {
            let _ = waited.recv();
        }
    }
}

impl Drop for Writer {
    /// Writes what it still has, then ends.
    fn drop(&mut self) {
        self.asks = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!(target: "settings", "settings writer panicked");
        }
    }
}

/// Writes `job`'s changes into what `storage` holds now, so what another Apertrust or a
/// person changed since the last write stays. `base` stands in for a file damaged since
/// the last write, or since it was read.
fn write(storage: &mut dyn Storage, base: &Table, job: &Job) -> Wrote {
    // The whole path in a warning, which shows without -d; the file's name in a debug
    // line, after the one that read it.
    let location = storage.location();
    if storage.read_only() {
        tracing::warn!(target: "settings", "{location}: read-only since read, no longer written");
        return Wrote::Stop(Unsaved::Unwritable);
    }
    let now = match storage.read() {
        Ok(None) => Ok(Table::new()),
        Ok(Some(text)) => match text.parse::<Table>() {
            Ok(table) => match version(&table) {
                (version, _) if version > VERSION => {
                    tracing::warn!(
                        target: "settings",
                        "{location}: version {version} from a newer Apertrust, no longer written"
                    );
                    return Wrote::Stop(Unsaved::Newer);
                }
                _ => Ok(table),
            },
            Err(e) => Err(e.message().to_owned()),
        },
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(e.to_string()),
        Err(e) => {
            tracing::warn!(target: "settings", "cannot read {location} to write it: {e}; retried on the next change");
            return Wrote::Failed;
        }
    };
    let mut table = match now {
        Ok(now) => now,
        Err(why) => match storage.set_aside() {
            Ok(aside) => {
                tracing::warn!(target: "settings", "{location} damaged since read: {why}; kept as {aside}");
                base.clone()
            }
            Err(e) => {
                tracing::warn!(target: "settings", "{location} damaged since read: {why}; not written, set aside failed: {e}");
                return Wrote::Stop(Unsaved::Unwritable);
            }
        },
    };
    let (version, _) = version(&table);
    migrate(&mut table, version, MIGRATIONS);
    merge(&mut table, job);
    let start = Instant::now();
    match storage.write(&text(&table)) {
        Ok(()) => {
            tracing::debug!(
                target: "settings",
                "wrote {} in {:.1} ms",
                file_name(Path::new(&location)),
                start.elapsed().as_secs_f64() * 1e3
            );
            Wrote::Written(table)
        }
        Err(e) => {
            tracing::warn!(target: "settings", "cannot write {location}: {e}; retried on the next change");
            Wrote::Failed
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
