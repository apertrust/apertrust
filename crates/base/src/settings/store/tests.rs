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

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::*;
use crate::settings::{self, Applies, Choice, FileStorage, Number, OverrideError, Owner};

#[test]
fn an_explicitly_empty_table_survives_reopening() {
    static OPTIONS: Setting<settings::Table<bool>> = setting(
        "options",
        Kind::Table {
            by: "name",
            of: &Kind::Boolean,
        },
        DefaultValue::Value(&[("default", true)]),
    );
    let folder = Folder::new("empty-table");
    let open = || Store::open(folder.storage(), &[&OPTIONS]);
    let mut store = open();
    assert_eq!(store.get(&OPTIONS).len(), 1);
    store.set(&OPTIONS, BTreeMap::new());
    store.flush();
    assert!(open().get(&OPTIONS).is_empty());
    let mut store = open();
    store.set(&OPTIONS, BTreeMap::from([("chosen".to_owned(), true)]));
    store.flush();
    let mut store = open();
    store.set(&OPTIONS, BTreeMap::new());
    store.flush();
    assert!(open().get(&OPTIONS).is_empty());
    let mut store = open();
    store.reset(&OPTIONS);
    store.flush();
    assert_eq!(open().get(&OPTIONS).len(), 1);
    assert!(!folder.table().contains_key("options"));
}

#[test]
fn removing_an_empty_nested_table_keeps_its_siblings() {
    let folder = Folder::new("empty-nested-table");
    let mut store = folder.open();
    store.set(
        &GROUPS,
        BTreeMap::from([
            ("empty".to_owned(), BTreeMap::new()),
            (
                "kept".to_owned(),
                BTreeMap::from([("open".to_owned(), true)]),
            ),
        ]),
    );
    store.flush();
    let mut store = folder.open();
    let mut groups = store.get(&GROUPS);
    groups.remove("empty");
    store.set(&GROUPS, groups);
    store.flush();
    assert_eq!(
        folder.open().get(&GROUPS).keys().collect::<Vec<_>>(),
        [&"kept".to_owned()]
    );
}

#[test]
fn joined_table_changes_preserve_resets_and_unrelated_entries() {
    let kind = Kind::Table {
        by: "name",
        of: &Kind::Boolean,
    };
    let empty = Value::Table(Table::new());
    let populated = Value::Table(Table::from_iter([("a".to_owned(), Value::Boolean(true))]));
    let change = |before: Option<&Value>, after: Option<&Value>| {
        let mut job = Job::default();
        diff(
            &kind,
            &mut vec!["options".to_owned()],
            before,
            after,
            &mut job,
        );
        job
    };
    let cleared = change(Some(&populated), Some(&empty));
    let reset = change(Some(&empty), None);
    let job = join(Some(cleared), reset);
    let mut table: Table = "[options]\na = true\nb = false\n".parse().unwrap();
    merge(&mut table, &job);
    assert_eq!(
        table["options"]
            .as_table()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        [&"b".to_owned()]
    );

    let job = join(
        Some(change(None, Some(&empty))),
        change(Some(&empty), Some(&populated)),
    );
    let job = join(Some(job), change(Some(&populated), None));
    assert!(job.is_empty());
    let mut table = Table::new();
    merge(&mut table, &job);
    assert!(!table.contains_key("options"));
    // An unrelated change must not turn a cancelled local table edit into a
    // removal of the empty table another writer added meanwhile.
    let mut job = join(Some(change(None, Some(&empty))), change(Some(&empty), None));
    job.values.insert(
        vec!["scale".to_owned()],
        Change {
            before: Some(Value::Integer(1)),
            after: Some(Value::Integer(2)),
            whole: false,
        },
    );
    let mut table: Table = "scale = 1\n[options]\n".parse().unwrap();
    merge(&mut table, &job);
    assert!(table["options"].as_table().unwrap().is_empty());
    assert_eq!(table["scale"].as_integer(), Some(2));
}

#[test]
fn changing_one_nested_entry_does_not_restore_another_removed_table() {
    let kind = Kind::Table {
        by: "outer",
        of: &Kind::Table {
            by: "inner",
            of: &Kind::Boolean,
        },
    };
    let before = Value::Table("empty = {}\n[kept]\nopen = true\n".parse().unwrap());
    let after = Value::Table("empty = {}\n[kept]\nopen = false\n".parse().unwrap());
    let mut job = Job::default();
    diff(
        &kind,
        &mut vec!["options".to_owned()],
        Some(&before),
        Some(&after),
        &mut job,
    );
    let mut current: Table = "[options.kept]\nopen = true\n".parse().unwrap();
    merge(&mut current, &job);
    assert!(!current["options"].as_table().unwrap().contains_key("empty"));
    assert_eq!(current["options"]["kept"]["open"].as_bool(), Some(false));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Theme {
    Dark,
    Light,
    HighContrast,
}

impl Choice for Theme {
    const OPTIONS: &'static [(Theme, &'static str)] = &[
        (Theme::Dark, "dark"),
        (Theme::Light, "light"),
        (Theme::HighContrast, "high-contrast"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Channel {
    Red,
    Green,
    Blue,
}

impl Choice for Channel {
    const OPTIONS: &'static [(Channel, &'static str)] = &[
        (Channel::Red, "red"),
        (Channel::Green, "green"),
        (Channel::Blue, "blue"),
    ];
}

const fn setting<T>(id: &'static str, kind: Kind, default: DefaultValue<T>) -> Setting<T> {
    Setting {
        id,
        owner: Owner::App,
        kind,
        default,
        applies: Applies::AtOnce,
        page: None,
        group: None,
        requires: None,
        platforms: None,
        control: None,
        place: 0,
        line: 0,
    }
}

const fn number(
    min: Option<f32>,
    max: Option<f32>,
    above: Option<f32>,
    decimals: Option<u32>,
) -> Kind {
    Kind::Number(Number {
        min,
        max,
        above,
        step: None,
        decimals,
        unit: None,
        factor: None,
    })
}

const WHOLE: Kind = number(None, None, None, Some(0));
const WHOLE_ABOVE_0: Kind = number(None, None, Some(0.0), Some(0));

// A registry of every kind, as the app's is: generated code holds such statics.
use DefaultValue::{Computed, Value as Is};
static THEME: Setting<Theme> = setting("theme", Kind::Choice("Theme"), Is(Theme::Dark));
/// Computed, as the language is.
static NAME: Setting<&'static str> = setting("name", Kind::Text, Computed(|| "system"));
static SCALE: Setting<f32> = setting(
    "scale",
    number(Some(0.5), Some(3.0), None, Some(2)),
    Is(1.0),
);
static SIZE: Setting<[f32; 2]> = setting(
    "window.size",
    Kind::List {
        of: &WHOLE_ABOVE_0,
        length: Some(2),
    },
    Is([1600.0, 1000.0]),
);
static POSITION: Setting<Option<[f32; 2]>> = setting(
    "window.position",
    Kind::List {
        of: &WHOLE,
        length: Some(2),
    },
    Is(None),
);
static FACTOR: Setting<Option<f32>> = setting(
    "window.scale_factor",
    number(None, None, Some(0.0), None),
    Is(None),
);
static MAXIMIZED: Setting<bool> = setting("window.maximized", Kind::Boolean, Is(false));
/// Computed, as the Tools panel's width is.
static WIDTH: Setting<f32> = setting(
    "tools_panel.width",
    number(Some(240.0), Some(600.0), None, Some(0)),
    Computed(|| 320.0),
);
static TAB: Setting<&'static str> = setting("edit.tab", Kind::Text, Is("adjust"));
static SECTIONS: Setting<settings::Table<bool>> = setting(
    "edit.sections",
    Kind::Table {
        by: "sections",
        of: &Kind::Boolean,
    },
    Is(&[]),
);
static GROUPS: Setting<settings::Table<settings::Table<bool>>> = setting(
    "edit.groups",
    Kind::Table {
        by: "tools",
        of: &Kind::Table {
            by: "groups",
            of: &Kind::Boolean,
        },
    },
    Is(&[]),
);
static CHANNELS: Setting<&'static [Channel]> = setting(
    "scopes.channels",
    Kind::List {
        of: &Kind::Choice("Channel"),
        length: None,
    },
    Is(&[Channel::Red, Channel::Green, Channel::Blue]),
);
static KEYS: Setting<settings::Table<&'static [&'static str]>> = setting(
    "keys",
    Kind::Table {
        by: "actions",
        of: &Kind::List {
            of: &Kind::Text,
            length: None,
        },
    },
    Is(&[]),
);
static ALL: &[&dyn Declared] = &[
    &THEME, &NAME, &SCALE, &SIZE, &POSITION, &FACTOR, &MAXIMIZED, &WIDTH, &TAB, &SECTIONS, &GROUPS,
    &CHANNELS, &KEYS,
];

/// A folder of a test's own, empty, removed when the test ends: never the user's.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!(
            "apertrust-base-settings-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Folder(path)
    }

    /// A folder whose settings file holds `contents`.
    fn holding(name: &str, contents: impl AsRef<[u8]>) -> Folder {
        let folder = Folder::new(name);
        std::fs::write(folder.settings(), contents).expect("written");
        folder
    }

    fn settings(&self) -> PathBuf {
        self.0.join("settings.toml")
    }

    fn storage(&self) -> Box<dyn Storage> {
        Box::new(FileStorage::new(self.settings()))
    }

    fn open(&self) -> Store {
        Store::open(self.storage(), ALL)
    }

    /// The names of the files in it, sorted.
    fn files(&self) -> Vec<String> {
        let names = std::fs::read_dir(&self.0).expect("the folder").map(|e| {
            let name = e.expect("an entry").file_name();
            name.to_string_lossy().into_owned()
        });
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.settings()).expect("the settings file")
    }

    fn table(&self) -> Table {
        self.text().parse().expect("TOML")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Settings in memory: their writes counted, the first `failures` of them failing, and
/// with `unreadable`, never read.
#[derive(Clone, Default)]
struct Memory {
    text: Arc<Mutex<Option<String>>>,
    failures: Arc<AtomicUsize>,
    writes: Arc<AtomicUsize>,
    unreadable: bool,
}

impl Memory {
    fn failing(failures: usize) -> Memory {
        Memory {
            failures: Arc::new(AtomicUsize::new(failures)),
            ..Memory::default()
        }
    }

    fn open(&self) -> Store {
        Store::open(Box::new(self.clone()), ALL)
    }

    fn writes(&self) -> usize {
        self.writes.load(Ordering::SeqCst)
    }
}

impl Storage for Memory {
    fn location(&self) -> String {
        "memory".to_owned()
    }

    fn read(&self) -> io::Result<Option<String>> {
        if self.unreadable {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        Ok(self.text.lock().expect("unpoisoned").clone())
    }

    fn write(&mut self, text: &str) -> io::Result<()> {
        let fail = self
            .failures
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok();
        if fail {
            return Err(io::Error::other("the disk is full"));
        }
        *self.text.lock().expect("unpoisoned") = Some(text.to_owned());
        self.writes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn set_aside(&mut self) -> io::Result<String> {
        Err(io::Error::other("memory has no aside"))
    }
}

/// Each warning's setting, its first word.
fn names(store: &Store) -> Vec<&str> {
    let names = store.warnings().iter();
    names
        .map(|w| w.split(' ').next().unwrap_or_default())
        .collect()
}

/// Every setting off its default.
fn everything(store: &mut Store) {
    store.set(&THEME, Theme::HighContrast);
    store.set(&NAME, "mine".to_owned());
    store.set(&SCALE, 1.3);
    store.set(&SIZE, [1280.0, 800.0]);
    store.set(&POSITION, Some([-80.0, 50.0]));
    store.set(&FACTOR, Some(2.0));
    store.set(&MAXIMIZED, true);
    store.set(&WIDTH, 480.0);
    store.set(&TAB, "optics".to_owned());
    let sections = [("exposure", false), ("tone_curve", true)];
    store.set(&SECTIONS, sections.map(|(k, v)| (k.to_owned(), v)).into());
    let groups = BTreeMap::from([("mapping".to_owned(), true)]);
    store.set(&GROUPS, BTreeMap::from([("exposure".to_owned(), groups)]));
    store.set(&CHANNELS, vec![Channel::Blue, Channel::Red]);
    let keys = [("undo", vec!["Ctrl+K".to_owned()]), ("quit", Vec::new())];
    store.set(&KEYS, keys.map(|(k, v)| (k.to_owned(), v)).into());
}

/// Sets in `to` what `from` keeps of `setting`.
fn copy<T: Stored>(from: &Store, to: &mut Store, setting: &Setting<T>) {
    if let Some(value) = from.kept(setting) {
        to.set(setting, value);
    }
}

#[test]
fn a_missing_key_is_its_default_and_a_set_to_it_changes_nothing() {
    let folder = Folder::new("missing");
    let mut store = folder.open();
    assert!(store.warnings().is_empty());
    assert_eq!(store.get(&THEME), Theme::Dark);
    assert_eq!(store.get(&NAME), "system");
    assert_eq!(store.get(&SIZE), [1600.0, 1000.0]);
    assert_eq!(store.get(&POSITION), None);
    assert_eq!(
        store.get(&CHANNELS),
        [Channel::Red, Channel::Green, Channel::Blue]
    );
    assert_eq!(store.get(&KEYS), BTreeMap::new());
    assert_eq!(store.kept(&SCALE), None);
    store.set(&THEME, Theme::Dark);
    store.set(&SIZE, [1600.0, 1000.0]);
    store.set(&POSITION, None);
    store.set(&SECTIONS, BTreeMap::new());
    store.reset(&WIDTH);
    assert!(!store.dirty);
    // Changed and changed back: nothing kept, so nothing to write.
    store.set(&THEME, Theme::Light);
    store.set(&THEME, Theme::Dark);
    assert_eq!(store.kept(&THEME), None);
    store.flush();
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

#[test]
fn values_are_typed_by_their_statics_and_owned() {
    let folder = Folder::new("typed");
    let mut store = folder.open();
    everything(&mut store);
    assert_eq!(store.get(&TAB), "optics");
    assert_eq!(store.get(&CHANNELS), [Channel::Blue, Channel::Red]);
    assert_eq!(store.get(&KEYS)["undo"], ["Ctrl+K"]);
    assert_eq!(store.get(&POSITION), Some([-80.0, 50.0]));
    // A computed default is no value: a set keeps the computed one, a reset follows it.
    store.set(&WIDTH, 320.0);
    assert_eq!(store.kept(&WIDTH), Some(320.0));
    store.reset(&NAME);
    assert_eq!(
        (store.kept(&NAME), store.get(&NAME)),
        (None, "system".to_owned())
    );
    // An optional setting's None keeps nothing.
    store.set(&FACTOR, None);
    assert_eq!(store.kept(&FACTOR), None);
    store.flush();
    let read = folder.open();
    assert_eq!(read.get(&WIDTH), 320.0);
    assert!(read.get(&GROUPS)["exposure"]["mapping"]);
    assert_eq!((read.kept(&NAME), read.get(&FACTOR)), (None, None));
}

/// What the Settings dialog reads and writes without the statics' types: each value as
/// the file keeps it, set by the kind's reading and reset as a typed reset does.
#[test]
fn any_setting_is_read_set_and_reset_as_the_file_keeps_it() {
    let mut store = Store::nowhere(ALL);
    let (theme, scale): (&dyn Declared, &dyn Declared) = (&THEME, &SCALE);
    assert_eq!(store.value(theme), Some(Value::String("dark".into())));
    assert_eq!(theme.default_value(), Some(Value::String("dark".into())));
    assert_eq!(theme.options(), ["dark", "light", "high-contrast"]);
    assert!(scale.options().is_empty());
    assert!(store.set_value(theme, &Value::String("light".into())));
    assert_eq!(store.get(&THEME), Theme::Light);
    // A value its kind cannot read changes nothing.
    assert!(!store.set_value(theme, &Value::String("solarized".into())));
    assert!(!store.set_value(scale, &Value::Boolean(true)));
    assert_eq!(store.get(&THEME), Theme::Light);
    assert!(store.set_value(scale, &Value::Integer(2)));
    assert_eq!(store.value(scale), Some(Value::Float(2.0)));
    store.reset_value(theme);
    assert_eq!(store.kept(&THEME), None);
    // An optional setting's none is none.
    assert_eq!(store.value(&POSITION), None);
    assert_eq!(POSITION.default_value(), None);
    // A computed default is what it computes now.
    assert_eq!(NAME.default_value(), Some(Value::String("system".into())));
}

#[test]
#[should_panic(expected = "settings: elsewhere is in no registry this store was opened with")]
fn a_setting_of_no_registry_is_refused() {
    static ELSEWHERE: Setting<bool> = setting("elsewhere", Kind::Boolean, Is(false));
    Store::nowhere(ALL).get(&ELSEWHERE);
}

/// A file of every kind, as this build writes it, in the order of `toml`'s tables: read
/// back, it gives each value with no warning, and written afresh, the same bytes.
#[test]
fn every_kind_reads_and_writes_back_byte_for_byte() {
    let folder = Folder::new("every-kind");
    let mut store = folder.open();
    everything(&mut store);
    store.flush();
    let expected = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 1
name = \"mine\"
scale = 1.3
theme = \"high-contrast\"

[edit]
tab = \"optics\"

[edit.groups.exposure]
mapping = true

[edit.sections]
exposure = false
tone_curve = true

[keys]
quit = []
undo = [\"Ctrl+K\"]

[scopes]
channels = [\"blue\", \"red\"]

[tools_panel]
width = 480

[window]
maximized = true
position = [-80, 50]
scale_factor = 2.0
size = [1280, 800]
";
    assert_eq!(folder.text(), expected);
    let read = folder.open();
    assert!(read.warnings().is_empty(), "{:?}", read.warnings());
    let again = Folder::new("every-kind-again");
    let mut copied = again.open();
    copy(&read, &mut copied, &THEME);
    copy(&read, &mut copied, &NAME);
    copy(&read, &mut copied, &SCALE);
    copy(&read, &mut copied, &SIZE);
    copy(&read, &mut copied, &POSITION);
    copy(&read, &mut copied, &FACTOR);
    copy(&read, &mut copied, &MAXIMIZED);
    copy(&read, &mut copied, &WIDTH);
    copy(&read, &mut copied, &TAB);
    copy(&read, &mut copied, &SECTIONS);
    copy(&read, &mut copied, &GROUPS);
    copy(&read, &mut copied, &CHANNELS);
    copy(&read, &mut copied, &KEYS);
    copied.flush();
    assert_eq!(again.text(), expected);
}

#[test]
fn a_value_that_cannot_be_read_gets_its_default_with_a_warning_and_stays_until_changed() {
    let folder = Folder::holding(
        "unreadable",
        "version = 1\ntheme = \"solarized\"\nscale = \"big\"\n\
         [window]\nsize = [0, 600]\nscale_factor = -1\nmaximized = 1\n\
         [edit]\nsections = { exposure = \"open\", curve = true }\n\
         groups = { sample = true, exposure = { mapping = 1, shape = true } }\n\
         [scopes]\nchannels = [\"red\", \"ultraviolet\"]\n\
         [keys]\nundo = 4\nredo = \"Ctrl+R\"\n",
    );
    let mut store = folder.open();
    assert_eq!((store.get(&THEME), store.kept(&THEME)), (Theme::Dark, None));
    assert_eq!(store.get(&SCALE), 1.0);
    assert_eq!(store.kept(&SIZE), None);
    assert_eq!(store.get(&FACTOR), None);
    assert!(!store.get(&MAXIMIZED));
    let curve = BTreeMap::from([("curve".to_owned(), true)]);
    assert_eq!(store.get(&SECTIONS), curve);
    let shape = BTreeMap::from([("shape".to_owned(), true)]);
    let groups = BTreeMap::from([("exposure".to_owned(), shape)]);
    assert_eq!(store.get(&GROUPS), groups);
    assert_eq!(store.kept(&CHANNELS), None);
    // A single key may be written without its list.
    let redo = BTreeMap::from([("redo".to_owned(), vec!["Ctrl+R".to_owned()])]);
    assert_eq!(store.get(&KEYS), redo);
    assert_eq!(
        names(&store),
        [
            "theme",
            "scale",
            "window.size",
            "window.scale_factor",
            "window.maximized",
            "edit.sections.exposure",
            "edit.groups.exposure.mapping",
            "edit.groups.sample",
            "scopes.channels",
            "keys.undo",
        ]
    );
    assert_eq!(
        store.warnings()[0],
        "theme cannot be \"solarized\"; the default is used"
    );
    // Set as read, which a client does each frame: nothing changes.
    store.set(&THEME, store.get(&THEME));
    store.set(&SECTIONS, store.get(&SECTIONS));
    store.set(&KEYS, store.get(&KEYS));
    store.set(&CHANNELS, store.get(&CHANNELS));
    assert!(!store.dirty);
    // Another change leaves them in the file.
    store.set(&TAB, "optics".to_owned());
    store.flush();
    let table = folder.table();
    assert_eq!(table["theme"].as_str(), Some("solarized"));
    assert_eq!(table["scale"].as_str(), Some("big"));
    assert_eq!(table["window"]["size"][1].as_integer(), Some(600));
    assert_eq!(table["window"]["scale_factor"].as_integer(), Some(-1));
    assert_eq!(table["edit"]["sections"]["exposure"].as_str(), Some("open"));
    assert_eq!(table["edit"]["groups"]["sample"].as_bool(), Some(true));
    assert_eq!(table["scopes"]["channels"][1].as_str(), Some("ultraviolet"));
    assert_eq!(table["keys"]["undo"].as_integer(), Some(4));
    assert_eq!(table["keys"]["redo"].as_str(), Some("Ctrl+R"));
    assert_eq!(table["edit"]["tab"].as_str(), Some("optics"));
    // Until it changes, a table's entries one by one.
    let mut store = folder.open();
    store.set(&THEME, Theme::Light);
    let sections = [("curve", true), ("exposure", true)];
    store.set(&SECTIONS, sections.map(|(k, v)| (k.to_owned(), v)).into());
    store.flush();
    let table = folder.table();
    assert_eq!(table["theme"].as_str(), Some("light"));
    assert_eq!(table["edit"]["sections"]["exposure"].as_bool(), Some(true));
    assert_eq!(table["keys"]["undo"].as_integer(), Some(4));
}

#[test]
fn a_table_on_a_setting_s_path_that_is_something_else_cannot_be_read() {
    let folder = Folder::holding("not-a-table", "version = 1\nwindow = 3\n");
    let mut store = folder.open();
    assert_eq!(
        store.warnings(),
        ["window cannot be 3; the default is used"]
    );
    assert_eq!(store.get(&SIZE), [1600.0, 1000.0]);
    // Once a window setting changes, a table takes its place.
    store.set(&MAXIMIZED, true);
    store.flush();
    assert_eq!(folder.table()["window"]["maximized"].as_bool(), Some(true));
}

#[test]
fn a_number_out_of_range_reads_as_the_nearer_end() {
    let folder = Folder::holding(
        "out-of-range",
        "version = 1\nscale = 9.0\n[tools_panel]\nwidth = 100\n",
    );
    let mut store = folder.open();
    assert_eq!((store.get(&SCALE), store.kept(&WIDTH)), (3.0, Some(240.0)));
    assert_eq!(
        store.warnings(),
        [
            "scale 9 is out of range; 3 is used",
            "tools_panel.width 100 is out of range; 240 is used"
        ]
    );
    // What it is read as is what is kept, so it stays in the file until it changes.
    store.set(&SCALE, 3.0);
    store.set(&MAXIMIZED, true);
    store.flush();
    let table = folder.table();
    assert_eq!(table["scale"].as_float(), Some(9.0));
    assert_eq!(table["tools_panel"]["width"].as_integer(), Some(100));
}

#[test]
fn unknown_keys_stay() {
    let text = "version = 1\ntheme = \"light\"\ndensity = \"compact\"\n\
                [window]\nmonitor = \"DELL\"\n[workspace]\ntabs = [\"adjust\"]\n\
                [keys]\nfuture = [\"F13\"]\n";
    let folder = Folder::holding("unknown", text);
    // A table's own entries, as an action this build lacks, are the setting's.
    let loaded = load(folder.storage().as_mut(), ALL);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.unknown, ["density", "workspace", "window.monitor"]);
    let mut store = folder.open();
    assert_eq!(store.get(&THEME), Theme::Light);
    store.set(&THEME, Theme::Dark);
    store.flush();
    let table = folder.table();
    assert_eq!(table["density"].as_str(), Some("compact"));
    assert_eq!(table["window"]["monitor"].as_str(), Some("DELL"));
    assert_eq!(table["workspace"]["tabs"][0].as_str(), Some("adjust"));
    assert_eq!(table["keys"]["future"][0].as_str(), Some("F13"));
    assert_eq!(table["theme"].as_str(), Some("dark"));
}

#[test]
fn a_file_that_is_not_toml_is_set_aside_and_the_defaults_used() {
    for (name, damage) in [
        ("not-toml", b"theme = \"light\"\n[window\n".as_slice()),
        ("not-text", b"theme = \"\xff\xfe\"\n".as_slice()),
    ] {
        let folder = Folder::holding(name, damage);
        let store = folder.open();
        assert_eq!(store.get(&THEME), Theme::Dark, "{name}");
        assert_eq!(store.warnings().len(), 1, "{name}");
        let warning = &store.warnings()[0];
        assert!(warning.contains(".bak"), "{warning}");
        assert!(store.writer.is_some());
        assert_eq!(folder.files(), ["settings.toml.bak"], "{name}");
        let aside = std::fs::read(folder.0.join("settings.toml.bak")).expect("kept");
        assert_eq!(aside, damage, "{name}");
    }
    // The next change writes it alone; the damaged file stays aside.
    let folder = Folder::holding("damaged-then-changed", "[window\n");
    let mut store = folder.open();
    store.set(&THEME, Theme::Light);
    store.flush();
    assert_eq!(folder.files(), ["settings.toml", "settings.toml.bak"]);
    assert_eq!(folder.open().get(&THEME), Theme::Light);
}

#[test]
fn a_file_damaged_since_it_was_read_is_set_aside_and_written_as_it_was_read() {
    let folder = Folder::holding("damaged-since", "version = 1\nscale = 2\ndensity = 1\n");
    let mut store = folder.open();
    std::fs::write(folder.settings(), "[window\n").expect("damaged");
    store.set(&THEME, Theme::Light);
    store.flush();
    assert_eq!(folder.files(), ["settings.toml", "settings.toml.bak"]);
    let table = folder.table();
    assert_eq!(table["theme"].as_str(), Some("light"));
    assert_eq!(table["density"].as_integer(), Some(1));
    assert_eq!(table["scale"].as_integer(), Some(2));
}

/// Waits for what the writer thread does, for at most five seconds.
fn wait_for(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(5), "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_save_writes_before_it_returns_and_the_writer_goes_on() {
    let folder = Folder::new("saved");
    let mut store = folder.open();
    store.set(&SCALE, 1.5);
    store.save();
    assert_eq!(folder.table()["scale"].as_float(), Some(1.5));
    store.set(&THEME, Theme::Light);
    store.save();
    assert_eq!(folder.table()["theme"].as_str(), Some("light"));
    // The writer still takes what changes after, a second on.
    let start = Instant::now();
    store.set(&MAXIMIZED, true);
    store.poll(start);
    store.poll(start + DELAY);
    wait_for(|| std::fs::read_to_string(folder.settings()).is_ok_and(|t| t.contains("maximized")));
    let table = folder.table();
    assert_eq!(table["scale"].as_float(), Some(1.5));
    assert_eq!(table["theme"].as_str(), Some("light"));
}

#[test]
fn a_file_damaged_mid_session_keeps_this_session_s_earlier_writes() {
    let folder = Folder::holding("damaged-mid-session", "version = 1\ntheme = \"light\"\n");
    let mut store = folder.open();
    let start = Instant::now();
    store.set(&SCALE, 1.5);
    store.poll(start);
    store.poll(start + DELAY);
    // Damaged once the first write is in it.
    wait_for(|| std::fs::read_to_string(folder.settings()).is_ok_and(|t| t.contains("1.5")));
    std::fs::write(folder.settings(), "[window\n").expect("damaged");
    store.set(&TAB, "optics".to_owned());
    store.flush();
    assert_eq!(folder.files(), ["settings.toml", "settings.toml.bak"]);
    let table = folder.table();
    assert_eq!(table["theme"].as_str(), Some("light"));
    assert_eq!(table["scale"].as_float(), Some(1.5));
    assert_eq!(table["edit"]["tab"].as_str(), Some("optics"));
}

#[cfg(unix)]
fn set_mode(folder: &Folder, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let permissions = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(folder.settings(), permissions).expect("its mode");
}

#[cfg(unix)]
#[test]
fn a_file_only_its_owner_may_read_stays_so() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::holding("private", "version = 1\n");
    set_mode(&folder, 0o600);
    let mut store = folder.open();
    store.set(&THEME, Theme::Light);
    store.flush();
    let mode = std::fs::metadata(folder.settings())
        .expect("there")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    assert_eq!(folder.open().get(&THEME), Theme::Light);
}

#[cfg(unix)]
#[test]
fn a_read_only_file_is_read_and_never_overwritten() {
    let text = "version = 1\ntheme = \"light\"\n";
    let folder = Folder::holding("read-only", text);
    set_mode(&folder, 0o444);
    let mut store = folder.open();
    assert_eq!(store.get(&THEME), Theme::Light);
    assert_eq!(store.warnings(), ["read-only: read, never overwritten"]);
    assert!(store.writer.is_none());
    everything(&mut store);
    store.flush();
    assert_eq!(
        (folder.text().as_str(), folder.files()),
        (text, vec!["settings.toml".to_owned()])
    );
    // Nor one made read-only since it was read.
    let folder = Folder::holding("read-only-since", text);
    let mut store = folder.open();
    set_mode(&folder, 0o444);
    store.set(&SCALE, 2.0);
    store.flush();
    assert_eq!(folder.text(), text);
    // A damaged one is neither set aside nor written.
    let folder = Folder::holding("read-only-damaged", "[window\n");
    set_mode(&folder, 0o444);
    let mut store = folder.open();
    assert_eq!(store.warnings().len(), 1);
    assert!(
        store.warnings()[0].contains("read-only"),
        "{:?}",
        store.warnings()
    );
    store.set(&SCALE, 2.0);
    store.flush();
    assert_eq!(folder.files(), ["settings.toml"]);
    assert_eq!(folder.text(), "[window\n");
}

/// The CLI's store (decision 43): read by the file's rules, never written, whatever is
/// set and however the file is.
#[test]
fn a_store_that_never_writes_reads_by_the_same_rules_and_changes_nothing() {
    let text = "# mine\nversion = 1\ntheme = \"light\"\nscale = 9.0\ndensity = 1\n";
    let folder = Folder::holding("never-writes", text);
    // What a write that ended with its process left, which opening removes.
    let stale = folder.0.join("settings.toml.123-4.tmp");
    std::fs::write(&stale, "x").expect("written");
    let file = std::fs::File::options().write(true).open(&stale);
    let old = std::time::SystemTime::now() - Duration::from_secs(120);
    file.and_then(|f| f.set_modified(old)).expect("dated");
    let mut store = Store::read_only(folder.storage().as_ref(), ALL);
    assert_eq!((store.get(&THEME), store.get(&SCALE)), (Theme::Light, 3.0));
    assert_eq!(store.warnings(), ["scale 9 is out of range; 3 is used"]);
    // What is set is kept for the run alone.
    everything(&mut store);
    assert_eq!(store.get(&THEME), Theme::HighContrast);
    let start = Instant::now();
    store.poll(start);
    assert_eq!(store.poll(start + DELAY), None);
    store.flush();
    drop(store);
    assert_eq!(folder.text(), text);
    assert_eq!(folder.files(), ["settings.toml", "settings.toml.123-4.tmp"]);

    // A damaged file gives the defaults and stays as it is, never set aside.
    for (name, damage) in [
        (
            "never-writes-not-toml",
            b"theme = \"light\"\n[window\n".as_slice(),
        ),
        (
            "never-writes-not-text",
            b"theme = \"\xff\xfe\"\n".as_slice(),
        ),
    ] {
        let folder = Folder::holding(name, damage);
        let mut store = Store::read_only(folder.storage().as_ref(), ALL);
        assert_eq!(store.get(&THEME), Theme::Dark, "{name}");
        let warnings = store.warnings();
        assert!(
            warnings.len() == 1 && warnings[0].ends_with("defaults used, left as it is"),
            "{warnings:?}"
        );
        store.set(&THEME, Theme::Light);
        drop(store);
        assert_eq!(folder.files(), ["settings.toml"], "{name}");
        let kept = std::fs::read(folder.settings()).expect("there");
        assert_eq!(kept, damage, "{name}");
    }
    // Nothing stored: nothing written.
    let folder = Folder::new("never-writes-none");
    let mut store = Store::read_only(folder.storage().as_ref(), ALL);
    assert!(store.warnings().is_empty());
    everything(&mut store);
    drop(store);
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

fn conf(given: &[&str]) -> Result<Overrides, OverrideError> {
    Overrides::read(given, ALL)
}

/// `--conf`'s values by the setting's kind, with the file's rules: a text or a choice's
/// id as it is, `~` included; anything else as the file writes it.
#[test]
fn conf_values_are_read_by_their_kind_with_the_file_s_rules() {
    let overrides = conf(&[
        "theme=high-contrast",
        "name=~/mine",
        "edit.tab=",
        "scale=9",
        "window.maximized=true",
        "window.size=[1280, 800]",
        "window.position=[-80, 50]",
        "scopes.channels=[\"blue\"]",
        "keys={ undo = [\"Ctrl+K\"], redo = 4 }",
    ])
    .expect("read");
    let store = Store::nowhere(ALL).with_overrides(&overrides);
    assert_eq!(store.get(&THEME), Theme::HighContrast);
    assert_eq!(
        (store.get(&NAME), store.get(&TAB)),
        ("~/mine".into(), "".into())
    );
    assert!(store.get(&MAXIMIZED));
    assert_eq!(store.get(&SIZE), [1280.0, 800.0]);
    assert_eq!(store.get(&POSITION), Some([-80.0, 50.0]));
    assert_eq!(store.get(&CHANNELS), [Channel::Blue]);
    let undo = BTreeMap::from([("undo".to_owned(), vec!["Ctrl+K".to_owned()])]);
    assert_eq!(store.get(&KEYS), undo);
    // Out of range, the nearer end; a table's entry that cannot be read, left out.
    assert_eq!(store.get(&SCALE), 3.0);
    assert_eq!(
        overrides.warnings().collect::<Vec<_>>(),
        [
            "keys.redo cannot be 4; the default is used",
            "scale 9 is out of range; 3 is used"
        ]
    );
    assert_eq!(overrides.value(&SCALE), Some(Value::Float(3.0)));
    assert_eq!(overrides.value(&FACTOR), None);
}

/// A setting as text and back, as a utility's preset holds it: a text or a choice as
/// it is, anything else as the file writes it; a text its kind cannot read changes
/// nothing.
#[test]
fn a_setting_s_text_is_what_conf_takes_and_sets_it_back() {
    let mut store = Store::nowhere(ALL);
    assert_eq!(store.text(&THEME).as_deref(), Some("dark"));
    assert_eq!(store.text(&WIDTH).as_deref(), Some("320"));
    assert_eq!(store.text(&FACTOR), None);
    for (setting, text) in [
        (&THEME as &dyn Declared, "high-contrast"),
        (&TAB, "~/mine"),
        (&SCALE, "1.5"),
        (&MAXIMIZED, "true"),
        (&SIZE, "[1280, 800]"),
    ] {
        assert!(store.set_text(setting, text), "{text}");
        assert_eq!(store.text(setting).as_deref(), Some(text));
    }
    assert!(!store.set_text(&SCALE, "big"));
    assert!(!store.set_text(&THEME, "plaid"));
    assert_eq!(store.get(&SCALE), 1.5);
    assert_eq!(store.get(&THEME), Theme::HighContrast);
}

#[test]
fn a_conf_of_no_setting_or_of_a_value_that_cannot_be_read_is_refused_naming_it() {
    let unknown = |key: &str| Err(OverrideError::Unknown(key.to_owned()));
    let unreadable = |key: &str, value: &str| {
        Err(OverrideError::Unreadable {
            key: key.to_owned(),
            value: value.to_owned(),
        })
    };
    assert_eq!(conf(&["density=1"]).map(drop), unknown("density"));
    // A table's entry is no setting of its own.
    assert_eq!(conf(&["keys.undo=Ctrl+K"]).map(drop), unknown("keys.undo"));
    assert_eq!(conf(&[" scale=1"]).map(drop), unknown(" scale"));
    assert_eq!(
        conf(&["scale"]).map(drop),
        Err(OverrideError::Form("scale".to_owned()))
    );
    for (key, value) in [
        ("scale", "big"),
        ("scale", ""),
        ("scale", "inf"),
        // One value alone.
        ("scale", "1\nwindow.maximized = true"),
        // A choice's id exactly.
        ("theme", "Light"),
        ("window.maximized", "yes"),
        ("window.size", "[1200, 0]"),
        ("window.size", "1200"),
        ("scopes.channels", "[\"red\", \"ultraviolet\"]"),
        ("keys", "[]"),
    ] {
        let given = format!("{key}={value}");
        assert_eq!(conf(&[&given]).map(drop), unreadable(key, value), "{given}");
    }
    // Named as typed, each.
    let errors = [conf(&["density=1"]), conf(&["scale=big"]), conf(&["scale"])];
    let errors = errors.map(|e| e.expect_err("refused").to_string());
    assert_eq!(
        errors,
        [
            "--conf density: no setting this program reads",
            "--conf scale: cannot be \"big\"",
            "--conf \"scale\" is not KEY=VALUE",
        ]
    );
    // One that cannot be read is refused even when another follows it.
    assert_eq!(
        conf(&["scale=big", "scale=2"]).map(drop),
        unreadable("scale", "big")
    );
}

#[test]
fn the_last_conf_of_a_setting_counts() {
    let overrides = conf(&["scale=9", "theme=light", "scale=2.5"]).expect("read");
    let store = Store::nowhere(ALL).with_overrides(&overrides);
    assert_eq!((store.get(&SCALE), store.get(&THEME)), (2.5, Theme::Light));
    // The first's warning went with it.
    assert_eq!(overrides.warnings().count(), 0);
}

/// `--conf`, then the file, then the default; a flag of a setting's own, before all of
/// them, is its owner's (the engine's `--adapter`).
#[test]
fn a_conf_comes_before_the_file_and_the_file_before_the_default() {
    let folder = Folder::holding(
        "conf-precedence",
        "version = 1\nscale = 2\ntheme = \"light\"\n",
    );
    let overrides = conf(&["scale=1.5", "tools_panel.width=500"]).expect("read");
    let store = folder.open().with_overrides(&overrides);
    assert_eq!(store.get(&SCALE), 1.5);
    assert_eq!(store.get(&THEME), Theme::Light);
    assert_eq!(store.get(&TAB), "adjust");
    // Kept for the run, a computed default's too.
    assert_eq!(store.kept(&WIDTH), Some(500.0));
    let overridden: Vec<&str> = ALL
        .iter()
        .filter(|setting| store.overridden(**setting))
        .map(|setting| setting.id())
        .collect();
    assert_eq!(overridden, ["scale", "tools_panel.width"]);
    assert!(!store.overridden(&THEME));
    drop(store);
    let read = folder.open();
    assert_eq!((read.get(&SCALE), read.kept(&WIDTH)), (2.0, None));
}

/// A key read once to move it elsewhere reads the file's own value, never `--conf`'s
/// for the run, nor a default.
#[test]
fn kept_in_file_is_the_file_s_value_whatever_conf_gives() {
    let folder = Folder::holding("kept-in-file", "version = 1\nscale = 2\n");
    let overrides = conf(&["scale=1.5", "theme=light"]).expect("read");
    let store = folder.open().with_overrides(&overrides);
    assert_eq!(store.kept(&SCALE), Some(1.5));
    assert_eq!(store.kept_in_file(&SCALE), Some(2.0));
    assert_eq!(store.kept_in_file(&THEME), None);
}

/// `--conf`'s values are never written: a set or a reset of one is refused, the file
/// keeps its own, and the other settings are written as without them.
#[test]
fn a_conf_is_never_written_and_a_set_of_it_changes_nothing() {
    let text = "# mine\nversion = 1\nscale = 2\n";
    let folder = Folder::holding("conf-never-written", text);
    let overrides = conf(&["scale=1.5", "theme=light", "tools_panel.width=500"]);
    let overrides = overrides.expect("read");
    let mut store = folder.open().with_overrides(&overrides);
    // Set and reset alone: nothing to write, so the file stays, comment and all.
    store.set(&SCALE, 1.3);
    store.set(&THEME, Theme::Dark);
    store.reset(&THEME);
    store.reset(&WIDTH);
    assert!(!store.dirty);
    assert_eq!((store.get(&SCALE), store.get(&THEME)), (1.5, Theme::Light));
    store.flush();
    drop(store);
    assert_eq!(folder.text(), text);
    // With every other setting changed: those written, these as the file had them.
    let mut store = folder.open().with_overrides(&overrides);
    everything(&mut store);
    store.flush();
    assert_eq!(store.get(&SCALE), 1.5);
    let expected = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 1
name = \"mine\"
scale = 2

[edit]
tab = \"optics\"

[edit.groups.exposure]
mapping = true

[edit.sections]
exposure = false
tone_curve = true

[keys]
quit = []
undo = [\"Ctrl+K\"]

[scopes]
channels = [\"blue\", \"red\"]

[window]
maximized = true
position = [-80, 50]
scale_factor = 2.0
size = [1280, 800]
";
    assert_eq!(folder.text(), expected);
}

#[test]
fn stale_temporary_files_are_removed_as_the_store_opens() {
    let folder = Folder::holding("stale", "version = 1\n");
    let [stale, fresh, mine] = [
        "settings.toml.123-4.tmp",
        "settings.toml.124-5.tmp",
        "settings.toml.mine.tmp",
    ]
    .map(|name| folder.0.join(name));
    let old = std::time::SystemTime::now() - Duration::from_secs(120);
    for path in [&stale, &fresh, &mine] {
        std::fs::write(path, "x").expect("written");
    }
    for path in [&stale, &mine] {
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .expect("there");
        file.set_modified(old).expect("dated");
    }
    // Another Apertrust's under way, and a person's own, stay.
    let _store = folder.open();
    assert_eq!(
        folder.files(),
        [
            "settings.toml",
            "settings.toml.124-5.tmp",
            "settings.toml.mine.tmp"
        ]
    );
}

#[test]
fn two_storages_in_one_process_never_share_a_temporary_file() {
    let folder = Folder::new("one-process");
    let writers: Vec<_> = (0..4)
        .map(|i| {
            let mut storage = FileStorage::new(folder.settings());
            std::thread::spawn(move || {
                (0..50).all(|n| storage.write(&format!("version = 1\n# {i}-{n}\n")).is_ok())
            })
        })
        .collect();
    for writer in writers {
        assert!(writer.join().expect("joined"), "a write failed");
    }
    assert_eq!(
        folder.files(),
        ["settings.toml"],
        "no temporary file is left"
    );
}

#[test]
#[should_panic(expected = "settings: theme holds a value of another type")]
fn a_static_of_another_type_is_refused() {
    static THEME_AS_TEXT: Setting<&'static str> = setting("theme", Kind::Text, Is("dark"));
    Store::nowhere(ALL).set(&THEME_AS_TEXT, "light".to_owned());
}

#[test]
fn a_newer_version_is_read_but_never_overwritten() {
    let text =
        "version = 3\ntheme = \"light\"\nlayout = \"compact\"\n[window]\nsize = [1400, 900]\n";
    let folder = Folder::holding("newer", text);
    let mut store = folder.open();
    assert_eq!(store.get(&THEME), Theme::Light);
    assert_eq!(store.get(&SIZE), [1400.0, 900.0]);
    assert!(store.writer.is_none());
    assert!(
        store.warnings().iter().any(|w| w.contains("version 3")),
        "{:?}",
        store.warnings()
    );
    everything(&mut store);
    store.flush();
    assert_eq!(folder.text(), text);
    assert_eq!(folder.files(), ["settings.toml"]);
    // Nor one a newer Apertrust wrote since this one read it.
    let folder = Folder::holding("newer-since", "version = 1\n");
    let mut store = folder.open();
    std::fs::write(folder.settings(), text).expect("newer");
    store.set(&THEME, Theme::Dark);
    store.set(&SCALE, 2.0);
    store.flush();
    assert_eq!(folder.text(), text);
}

#[test]
fn a_version_that_cannot_be_read_is_read_as_the_first() {
    for (name, text, warning) in [
        (
            "version-missing",
            "theme = \"light\"\n",
            "version missing; read as version 1",
        ),
        (
            "version-text",
            "version = \"one\"\ntheme = \"light\"\n",
            "version \"one\" is no version; read as version 1",
        ),
        (
            "version-zero",
            "version = 0\ntheme = \"light\"\n",
            "version 0 is no version; read as version 1",
        ),
    ] {
        let folder = Folder::holding(name, text);
        let store = folder.open();
        assert_eq!(store.warnings(), [warning]);
        assert_eq!(store.get(&THEME), Theme::Light);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_never_overwritten() {
    let memory = Memory {
        unreadable: true,
        ..Memory::default()
    };
    let mut store = memory.open();
    assert_eq!(names(&store), ["cannot"]);
    assert!(store.warnings()[0].contains("not overwritten"));
    everything(&mut store);
    store.flush();
    assert_eq!(memory.writes(), 0);
}

#[test]
fn migrations_run_on_an_older_file_before_it_is_read() {
    // Each migrates from the version before it: the first from 1.
    for (i, migration) in MIGRATIONS.iter().enumerate() {
        assert_eq!(migration.from, i as i64 + 1, "migration {i}");
    }
    assert_eq!(VERSION, 1 + MIGRATIONS.len() as i64);
    assert_eq!(VERSION, 1);
    // A key that moved at version 2, and one that changed meaning at version 3.
    let moved = Migration {
        from: 1,
        migrate: |table| {
            if let Some(theme) = table.remove("colours") {
                table.insert("theme".to_owned(), theme);
            }
        },
    };
    let halved = Migration {
        from: 2,
        migrate: |table| {
            if let Some(Value::Float(scale)) = table.get_mut("scale") {
                *scale /= 2.0;
            }
        },
    };
    let migrations = [moved, halved];
    let table = |text: &str| text.parse::<Table>().expect("TOML");
    let mut one = table("colours = \"light\"\nscale = 3.0\n");
    migrate(&mut one, 1, &migrations);
    assert_eq!(one, table("theme = \"light\"\nscale = 1.5\n"));
    let mut two = table("colours = \"light\"\nscale = 3.0\n");
    migrate(&mut two, 2, &migrations);
    assert_eq!(two, table("colours = \"light\"\nscale = 1.5\n"));
}

#[test]
fn opening_and_closing_leaves_the_file_as_it_was() {
    let text = "# mine\nversion = 1\nscale = 2\ntheme = \"light\"\n[keys]\nredo = \"Ctrl+R\"\n";
    let folder = Folder::holding("unchanged", text);
    let mut store = folder.open();
    let start = Instant::now();
    // A change, undone before it stood still for a second.
    store.set(&SIZE, [800.0, 600.0]);
    assert_eq!(store.poll(start), Some(DELAY));
    store.reset(&SIZE);
    store.set(&KEYS, store.get(&KEYS));
    store.poll(start + Duration::from_millis(16));
    store.poll(start + DELAY * 2);
    store.flush();
    assert_eq!(folder.text(), text);
}

#[test]
fn nothing_is_written_per_frame_only_once_the_settings_stand_still() {
    let memory = Memory::default();
    let mut store = memory.open();
    let frame = Duration::from_millis(16);
    let start = Instant::now();
    assert_eq!(store.poll(start), None);
    // Sixty frames of a window being dragged: each frame changes the settings.
    let mut now = start;
    for i in 1..=60 {
        now = start + frame * i;
        store.set(&SIZE, [1000.0 + i as f32, 700.0]);
        assert_eq!(store.poll(now), Some(DELAY), "frame {i}");
    }
    // Then frames without a change, until a second has passed: handed over once.
    let last_change = now;
    let mut handed = Vec::new();
    for i in 1..=120 {
        now = last_change + frame * i;
        let waiting = store.changed.is_some();
        match store.poll(now) {
            Some(wait) => assert_eq!(wait, DELAY - frame * i),
            None if waiting => handed.push(now - last_change),
            None => {}
        }
    }
    assert_eq!(handed.len(), 1);
    assert!(handed[0] >= DELAY && handed[0] < DELAY + frame);
    // A change undone before the second is no change: back at its default, which the
    // file does not hold, it keeps nothing to write.
    store.set(&SCALE, 1.5);
    store.poll(now + frame);
    store.set(&SCALE, 1.0);
    assert_eq!(store.kept(&SCALE), None);
    store.poll(now + frame * 2);
    assert_eq!(store.poll(now + DELAY * 2), None);
    // A change the exit catches before its second is written then. The writer joins
    // what it has not written yet, so these are one write or two.
    store.set(&SCALE, 2.0);
    assert_eq!(store.poll(now + DELAY * 3), Some(DELAY));
    store.flush();
    assert!((1..=2).contains(&memory.writes()), "{}", memory.writes());
    let written = memory.open();
    assert_eq!(
        (written.get(&SIZE), written.get(&SCALE)),
        ([1060.0, 700.0], 2.0)
    );
}

#[test]
fn a_failed_write_is_tried_again_on_exit() {
    let memory = Memory::failing(1);
    let mut store = memory.open();
    let start = Instant::now();
    store.set(&THEME, Theme::Light);
    store.poll(start);
    store.poll(start + DELAY);
    // Nothing changed since: the exit tries the failed write once more.
    store.flush();
    assert_eq!(memory.open().get(&THEME), Theme::Light);
    assert_eq!(memory.writes(), 1);
}

#[test]
fn a_failed_write_is_tried_again_with_the_next_change() {
    let memory = Memory::failing(1);
    let mut store = memory.open();
    let start = Instant::now();
    store.set(&THEME, Theme::Light);
    store.poll(start);
    store.poll(start + DELAY);
    store.set(&SCALE, 1.5);
    store.poll(start + DELAY * 2);
    store.poll(start + DELAY * 3);
    store.flush();
    // The second write holds the first's change too.
    let written = memory.open();
    assert_eq!(
        (written.get(&THEME), written.get(&SCALE)),
        (Theme::Light, 1.5)
    );
}

/// What the Settings dialog says is not saved: a writable file nothing, a newer one or a
/// file that cannot be written its reason, and a write that fails until one succeeds.
#[test]
fn a_store_says_why_its_changes_are_not_saved() {
    let writable = Memory::default();
    assert_eq!(writable.open().unsaved(), None);
    assert_eq!(
        Folder::holding("v1", "version = 1\n").open().unsaved(),
        None
    );
    // Nowhere to keep anything, and a store that never writes, are meant so.
    assert_eq!(Store::nowhere(ALL).unsaved(), None);
    let folder = Folder::holding("v1-never-writes", "version = 1\n");
    assert_eq!(
        Store::read_only(folder.storage().as_ref(), ALL).unsaved(),
        None
    );

    let folder = Folder::holding("newer-unsaved", "version = 3\n");
    assert_eq!(folder.open().unsaved(), Some(Unsaved::Newer));

    let unreadable = Memory {
        unreadable: true,
        ..Memory::default()
    };
    assert_eq!(unreadable.open().unsaved(), Some(Unsaved::Unwritable));
}

#[cfg(unix)]
#[test]
fn a_read_only_file_is_unsaved_as_unwritable_also_when_made_so_since_it_was_read() {
    let folder = Folder::holding("read-only-unsaved", "version = 1\n");
    set_mode(&folder, 0o444);
    assert_eq!(folder.open().unsaved(), Some(Unsaved::Unwritable));

    let folder = Folder::holding("read-only-since-unsaved", "version = 1\n");
    let mut store = folder.open();
    assert_eq!(store.unsaved(), None);
    set_mode(&folder, 0o444);
    store.set(&SCALE, 2.0);
    store.save();
    assert_eq!(store.unsaved(), Some(Unsaved::Unwritable));
}

#[test]
fn a_file_made_newer_since_it_was_read_is_unsaved_as_newer() {
    let folder = Folder::holding("newer-since-unsaved", "version = 1\n");
    let mut store = folder.open();
    assert_eq!(store.unsaved(), None);
    std::fs::write(folder.settings(), "version = 3\n").expect("newer");
    store.set(&SCALE, 2.0);
    store.save();
    assert_eq!(store.unsaved(), Some(Unsaved::Newer));
}

#[test]
fn a_failed_write_is_unsaved_until_a_write_succeeds() {
    let memory = Memory::failing(1);
    let mut store = memory.open();
    assert_eq!(store.unsaved(), None);
    let start = Instant::now();
    store.set(&THEME, Theme::Light);
    store.poll(start);
    store.poll(start + DELAY);
    // The writer fails on its thread, and the store says so after.
    wait_for(|| store.unsaved().is_some());
    assert_eq!(store.unsaved(), Some(Unsaved::Unwritable));
    // The next change writes both, and the store is saved again.
    store.set(&SCALE, 1.5);
    store.poll(start + DELAY * 2);
    store.poll(start + DELAY * 3);
    wait_for(|| memory.writes() == 1);
    wait_for(|| store.unsaved().is_none());
    assert_eq!(memory.writes(), 1);
}

#[test]
fn a_write_that_changes_what_is_unsaved_wakes_the_client_once() {
    let memory = Memory::failing(1);
    let mut store = memory.open();
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    store.wake_with(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    let woke = || woken.load(Ordering::SeqCst);
    // A write that fails wakes it once the store says so.
    let start = Instant::now();
    store.set(&THEME, Theme::Light);
    store.poll(start);
    store.poll(start + DELAY);
    wait_for(|| woke() == 1);
    assert_eq!(store.unsaved(), Some(Unsaved::Unwritable));
    // The next write succeeds, and the store is saved again: woken once more.
    store.set(&SCALE, 1.5);
    store.poll(start + DELAY * 2);
    store.poll(start + DELAY * 3);
    wait_for(|| woke() == 2);
    assert_eq!(store.unsaved(), None);
    // A write that changes nothing of it wakes nothing.
    store.set(&SCALE, 2.0);
    store.save();
    assert_eq!(memory.writes(), 2);
    assert_eq!(woke(), 2);
}

#[test]
fn two_stores_on_one_file_merge_setting_by_setting() {
    let folder = Folder::new("two");
    let (mut one, mut two) = (folder.open(), folder.open());
    let undo = BTreeMap::from([("undo".to_owned(), vec!["Ctrl+K".to_owned()])]);
    one.set(&THEME, Theme::Light);
    one.set(&SECTIONS, BTreeMap::from([("exposure".to_owned(), false)]));
    one.set(&KEYS, undo);
    one.set(&TAB, "optics".to_owned());
    one.flush();
    two.set(&SCALE, 1.5);
    two.set(&SECTIONS, BTreeMap::from([("tone_curve".to_owned(), true)]));
    two.set(&KEYS, BTreeMap::from([("quit".to_owned(), Vec::new())]));
    // Both change one setting: the later's stays.
    two.set(&TAB, "detail".to_owned());
    two.flush();
    let both = folder.open();
    assert_eq!((both.get(&THEME), both.get(&SCALE)), (Theme::Light, 1.5));
    let sections = [("exposure", false), ("tone_curve", true)];
    let sections = sections.map(|(k, v)| (k.to_owned(), v));
    assert_eq!(both.get(&SECTIONS), BTreeMap::from(sections));
    assert_eq!(both.get(&KEYS).len(), 2);
    assert_eq!(both.get(&TAB), "detail");
    assert_eq!(
        folder.files(),
        ["settings.toml"],
        "no temporary file is left"
    );
}

/// Two stores change different halves of a group, as the app's reference is its L and its
/// photo: the file keeps the pair of the store that wrote last, whichever half it changed.
#[test]
fn two_stores_changing_different_halves_of_a_group_leave_one_store_s_whole() {
    let group: [&'static dyn Declared; 2] = [&SCALE, &TAB];
    for one_last in [false, true] {
        let folder = Folder::new(&format!("group-{one_last}"));
        let (mut one, mut two) = (folder.open(), folder.open());
        one.group(&group);
        two.group(&group);
        // Declared again, changing nothing.
        two.group(&group);
        one.set(&SCALE, 2.0);
        two.set(&TAB, "detail".to_owned());
        if one_last {
            two.flush();
            one.flush();
        } else {
            one.flush();
            two.flush();
        }
        let written = folder.open();
        let pair = (written.get(&SCALE), written.get(&TAB));
        // The store that wrote last holds the half it did not change as it read it.
        let last = if one_last {
            (2.0, "adjust")
        } else {
            (1.0, "detail")
        };
        assert_eq!(
            pair,
            (last.0, last.1.to_owned()),
            "one writes last: {one_last}"
        );
    }
}

/// Without a group the same two stores leave half of each, as every other setting does.
#[test]
fn settings_outside_a_group_are_written_by_what_changed() {
    let folder = Folder::new("no-group");
    let (mut one, mut two) = (folder.open(), folder.open());
    one.set(&SCALE, 2.0);
    one.flush();
    two.set(&TAB, "detail".to_owned());
    two.flush();
    let written = folder.open();
    let pair = (written.get(&SCALE), written.get(&TAB));
    assert_eq!(pair, (2.0, "detail".to_owned()));
}

/// A group is written only where one of its settings changed: a change outside it leaves
/// what another Apertrust wrote to it, and one of `--conf`'s is left out.
#[test]
fn a_group_is_written_only_where_one_of_its_settings_changed() {
    let folder = Folder::holding(
        "group-quiet",
        "version = 1
scale = 2.0
",
    );
    let group: [&'static dyn Declared; 2] = [&SCALE, &TAB];
    let mut one = folder.open();
    one.group(&group);
    let mut other = folder.open();
    other.set(&SCALE, 3.0);
    other.flush();
    one.set(&MAXIMIZED, true);
    one.flush();
    assert_eq!(folder.open().get(&SCALE), 3.0);

    let overrides = conf(&["scale=1.25"]).expect("read");
    let mut two = folder.open().with_overrides(&overrides);
    two.group(&group);
    two.set(&TAB, "detail".to_owned());
    two.flush();
    let written = folder.open();
    let pair = (written.get(&SCALE), written.get(&TAB));
    assert_eq!(pair, (3.0, "detail".to_owned()));
}

/// A group's setting is written whole when a failed write's changes are joined with the
/// next's, though its value is as the file held it.
#[test]
fn a_group_s_settings_survive_being_joined_unchanged() {
    let whole = |value: i64| {
        let mut job = Job::default();
        job.whole("scale", Some(&Value::Integer(value)));
        job
    };
    let job = join(Some(whole(1)), whole(1));
    assert!(!job.is_empty());
    let mut table: Table = "scale = 5
"
    .parse()
    .unwrap();
    merge(&mut table, &job);
    assert_eq!(table["scale"].as_integer(), Some(1));
}

#[test]
fn a_settings_file_that_is_a_link_stays_one() {
    if !crate::testing::links_allowed() {
        return;
    }
    let folder = Folder::new("link");
    let dotfiles = folder.0.join("dotfiles");
    std::fs::create_dir_all(&dotfiles).expect("a folder");
    std::fs::write(dotfiles.join("apertrust.toml"), "version = 1\n").expect("written");
    crate::testing::symlink("dotfiles/apertrust.toml", folder.settings()).expect("linked");
    let mut store = folder.open();
    store.set(&THEME, Theme::Light);
    store.flush();
    let meta = std::fs::symlink_metadata(folder.settings()).expect("there");
    assert!(meta.file_type().is_symlink());
    let target = std::fs::read_to_string(dotfiles.join("apertrust.toml")).expect("there");
    assert!(target.contains("theme = \"light\""), "{target}");
}
