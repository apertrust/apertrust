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

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use apertrust_base::settings::DELAY;
use apertrust_engine::session::ControlValue;
use apertrust_ui::components::{Scale, Scope, SortKey};
use eframe::egui::os::OperatingSystem;
use toml::{Table, Value};

use super::*;
use crate::PANEL_WIDTHS;
use crate::actions::{ActionId, Keymap, Shortcut};
use crate::testing::actions::registry;
use crate::testing::settings::Folder;

/// An accent chosen in place of the theme's.
const BLUE: Color32 = Color32::from_rgb(0x2F, 0x80, 0xED);

/// Settings with every field off its default.
#[expect(
    clippy::too_many_lines,
    reason = "a declaration of data, a value for each field"
)]
fn everything() -> Settings {
    Settings {
        theme: Builtin::HighContrast,
        accent: Some(BLUE),
        locale: Some(Locale::Pl),
        scale: 1.3,
        mode: Mode::Touch,
        marker: Marker::Triangle,
        menu_button: MenuButtonStyle::Menu,
        system_title_bar: true,
        toolbar_labels: false,
        window: Window {
            size: Some([1280.0, 800.0]),
            position: Some(Position {
                pixels: [-80.0, 50.0],
                scale_factor: 2.0,
            }),
            maximized: true,
        },
        settings_window: WindowPlace {
            position: Some(Position {
                pixels: [960.0, 520.0],
                scale_factor: 2.0,
            }),
            size: None,
        },
        jobs_window: WindowPlace {
            position: Some(Position {
                pixels: [1200.0, 160.0],
                scale_factor: 2.0,
            }),
            size: None,
        },
        log: Log {
            keep: true,
            domains: vec![
                apertrust_base::log::Domain::GPU,
                apertrust_base::log::Domain::MEMORY,
            ],
            window: WindowPlace {
                position: Some(Position {
                    pixels: [400.0, 300.0],
                    scale_factor: 2.0,
                }),
                size: Some([720.0, 400.0]),
            },
            folder: Some(PathBuf::from("/photos/logs")),
        },
        tab_names: false,
        wheel_scrolls_panel: false,
        single_tool: true,
        two_views_open_in: TwoViewsOpenIn::Graphs,
        show_hidden: true,
        panel_position: ToolsPanelPosition::Left,
        panel_shown: false,
        panel_width: Some(480.0),
        viewer: Viewer {
            margin: 16.0,
            proof_margin: 0.25,
            background: Some(apertrust_ui::Background::Medium),
        },
        guides: Guides {
            kind: apertrust_ui::guides::Guide::GoldenSpiral,
            flip: apertrust_ui::guides::GuideFlip::Both,
        },
        auto_adjust_skipped: vec!["exposure".to_owned(), "colour_balance".to_owned()],
        workspace: "portraits".to_owned(),
        edit: ViewState {
            sections: BTreeMap::from([("exposure".to_owned(), false), ("curves".to_owned(), true)]),
            groups: BTreeMap::from([(
                "exposure".to_owned(),
                BTreeMap::from([
                    ("area_exposure_mapping".to_owned(), true),
                    ("deflicker".to_owned(), false),
                ]),
            )]),
            show_as_sliders: BTreeMap::from([("tone_equalizer".to_owned(), false)]),
        },
        scopes: ScopeView {
            scope: Scope::Parade,
            scale: Scale::Logarithmic,
            channels: [true, false, true, true],
            shadow_clipping: true,
            highlight_clipping: true,
            gamut_clipping: true,
        },
        browser: BrowserSettings {
            sort: Sort {
                key: SortKey::FileName,
                descending: true,
            },
            thumbnails: ThumbnailSize::Large,
            rows: 3,
            position: BrowserPosition::Right,
            shown: false,
            columns: 2,
            labels: false,
            square_thumbnails: true,
        },
        keys: BTreeMap::from([
            ("undo".to_owned(), vec!["Ctrl+K".to_owned()]),
            ("quit".to_owned(), Vec::new()),
        ]),
        export: Values {
            path: "$(HOME)/proofs/$(FILE_NAME)".to_owned(),
            on_conflict: apertrust_export::settings::OnConflict::Skip,
            format: apertrust_export::settings::FileFormat::Png,
            jpeg_quality: 80,
            jpeg_subsample: apertrust_export::jpeg::Subsample::S420,
            png_bit_depth: apertrust_export::png::BitDepth::Sixteen,
            png_compression: 9,
            size_mode: apertrust_export::settings::SizeMode::Cm,
            width: 2048,
            height: 1365,
            dpi: 600,
            scale: "1/2".to_owned(),
            upscale: true,
            high_quality: true,
            profile: apertrust_export::settings::Profile::Srgb,
            notes: true,
        },
        metadata: crate::metadata::View {
            shown: vec!["software".to_owned()],
            hidden: vec!["aperture".to_owned()],
            open: vec!["basic".to_owned(), "gps".to_owned()],
        },
        tool_settings: {
            let mut settings = ToolSettings::default();
            settings.set("exposure", "picker_target", ControlValue::Choice(1));
            settings.set("exposure", "lightness", ControlValue::Number(42.5));
            let number = ControlValue::Number(62.5);
            settings.set("exposure", "reference_lightness", number);
            let photo = "/photos/IMG_2041.CR3".to_owned();
            settings.set_text("exposure", "reference_photo", photo);
            let mapping = "colour_calibration";
            settings.set(mapping, "picker_target", ControlValue::Choice(1));
            settings.set(mapping, "include_the_mixer", ControlValue::Bool(false));
            settings.set(mapping, "target_lightness", ControlValue::Number(60.5));
            settings.set(mapping, "target_hue", ControlValue::Number(40.0));
            settings.set(mapping, "target_chroma", ControlValue::Number(20.0));
            settings.set(mapping, "reference_lightness", ControlValue::Number(62.5));
            settings.set(mapping, "reference_hue", ControlValue::Number(40.0));
            settings.set(mapping, "reference_chroma", ControlValue::Number(20.0));
            let photo = "/photos/IMG_2041.CR3".to_owned();
            settings.set_text(mapping, "reference_photo", photo);
            settings.set("crop", "aspect_first_term", ControlValue::Number(3.0));
            settings.set("crop", "aspect_second_term", ControlValue::Number(2.0));
            settings.set("crop", "show_guides", ControlValue::Bool(true));
            settings
        },
        ask_before_overwrite: false,
        ask_before_discard: false,
        style_mode: StyleMode::Replace,
        rating_notes: RatingNotes {
            reject: "Out".to_owned(),
            stars: ["Maybe", "Fine", "Print candidates", "Keepers", "Portfolio"].map(str::to_owned),
            labels: ["Urgent", "Waiting", "Done", "Sky", "Sent to client"].map(str::to_owned),
        },
        import_column: 512.0,
        import_window: WindowPlace {
            position: None,
            size: Some([1100.0, 700.0]),
        },
        import_opens: ImportWindow::Inside,
        card_connected: CardConnected::Open,
        import: Import {
            base_folder: "/Volumes/Photos NAS".to_owned(),
            default_folder: "$(PICTURES_FOLDER)/Studio".to_owned(),
            subfolder: "$(IMPORT_NAME)".to_owned(),
            job_code: "Wedding".to_owned(),
            place: "/Volumes/EOS_DIGITAL".to_owned(),
            folder: "/Volumes/EOS_DIGITAL/DCIM".to_owned(),
        },
        help: Help {
            url: "http://localhost:4321".to_owned(),
            allowed: Some("http://localhost:4321".to_owned()),
            samples: Some(2),
        },
        display_profile: "/Library/ColorSync/Profiles/Display P3.icc".to_owned(),
        system_pointers: true,
    }
}

/// Opens `folder`'s settings, changes them to `changed` as a frame would, and ends as
/// the app does on exit.
fn change(folder: &Folder, changed: &Settings) {
    let (mut keeper, _) = Keeper::open(folder.storage());
    keeper.frame(Instant::now(), changed);
    keeper.flush();
}

/// The recent folders and the tab an earlier build kept are read for their move, and
/// left in the file as they are when the settings are written again.
#[test]
fn the_old_recent_folders_are_read_for_the_move_and_left_alone() {
    let folder = Folder::new("old-recents");
    let text = "version = 1\n\n[edit]\ntab = \"raw\"\n\n[library]\nrecent_folders = [\"/photos/b\", \"/photos/a\"]\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let old = [PathBuf::from("/photos/b"), PathBuf::from("/photos/a")];
    assert_eq!(keeper.old_recent_folders(), old);
    assert_eq!(keeper.old_tab().as_deref(), Some("raw"));
    let changed = Settings {
        tab_names: !settings.tab_names,
        ..settings
    };
    keeper.frame(Instant::now(), &changed);
    keeper.flush();
    assert!(
        folder
            .text()
            .contains("recent_folders = [\"/photos/b\", \"/photos/a\"]")
    );
    assert!(folder.text().contains("tab = \"raw\""));
    // A `--conf` value for one run never moves.
    let overrides = overrides(&["edit.tab=geometry".to_owned()]).expect("read");
    let (keeper, _) = Keeper::open_with(folder.storage(), &overrides);
    assert_eq!(keeper.old_tab().as_deref(), Some("raw"));
    let empty = Folder::new("old-tab-conf");
    let (keeper, _) = Keeper::open_with(empty.storage(), &overrides);
    assert_eq!(keeper.old_tab(), None);
}

/// The settings `text` holds, with what the store and the app warned of, each by the
/// setting's id, in the order they were read.
fn read(text: &str) -> (Settings, Vec<String>) {
    let folder = Folder::new(&format!("read-{:x}", hash(text)));
    std::fs::write(folder.settings(), text).expect("written");
    let (keeper, settings) = Keeper::open(folder.storage());
    let store = &keeper.store;
    let apps = warnings(store);
    let all = store.warnings().iter().chain(apps.iter().map(|(_, w)| w));
    let names = all.map(|w| w.split(' ').next().unwrap_or_default().to_owned());
    (settings, names.collect())
}

/// A name for a folder of `text`'s own, so tests that read at once never share one.
fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn the_schema_s_defaults_are_those_the_app_had() {
    use apertrust_ui::Theme;
    assert_eq!(
        Settings::default(),
        Settings {
            theme: Builtin::Dark,
            // The theme's own.
            accent: None,
            locale: None,
            scale: 1.0,
            // The platform's: Touch on Android, Standard where the tests run (decision 94).
            mode: Mode::default_on(OperatingSystem::from_target_os()),
            marker: Marker::Square,
            menu_button: MenuButtonStyle::Icon,
            system_title_bar: false,
            // A new user's Toolbar shows its labels (decision 92).
            toolbar_labels: true,
            window: Window {
                size: None,
                position: None,
                maximized: false,
            },
            settings_window: WindowPlace::default(),
            jobs_window: WindowPlace::default(),
            log: Log {
                keep: false,
                domains: ["gpu", "raw", "pipe", "perf", "settings", "control", "event"]
                    .map(|id| apertrust_base::settings::option(id, id))
                    .to_vec(),
                window: WindowPlace::default(),
                folder: None,
            },
            tab_names: true,
            wheel_scrolls_panel: true,
            single_tool: false,
            two_views_open_in: TwoViewsOpenIn::ToolsDefault,
            show_hidden: false,
            panel_position: ToolsPanelPosition::Right,
            panel_shown: true,
            panel_width: None,
            viewer: Viewer {
                margin: 10.0,
                proof_margin: 0.12,
                background: None,
            },
            // darktable's: rules of thirds, unflipped.
            guides: Guides {
                kind: apertrust_ui::guides::Guide::RulesOfThirds,
                flip: apertrust_ui::guides::GuideFlip::None,
            },
            // Every tool with an auto adjust checked but Colour calibration, which excludes
            // White balance (decision 143).
            auto_adjust_skipped: vec!["colour_calibration".to_owned()],
            workspace: "complete".to_owned(),
            edit: ViewState {
                sections: BTreeMap::new(),
                groups: BTreeMap::new(),
                show_as_sliders: BTreeMap::new(),
            },
            scopes: ScopeView::default(),
            browser: BrowserSettings {
                sort: Sort {
                    key: SortKey::CaptureTime,
                    descending: false,
                },
                thumbnails: ThumbnailSize::Medium,
                rows: 1,
                position: BrowserPosition::Left,
                shown: true,
                columns: 1,
                labels: true,
                square_thumbnails: false,
            },
            keys: BTreeMap::new(),
            export: Values::default(),
            metadata: crate::metadata::View::default(),
            // Exposure's Picker target at Middle grey, Lightness at darktable's 50 %, and no
            // reference; Colour calibration's Picker target at Neutral, darktable's middle
            // grey, taking the Mixer into account, and no reference; Crop's last
            // aspect Freehand, as darktable's unset keys, and its guides not shown.
            tool_settings: ToolSettings {
                values: BTreeMap::from([
                    (("exposure", "picker_target"), ControlValue::Choice(0)),
                    (("exposure", "lightness"), ControlValue::Number(50.0)),
                    (
                        ("colour_calibration", "picker_target"),
                        ControlValue::Choice(0)
                    ),
                    (
                        ("colour_calibration", "include_the_mixer"),
                        ControlValue::Bool(true)
                    ),
                    (
                        ("colour_calibration", "target_lightness"),
                        ControlValue::Number(50.0),
                    ),
                    (
                        ("colour_calibration", "target_hue"),
                        ControlValue::Number(0.0)
                    ),
                    (
                        ("colour_calibration", "target_chroma"),
                        ControlValue::Number(0.0)
                    ),
                    (("crop", "aspect_first_term"), ControlValue::Number(1.0)),
                    (("crop", "aspect_second_term"), ControlValue::Number(0.0)),
                    (("crop", "show_guides"), ControlValue::Bool(false)),
                ]),
                texts: BTreeMap::new(),
                overridden: BTreeSet::new(),
            },
            ask_before_overwrite: true,
            ask_before_discard: true,
            style_mode: StyleMode::Append,
            // No notes until the person gives them.
            rating_notes: RatingNotes::default(),
            import_column: 440.0,
            import_window: WindowPlace::default(),
            import_opens: ImportWindow::Separate,
            card_connected: CardConnected::Mark,
            import: Import::default(),
            // The Guide online, and no address agreed to yet.
            help: Help {
                url: "https://guide.apertrust.org".to_owned(),
                allowed: None,
                samples: None,
            },
            // The display's own profile, sRGB until a platform reads one (decision 26).
            display_profile: "system".to_owned(),
            system_pointers: false,
        }
    );
    // What the app takes where nothing is kept.
    assert_eq!(LOCALE.default(), crate::system_locale());
    assert_eq!(TOOLS_PANEL_WIDTH.default(), 320.0);
    assert_eq!(
        TOOLS_PANEL_WIDTH.default(),
        Theme::builtin(Builtin::Dark).sizes.tools_panel
    );
    // The workspace shown where none is kept, or the one kept is none.
    assert_eq!(WORKSPACE.default(), crate::workspaces::COMPLETE);
    assert!(EDIT_SECTIONS.default().is_empty());
    assert!(EDIT_GROUPS.default().is_empty());
    assert!(KEYS.default().is_empty());
    // So the store reads what nothing keeps as they are.
    assert_eq!(Keeper::nowhere().1, Settings::default());
}

/// The settings the app's own settings write: the app's and the export settings the
/// Export tool keeps. The engine's, and the page Settings last showed, the Settings
/// dialog keeps through the keeper (`Keeper::apply`), and so is reopening what was open
/// last, read once at the start (`Keeper::reopen_last`); the old recent folders and tab
/// are only read, for their move into `state.toml` (`Keeper::old_recent_folders`,
/// `Keeper::old_tab`).
fn declared() -> impl Iterator<Item = &'static str> {
    let export = apertrust_export::settings::registry::ALL.iter();
    let tools = apertrust_tools::settings::registry::ALL.iter();
    let import = apertrust_library::import::settings::registry::ALL.iter();
    let (page, old) = (SETTINGS_WINDOW_PAGE.id, LIBRARY_RECENT_FOLDERS.id);
    let (reopen, old_tab) = (LIBRARY_REOPEN_LAST.id, EDIT_TAB.id);
    registry::ALL
        .iter()
        .chain(export)
        .chain(tools)
        .chain(import)
        .map(|s| s.id())
        .filter(move |id| ![page, old, reopen, old_tab].contains(id))
}

/// Every setting of the schema is one of the app's or the export's, written once it
/// changes, and the file holds no key the schema lacks.
#[test]
fn the_schema_declares_every_key_the_app_reads_and_no_other() {
    let folder = Folder::new("declared");
    change(&folder, &everything());
    let table: Table = folder.text().parse().expect("TOML");
    let mut written = Vec::new();
    let mut tables = vec![(String::new(), &table)];
    while let Some((prefix, table)) = tables.pop() {
        for (key, value) in table {
            let id = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            if declared().any(|s| s == id) {
                written.push(id);
            } else if let Some(inner) = value.as_table() {
                tables.push((id, inner));
            } else {
                assert_eq!(id, "version", "a key the schema lacks");
            }
        }
    }
    written.sort();
    let mut declared: Vec<&str> = declared().collect();
    declared.sort();
    assert_eq!(written, declared);
}

/// Every key written as this version writes it, byte for byte: in the order of `toml`'s
/// tables, never the schema's. A file of every key read back writes the same bytes, and
/// a change to one leaves every other line as it was.
#[test]
#[expect(clippy::too_many_lines, reason = "one scenario, step by step")]
fn every_key_is_written_byte_for_byte_as_before() {
    let folder = Folder::new("every-key");
    change(&folder, &everything());
    let expected = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 2
accent = \"#2F80ED\"
locale = \"pl\"
scale = 1.3
theme = \"high-contrast\"
workspace = \"portraits\"

[auto_adjust]
skipped = [\"exposure\", \"colour_balance\"]

[browser]
columns = 2
descending = true
labels = false
position = \"right\"
rows = 3
shown = false
sort = \"file-name\"
square_thumbnails = true
thumbnails = \"large\"

[display]
profile = \"/Library/ColorSync/Profiles/Display P3.icc\"

[edit.groups.exposure]
area_exposure_mapping = true
deflicker = false

[edit.sections]
curves = true
exposure = false

[edit.show_as_sliders]
tone_equalizer = false

[export]
ask_before_overwrite = false
format = \"png\"
profile = \"srgb\"

[export.disk]
on_conflict = \"skip\"
path = \"$(HOME)/proofs/$(FILE_NAME)\"

[export.jpeg]
quality = 80
subsample = \"420\"

[export.metadata]
notes = true

[export.png]
bit_depth = \"16\"
compression = 9

[export.size]
dpi = 600
height = 1365
high_quality = true
mode = \"cm\"
scale = \"1/2\"
upscale = true
width = 2048

[guides]
flip = \"both\"
type = \"golden-spiral\"

[help]
allowed = \"http://localhost:4321\"
url = \"http://localhost:4321\"

[history]
ask_before_discard = false

[import]
base_folder = \"/Volumes/Photos NAS\"
card_connected = \"open\"
column_width = 512
default_folder = \"$(PICTURES_FOLDER)/Studio\"
folder = \"/Volumes/EOS_DIGITAL/DCIM\"
job_code = \"Wedding\"
place = \"/Volumes/EOS_DIGITAL\"
subfolder = \"$(IMPORT_NAME)\"
window = \"inside\"
window_size = [1100, 700]

[interface]
mode = \"touch\"
system_pointers = true

[jobs_window]
position = [1200, 160]
scale_factor = 2.0

[keys]
quit = []
undo = [\"Ctrl+K\"]

[labels.note]
blue = \"Sky\"
green = \"Done\"
purple = \"Sent to client\"
red = \"Urgent\"
yellow = \"Waiting\"

[log]
domains = [\"gpu\", \"memory\"]
keep = true

[log_window]
folder = \"/photos/logs\"
position = [400, 300]
scale_factor = 2.0
size = [720, 400]

[metadata]
hidden = [\"aperture\"]
open = [\"basic\", \"gps\"]
shown = [\"software\"]

[ratings.note]
reject = \"Out\"
stars_1 = \"Maybe\"
stars_2 = \"Fine\"
stars_3 = \"Print candidates\"
stars_4 = \"Keepers\"
stars_5 = \"Portfolio\"

[samples]
release = 2

[scopes]
channels = [\"red\", \"blue\", \"luminance\"]
gamut_clipping = true
graph = \"parade\"
highlight_clipping = true
scale = \"logarithmic\"
shadow_clipping = true

[settings_window]
position = [960, 520]
scale_factor = 2.0

[sliders]
marker = \"triangle\"

[styles]
mode = \"replace\"

[toolbar]
labels = false
menu_button = \"menu\"

[tools.colour_calibration]
include_the_mixer = false
picker_target = \"colour\"
reference_chroma = 20.0
reference_hue = 40.0
reference_lightness = 62.5
reference_photo = \"/photos/IMG_2041.CR3\"
target_chroma = 20.0
target_hue = 40.0
target_lightness = 60.5

[tools.crop]
aspect_first_term = 3
aspect_second_term = 2
show_guides = true

[tools.exposure]
lightness = 42.5
picker_target = \"lightness\"
reference_lightness = 62.5
reference_photo = \"/photos/IMG_2041.CR3\"

[tools_panel]
position = \"left\"
show_hidden = true
shown = false
single_tool = true
tab_names = false
two_views_open_in = \"graphs\"
wheel_scrolls_panel = false
width = 480

[viewer]
background = \"medium\"
margin = 16
proof_margin = 0.25

[window]
maximized = true
position = [-80, 50]
scale_factor = 2.0
size = [1280, 800]
system_title_bar = true
";
    assert_eq!(folder.text(), expected);
    // Read back, and written afresh: the same bytes.
    let (read, warnings) = read(expected);
    assert_eq!((&read, warnings.as_slice()), (&everything(), &[][..]));
    let again = Folder::new("every-key-again");
    change(&again, &read);
    assert_eq!(again.text(), expected);
    // One change: one line.
    change(&folder, &Settings { scale: 1.5, ..read });
    assert_eq!(
        folder.text(),
        expected.replace("scale = 1.3", "scale = 1.5")
    );
}

/// A version-1 file, from before the window's parts were named by their role (decision
/// 95): every renamed key, action id and Browse entry, under its old name.
const VERSION_1: &str = "\
version = 1
scale = 1.3

[central_panel]
background = \"white\"
margin = 24
proof_margin = 0.3

[edit.groups.browse]
folders = false

[edit.sections]
browse = false
exposure = true

[grid_panel]
columns = 2
descending = true
labels = false
position = \"bottom\"
rows = 3
sort = \"file-name\"
square_thumbnails = true
thumbnails = \"large\"

[keys]
grid-position-bottom = [\"Ctrl+3\"]
grid-position-left = [\"Ctrl+1\"]
grid-position-right = [\"Ctrl+2\"]
show-browse = [\"Shift+L\"]
undo = [\"Ctrl+K\"]

[side_panel]
tab_names = false
width = 480
";

/// A version-1 file keeps every value under its new name, and is written as version 2
/// with the new names alone at its next write.
#[test]
fn a_version_1_file_keeps_every_value_under_the_new_names() {
    let (read, warnings) = read(VERSION_1);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!read.tab_names);
    assert_eq!(read.panel_width, Some(480.0));
    assert_eq!(
        read.viewer,
        Viewer {
            margin: 24.0,
            proof_margin: 0.3,
            background: Some(apertrust_ui::Background::White),
        }
    );
    assert_eq!(
        read.browser,
        BrowserSettings {
            sort: Sort {
                key: SortKey::FileName,
                descending: true,
            },
            thumbnails: ThumbnailSize::Large,
            rows: 3,
            position: BrowserPosition::Bottom,
            shown: true,
            columns: 2,
            labels: false,
            square_thumbnails: true,
        }
    );
    let keys = |keys: &[(&str, &str)]| {
        keys.iter()
            .map(|(id, key)| ((*id).to_owned(), vec![(*key).to_owned()]))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        read.keys,
        keys(&[
            ("browser-position-bottom", "Ctrl+3"),
            ("browser-position-left", "Ctrl+1"),
            ("browser-position-right", "Ctrl+2"),
            ("show-collections", "Shift+L"),
            ("undo", "Ctrl+K"),
        ])
    );
    assert_eq!(
        read.edit.sections,
        BTreeMap::from([
            ("collections".to_owned(), false),
            ("exposure".to_owned(), true)
        ])
    );
    assert_eq!(
        read.edit.groups,
        BTreeMap::from([(
            "collections".to_owned(),
            BTreeMap::from([("folders".to_owned(), false)])
        )])
    );
    // Opened and closed, the file stays version 1; one change writes it as version 2.
    let folder = Folder::new("version-1");
    std::fs::write(folder.settings(), VERSION_1).expect("written");
    let (keeper, _) = Keeper::open(folder.storage());
    drop(keeper);
    assert_eq!(folder.text(), VERSION_1);
    let changed = Settings { scale: 1.5, ..read };
    change(&folder, &changed);
    let expected = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 2
scale = 1.5

[browser]
columns = 2
descending = true
labels = false
position = \"bottom\"
rows = 3
sort = \"file-name\"
square_thumbnails = true
thumbnails = \"large\"

[edit.groups.collections]
folders = false

[edit.sections]
collections = false
exposure = true

[keys]
browser-position-bottom = [\"Ctrl+3\"]
browser-position-left = [\"Ctrl+1\"]
browser-position-right = [\"Ctrl+2\"]
show-collections = [\"Shift+L\"]
undo = [\"Ctrl+K\"]

[tools_panel]
tab_names = false
width = 480

[viewer]
background = \"white\"
margin = 24
proof_margin = 0.3
";
    assert_eq!(folder.text(), expected);
    assert_eq!(Keeper::open(folder.storage()).1, changed);
}

/// A version-1 file holding an old key and its new one, as only a hand edit makes,
/// keeps the new one's value.
#[test]
fn of_an_old_key_and_its_new_one_the_new_one_wins() {
    let text = "version = 1\n\
        [central_panel]\nmargin = 24\n[viewer]\nmargin = 16\n\
        [keys]\nshow-browse = [\"Shift+L\"]\nshow-collections = [\"Shift+C\"]\n\
        [edit.sections]\nbrowse = false\ncollections = true\n";
    let (read, warnings) = read(text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(read.viewer.margin, 16.0);
    assert_eq!(read.keys["show-collections"], ["Shift+C"]);
    assert!(!read.keys.contains_key("show-browse"));
    assert_eq!(
        read.edit.sections,
        BTreeMap::from([("collections".to_owned(), true)])
    );
}

/// A file with no version, read as version 1, is migrated: its old keys keep their
/// values through a write of another setting and a reading again.
#[test]
fn a_file_with_no_version_is_migrated_as_version_1() {
    let text = "[side_panel]\nwidth = 480\n\
        [keys]\ngrid-position-right = [\"Ctrl+Alt+Shift+F8\"]\n";
    let (read, warnings) = read(text);
    assert_eq!(warnings, ["version"]);
    assert_eq!(read.panel_width, Some(480.0));
    let wanted = Shortcut::parse("Ctrl+Alt+Shift+F8").expect("a key");
    let (keymap, refused) = Keymap::load(registry(), OperatingSystem::Mac, &read.keys);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(keymap.keys(ActionId::BROWSER_POSITION[1]), [wanted]);

    let folder = Folder::new("no-version");
    std::fs::write(folder.settings(), text).expect("written");
    let (_, settings) = Keeper::open(folder.storage());
    let changed = Settings {
        scale: 1.5,
        ..settings
    };
    change(&folder, &changed);
    assert!(folder.text().contains("version = 2"), "{}", folder.text());
    let (_, again) = Keeper::open(folder.storage());
    assert_eq!(again, changed);
    assert_eq!(again.panel_width, Some(480.0));
    assert_eq!(again.keys["browser-position-right"], ["Ctrl+Alt+Shift+F8"]);
}

/// Browse's groups and Collections' both set, as only a hand edit makes, join: each of
/// Browse's kept where Collections' lacks it.
#[test]
fn browse_s_groups_join_collections_s() {
    let text = "version = 1\n\
        [edit.groups.browse]\nfolders = false\n\
        [edit.groups.collections]\nalbums = true\n";
    let (read, warnings) = read(text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        read.edit.groups,
        BTreeMap::from([(
            "collections".to_owned(),
            BTreeMap::from([("albums".to_owned(), true), ("folders".to_owned(), false)])
        )])
    );
}

/// `--conf` takes the new keys alone: an old one names no setting.
#[test]
fn conf_takes_the_new_keys_alone() {
    for old in [
        "side_panel.width=300",
        "central_panel.margin=16",
        "grid_panel.rows=2",
    ] {
        assert!(conf(&[old]).is_err(), "{old}");
    }
    assert!(
        conf(&[
            "tools_panel.width=300",
            "viewer.margin=16",
            "browser.rows=2"
        ])
        .is_ok()
    );
}

#[test]
fn settings_round_trip_through_a_file() {
    let folder = Folder::new("round-trip");
    change(&folder, &everything());
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings, everything());
    assert_eq!(
        folder.files(),
        ["settings.toml"],
        "no temporary file is left"
    );
    // Back to the defaults: what may be missing goes, and so do the tables emptied.
    change(&folder, &Settings::default());
    let text = folder.text();
    // The windows' positions go; the Browser's, a choice, stays at its default.
    for gone in ["locale", "position = [", "width = 480", "[edit", "[keys"] {
        assert!(!text.contains(gone), "{gone}: {text}");
    }
    assert_eq!(Keeper::open(folder.storage()).1, Settings::default());
}

#[test]
fn a_missing_file_gives_the_defaults_and_nothing_is_written_unchanged() {
    let folder = Folder::new("missing");
    let (keeper, settings) = Keeper::open(folder.storage());
    assert_eq!(settings, Settings::default());
    assert!(keeper.store.warnings().is_empty());
    drop(keeper);
    change(&folder, &Settings::default());
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

#[test]
fn opening_and_closing_leaves_the_file_as_it_was() {
    let folder = Folder::new("unchanged");
    // As a person wrote it: comments, an order, an integer scale, a key not in a list,
    // channels in an order of their own.
    let text = "# mine\nversion = 1\nscale = 2\ntheme = \"light\"\n\
                [scopes]\nchannels = [\"luminance\", \"red\", \"red\"]\n\
                [keys]\nredo = \"Ctrl+R\"\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    // The first frames show a window that has not settled, then the settings as read.
    let start = Instant::now();
    let unsettled = Settings {
        window: Window {
            size: Some([800.0, 600.0]),
            ..Window::default()
        },
        ..settings.clone()
    };
    keeper.frame(start, &unsettled);
    keeper.frame(start + Duration::from_millis(16), &settings);
    keeper.frame(start + DELAY * 2, &settings);
    keeper.flush();
    assert_eq!(folder.text(), text);
}

#[test]
fn a_value_that_cannot_be_read_is_left_at_its_default_with_a_warning() {
    let (s, names) = read(
        "version = 1\ntheme = \"solarized\"\nlocale = 3\nscale = 9.0\n\
         [window]\nsize = [1200]\nposition = [10, 20]\nmaximized = true\n\
         [tools_panel]\nwidth = 2000\n\
         [edit.sections]\nexposure = \"open\"\ncurve = true\n\
         [edit.groups]\nsample = true\n[edit.groups.exposure]\nmapping = 1\nshape = true\n\
         [keys]\nundo = 4\nredo = \"Ctrl+R\"\n",
    );
    assert_eq!(s.theme, Builtin::Dark);
    assert_eq!(s.locale, None);
    assert_eq!(s.scale, 3.0);
    assert_eq!(s.window.size, None);
    assert_eq!(s.window.position, None);
    assert!(s.window.maximized);
    // Out of range, the nearest width it can be dragged to.
    assert_eq!(s.panel_width, Some(*PANEL_WIDTHS.end()));
    assert_eq!(
        s.edit.sections,
        BTreeMap::from([("curve".to_owned(), true)])
    );
    assert_eq!(
        s.edit.groups,
        BTreeMap::from([(
            "exposure".to_owned(),
            BTreeMap::from([("shape".to_owned(), true)])
        )])
    );
    assert_eq!(
        s.keys,
        BTreeMap::from([("redo".to_owned(), vec!["Ctrl+R".to_owned()])])
    );
    // The store's, in the schema's order, then the app's own.
    assert_eq!(
        names,
        [
            "theme",
            "locale",
            "scale",
            "window.size",
            "tools_panel.width",
            "edit.sections.exposure",
            "edit.groups.exposure.mapping",
            "edit.groups.sample",
            "keys.undo",
            "window.position",
        ]
    );
    // A size of no area, or a scale factor of none, cannot be either.
    let (s, names) =
        read("version = 1\n[window]\nsize = [1200, 0]\nposition = [10, 20]\nscale_factor = 0\n");
    assert_eq!((s.window.size, s.window.position), (None, None));
    assert_eq!(
        names,
        ["window.size", "window.scale_factor", "window.position"]
    );
}

#[test]
fn the_scopes_view_is_kept_by_its_names_and_what_cannot_be_read_is_left_at_its_default() {
    let (read_, names) = read(
        "version = 1\n[scopes]\ngraph = \"waveform\"\nscale = \"logarithmic\"\n\
         channels = [\"luminance\", \"red\"]\nhighlight_clipping = true\n",
    );
    let shown = ScopeView {
        scope: Scope::Waveform,
        scale: Scale::Logarithmic,
        channels: [true, false, false, true],
        shadow_clipping: false,
        highlight_clipping: true,
        gamut_clipping: false,
    };
    assert_eq!(read_.scopes, shown);
    assert!(names.is_empty(), "{names:?}");
    // Every channel hidden is a view too.
    let (hidden, _) = read("version = 1\n[scopes]\nchannels = []\n");
    assert_eq!(hidden.scopes.channels, [false; 4]);

    let (read_, names) = read(
        "version = 1\n[scopes]\ngraph = \"bars\"\nscale = 2\n\
         channels = [\"red\", \"ultraviolet\"]\nshadow_clipping = \"on\"\n",
    );
    assert_eq!(read_.scopes, ScopeView::default());
    assert_eq!(
        names,
        [
            "scopes.graph",
            "scopes.scale",
            "scopes.channels",
            "scopes.shadow_clipping"
        ]
    );
    // Only what changed is written, by name.
    let folder = Folder::new("scopes-written");
    let changed = Settings {
        scopes: ScopeView {
            scope: Scope::Parade,
            ..ScopeView::default()
        },
        ..Settings::default()
    };
    change(&folder, &changed);
    let text = folder.text();
    assert!(text.ends_with("[scopes]\ngraph = \"parade\"\n"), "{text}");
}

#[test]
fn a_value_that_cannot_be_read_stays_until_the_user_changes_it() {
    let folder = Folder::new("unreadable");
    std::fs::write(
        folder.settings(),
        "version = 1\ntheme = \"solarized\"\nlocale = \"fr\"\n\
         [window]\nposition = [10, 20]\n\
         [tools_panel]\nwidth = \"wide\"\n\
         [edit]\ntab = 7\n[edit.sections]\nexposure = \"open\"\n[keys]\nundo = 4\n",
    )
    .expect("written");
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.panel_width, None);
    change(
        &folder,
        &Settings {
            scale: 1.5,
            ..settings.clone()
        },
    );
    let table: Table = folder.text().parse().expect("TOML");
    assert_eq!(table["scale"].as_float(), Some(1.5));
    assert_eq!(table["theme"].as_str(), Some("solarized"));
    assert_eq!(table["locale"].as_str(), Some("fr"));
    assert_eq!(
        table["window"]["position"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(table["tools_panel"]["width"].as_str(), Some("wide"));
    assert_eq!(table["edit"]["tab"].as_integer(), Some(7));
    assert_eq!(table["edit"]["sections"]["exposure"].as_str(), Some("open"));
    assert_eq!(table["keys"]["undo"].as_integer(), Some(4));
    // Until the user changes it.
    change(
        &folder,
        &Settings {
            theme: Builtin::Light,
            window: Window {
                position: Some(Position {
                    pixels: [30.0, 40.0],
                    scale_factor: 1.0,
                }),
                ..settings.window
            },
            ..settings
        },
    );
    let table: Table = folder.text().parse().expect("TOML");
    assert_eq!(table["theme"].as_str(), Some("light"));
    let position = Value::Array(vec![30.into(), 40.into()]);
    assert_eq!(table["window"]["position"], position);
    assert_eq!(table["window"]["scale_factor"].as_float(), Some(1.0));
}

/// A language's tag in any case, as BCP 47 has them, and as the app read it before the
/// store; a theme's id exactly.
#[test]
fn a_language_is_read_whatever_its_case() {
    let (settings, names) = read("version = 1\nlocale = \"UK\"\ntheme = \"Light\"\n");
    assert_eq!(
        (settings.locale, settings.theme),
        (Some(Locale::Uk), Builtin::Dark)
    );
    assert_eq!(names, ["theme"]);
}

/// The language is kept once the user chooses one, even the system's, and the Tools
/// panel's width once dragged, even to the theme's: computed defaults are no values.
#[test]
fn a_choice_equal_to_a_computed_default_is_kept() {
    let folder = Folder::new("computed");
    change(
        &folder,
        &Settings {
            locale: Some(crate::system_locale()),
            panel_width: Some(TOOLS_PANEL_WIDTH.default()),
            ..Settings::default()
        },
    );
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.locale, Some(crate::system_locale()));
    assert_eq!(settings.panel_width, Some(320.0));
}

/// The engine's settings share the app's file (decision 43): read by the app's store
/// with no warning, handed on as the engine's options, and kept as they are when the
/// app writes its own.
#[test]
fn the_engine_s_settings_are_read_from_the_app_s_file_and_kept() {
    use apertrust_engine::gpu::{AdapterChoice, Backend};
    let folder = Folder::new("engine");
    let text = "version = 1\nscale = 2\n[engine]\nadapter = \"Radeon\"\nbackend = \"vulkan\"\n\
                memory_budget = 4096\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    assert!(
        keeper.store.warnings().is_empty(),
        "{:?}",
        keeper.store.warnings()
    );
    let options = keeper.engine();
    let radeon = AdapterChoice::Preferred("Radeon".to_owned());
    assert_eq!(
        (options.gpu.adapter, options.budget),
        (radeon, Some(4096 << 20))
    );
    // Vulkan where this build has it and it finds an adapter, as on most Windows and
    // Linux machines; else Automatic.
    if std::env::var_os("WGPU_BACKEND").is_none() {
        let vulkan =
            if Backend::Vulkan.built() && apertrust_engine::gpu::finds_adapter(Backend::Vulkan) {
                Backend::Vulkan
            } else {
                Backend::Auto
            };
        assert_eq!(options.gpu.backend, vulkan);
    }
    keeper.frame(
        Instant::now(),
        &Settings {
            scale: 1.5,
            ..settings
        },
    );
    keeper.flush();
    let table: Table = folder.text().parse().expect("TOML");
    assert_eq!(table["scale"].as_float(), Some(1.5));
    assert_eq!(table["engine"]["adapter"].as_str(), Some("Radeon"));
    assert_eq!(table["engine"]["backend"].as_str(), Some("vulkan"));
    assert_eq!(table["engine"]["memory_budget"].as_integer(), Some(4096));
    // Nothing kept: the defaults, the budget measured from the GPU (decision 117).
    let options = Keeper::nowhere().0.engine();
    let defaults = (AdapterChoice::Any, Backend::Auto, None);
    let read = (options.gpu.adapter, options.gpu.backend, options.budget);
    assert_eq!(read, defaults);
}

fn conf(given: &[&str]) -> Result<Overrides, OverrideError> {
    let given: Vec<String> = given.iter().map(|g| (*g).to_owned()).collect();
    overrides(&given)
}

/// The Viewer's margins are 10 points and 0.2 of the slot's smaller side, as
/// darktable's darkroom has them (Proof margin's 40% less); the file or `--conf` sets
/// either, a number outside its range read as its nearer end, and neither is on a page
/// of the Settings dialog.
#[test]
fn the_viewer_s_margins_have_their_defaults_and_follow_the_file_and_conf() {
    let (_, settings) = Keeper::nowhere();
    assert_eq!(settings.viewer, Viewer::default());
    assert_eq!(
        (settings.viewer.margin, settings.viewer.proof_margin),
        (10.0, 0.12)
    );

    let folder = Folder::new("margins-file");
    let text = "version = 1\n[viewer]\nmargin = 24\nproof_margin = 0.3\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(
        settings.viewer,
        Viewer {
            margin: 24.0,
            proof_margin: 0.3,
            background: None
        }
    );

    // `--conf` over the file, and a value out of range at its nearer end.
    let overrides = conf(&["viewer.margin=16", "viewer.proof_margin=0.9"]).expect("read");
    let (keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert_eq!(
        settings.viewer,
        Viewer {
            margin: 16.0,
            proof_margin: 0.4,
            background: None
        }
    );
    assert!(keeper.store.overridden(&VIEWER_MARGIN));
    assert!(!keeper.store.overridden(&TOOLS_PANEL_TAB_NAMES));
    assert_eq!(folder.text(), text, "never written");
    // Without a file's value and without `--conf`, the default.
    let none = Folder::new("margins-conf");
    let overrides = conf(&["viewer.margin=0"]).expect("read");
    let (_, settings) = Keeper::open_with(none.storage(), &overrides);
    assert_eq!(settings.viewer.margin, 0.0);
    assert_eq!(settings.viewer.proof_margin, 0.12);
    assert!(conf(&["viewer.margin=wide"]).is_err());
}

/// Mouse wheel scrolls the Tools panel is on at first, kept off once turned off and read
/// so at the next start; `--conf` gives it for the run, its row's change refused and the
/// file keeping its own value.
#[test]
fn the_wheel_s_setting_is_kept_and_conf_gives_it_for_the_run() {
    let folder = Folder::new("wheel-scrolls-panel");
    let (_, settings) = Keeper::open(folder.storage());
    assert!(settings.wheel_scrolls_panel);
    let off = Settings {
        wheel_scrolls_panel: false,
        ..settings
    };
    change(&folder, &off);
    assert!(folder.text().contains("wheel_scrolls_panel = false"));
    let (_, settings) = Keeper::open(folder.storage());
    assert!(!settings.wheel_scrolls_panel);

    let overrides = conf(&["tools_panel.wheel_scrolls_panel=true"]).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert!(settings.wheel_scrolls_panel);
    assert!(keeper.store.overridden(&TOOLS_PANEL_WHEEL_SCROLLS_PANEL));
    let id = TOOLS_PANEL_WHEEL_SCROLLS_PANEL.id();
    let updated = keeper.apply(&settings, id, Some(&Value::Boolean(false)));
    assert!(updated.wheel_scrolls_panel);
    keeper.flush();
    assert!(folder.text().contains("wheel_scrolls_panel = false"));
}

/// A tool setting `--conf` gives keeps its value for the run: a change of its row and a
/// value a pick measured are refused, so the picker's commands carry `--conf`'s, and the
/// file keeps its own; the others change as ever.
#[test]
fn a_tool_setting_conf_gives_keeps_its_value_for_the_run() {
    let folder = Folder::new("tool-settings-conf");
    let text = "version = 1\n[tools.exposure]\nlightness = 30.0\n";
    std::fs::write(folder.settings(), text).expect("written");
    let overrides = conf(&["tools.exposure.picker_target=lightness"]).expect("read");
    let (mut keeper, mut settings) = Keeper::open_with(folder.storage(), &overrides);
    let kept = &mut settings.tool_settings;
    assert!(kept.overridden("exposure", "picker_target"));
    assert!(!kept.overridden("exposure", "lightness"));
    // Middle grey asked for from the row, and a lightness set.
    kept.set("exposure", "picker_target", ControlValue::Choice(0));
    kept.set("exposure", "lightness", ControlValue::Number(42.0));
    assert_eq!(
        kept.of("exposure"),
        [
            ("lightness", ControlValue::Number(42.0)),
            ("picker_target", ControlValue::Choice(1)),
        ]
    );
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    let written = folder.text();
    assert!(written.contains("lightness = 42.0"), "{written}");
    assert!(!written.contains("target"), "{written}");
}

#[test]
fn unrelated_dialog_changes_preserve_runtime_geometry_over_conf() {
    let folder = Folder::new("runtime-geometry-conf");
    let overrides = conf(&["scale=1.5", "tools_panel.width=300"]).unwrap();
    let (mut keeper, mut settings) = Keeper::open_with(folder.storage(), &overrides);
    settings.scale = 1.7;
    settings.panel_width = Some(350.0);
    let updated = keeper.apply(
        &settings,
        TOOLS_PANEL_TAB_NAMES.id(),
        Some(&toml::Value::Boolean(false)),
    );
    assert_eq!(updated.scale, 1.7);
    assert_eq!(updated.panel_width, Some(350.0));
    assert_eq!(keeper.store.get(&SCALE), 1.5);
    assert_eq!(keeper.store.get(&TOOLS_PANEL_WIDTH), 300.0);
    keeper.flush();
    assert!(!folder.text().contains("1.7"));
    assert!(!folder.text().contains("350"));
}

/// View › Touch Mode's choice outlives an unrelated dialog row when `--conf` set the mode.
#[test]
fn unrelated_dialog_changes_preserve_the_runtime_mode_over_conf() {
    let folder = Folder::new("runtime-mode-conf");
    let overrides = conf(&["interface.mode=touch"]).unwrap();
    let (mut keeper, mut settings) = Keeper::open_with(folder.storage(), &overrides);
    settings.mode = Mode::Standard;
    let updated = keeper.apply(
        &settings,
        TOOLS_PANEL_TAB_NAMES.id(),
        Some(&toml::Value::Boolean(false)),
    );
    assert_eq!(updated.mode, Mode::Standard);
    assert_eq!(keeper.store.get(&INTERFACE_MODE), Mode::Touch);
}

/// A frame hands Settings what the main window changed of its rows, as View › Touch Mode
/// does, and never what Settings changed itself, though the frame still holds the scale
/// it changed from, as egui takes a new one only at its next frame.
#[test]
fn a_frame_hands_settings_what_the_main_window_changed_alone() {
    let shown = super::shown();
    let (mut keeper, settings) = Keeper::nowhere();
    let now = Instant::now();
    let scale = Value::Float(1.5);
    keeper.apply(&settings, SCALE.id(), Some(&scale));
    let touch = Settings {
        mode: Mode::Touch,
        ..settings.clone()
    };
    let (_, changed) = keeper.frame_shown(now, &touch, &shown);
    assert_eq!(changed, [(INTERFACE_MODE.id(), Some("touch".into()))]);
    // The next frame's scale is the one Settings chose, which its row shows already.
    let scaled = Settings {
        scale: 1.5,
        ..touch
    };
    let (_, changed) = keeper.frame_shown(now, &scaled, &shown);
    assert_eq!(changed, [(SCALE.id(), Some(scale))]);
    let (_, changed) = keeper.frame_shown(now, &scaled, &shown);
    assert!(changed.is_empty(), "{changed:?}");
}

/// Picker target and Lightness survive a restart; an old `area_mode` key, which went
/// with darktable's measure mode (decision 88), is an unknown key: read as nothing,
/// Picker target at its default, and left in the file as it was.
#[test]
fn picker_target_is_kept_and_an_old_area_mode_key_left_alone() {
    let folder = Folder::new("picker-target");
    let text = "version = 1\n[tools.exposure]\narea_mode = \"measure\"\nlightness = 30.0\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, mut settings) = Keeper::open(folder.storage());
    let kept = &settings.tool_settings;
    assert_eq!(
        kept.of("exposure"),
        [
            ("lightness", ControlValue::Number(30.0)),
            ("picker_target", ControlValue::Choice(0)),
        ]
    );
    settings
        .tool_settings
        .set("exposure", "picker_target", ControlValue::Choice(1));
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    let written = folder.text();
    assert!(written.contains("area_mode = \"measure\""), "{written}");
    assert!(
        written.contains("picker_target = \"lightness\""),
        "{written}"
    );
    drop(keeper);
    let (_, again) = Keeper::open(folder.storage());
    assert_eq!(again.tool_settings, settings.tool_settings);
}

/// An old `cursors.pick.show_last`, Pick's Show the last pick, which went with the
/// picker cursors' one-shot pick (decision 104), is an unknown key: the file loads, and
/// a change written back leaves it in the file as it was.
#[test]
fn an_old_show_last_pick_key_is_left_alone() {
    let folder = Folder::new("show-last-pick");
    let text = "version = 2\n[cursors.pick]\nshow_last = false\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, mut settings) = Keeper::open(folder.storage());
    assert_eq!(settings, Settings::default());
    settings.ask_before_discard = false;
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    let written = folder.text();
    assert!(
        written.contains("[cursors.pick]\nshow_last = false\n"),
        "{written}"
    );
    assert!(written.contains("ask_before_discard = false"), "{written}");
}

/// Colour calibration's Picker group survives a restart: read from
/// `[tools.colour_calibration]` by each row's kind, and a change written back leaving every
/// other line as it was, byte for byte, read back as it was set.
#[test]
fn the_picker_group_is_kept_byte_for_byte() {
    let folder = Folder::new("picker-group");
    let text = "# Apertrust's settings. Apertrust writes here only what changes, without \
                comments;\n# keys it does not know stay.\n\nversion = 2\n\
                [tools.colour_calibration]\ninclude_the_mixer = false\npicker_target = \"reference\"\n\
                reference_chroma = 20.0\nreference_hue = 40.0\nreference_lightness = 62.5\n\
                reference_photo = \"/photos/IMG_2041.CR3\"\n\
                target_chroma = 20.0\ntarget_hue = 40.0\ntarget_lightness = 60.5\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, mut settings) = Keeper::open(folder.storage());
    assert_eq!(
        settings.tool_settings.of("colour_calibration"),
        [
            ("include_the_mixer", ControlValue::Bool(false)),
            ("picker_target", ControlValue::Choice(2)),
            ("reference_chroma", ControlValue::Number(20.0)),
            ("reference_hue", ControlValue::Number(40.0)),
            ("reference_lightness", ControlValue::Number(62.5)),
            ("target_chroma", ControlValue::Number(20.0)),
            ("target_hue", ControlValue::Number(40.0)),
            ("target_lightness", ControlValue::Number(60.5)),
        ]
    );
    // One changed, every other line as it was.
    settings.tool_settings.set(
        "colour_calibration",
        "target_hue",
        ControlValue::Number(120.0),
    );
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    assert_eq!(
        folder.text(),
        text.replace("target_hue = 40.0", "target_hue = 120.0")
    );
    drop(keeper);
    let (_, again) = Keeper::open(folder.storage());
    assert_eq!(again.tool_settings, settings.tool_settings);
}

/// A reference's L `--conf` gives comes with no photo, though the file names one: the
/// file keeps it, untouched (decision 88).
#[test]
fn a_reference_conf_gives_carries_no_photo_from_the_file() {
    let folder = Folder::new("reference-conf-photo");
    let text = "version = 1\n[tools.exposure]\nreference_lightness = 62.0\n\
                reference_photo = \"/photos/IMG_2041.CR3\"\n";
    std::fs::write(folder.settings(), text).expect("written");
    let overrides = conf(&["tools.exposure.reference_lightness=60"]).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    let kept = &settings.tool_settings;
    let given = Some(ControlValue::Number(60.0));
    assert_eq!(kept.get("exposure", "reference_lightness").cloned(), given);
    assert_eq!(kept.text("exposure", "reference_photo"), None);
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    assert_eq!(folder.text(), text);
    // With no `--conf`, the file's reference whole.
    let (_, settings) = Keeper::open(folder.storage());
    let photo = settings.tool_settings.text("exposure", "reference_photo");
    assert_eq!(photo, Some("/photos/IMG_2041.CR3"));
}

/// A reference is set and cleared whole (decision 88): measured with no photo known,
/// its L comes with no path, never beside the last photo's; and where `--conf` gives
/// either of its two settings, neither changes.
#[test]
fn a_reference_is_set_and_cleared_whole() {
    let keys = (&["reference_lightness"][..], "reference_photo");
    let measured = |l| [("reference_lightness", ControlValue::Number(l))];
    let mut kept = ToolSettings::default();
    let photo = "/photos/IMG_2041.CR3".to_owned();
    kept.set_reference("exposure", keys, &measured(62.0), Some(photo));
    kept.set_reference("exposure", keys, &measured(40.0), None);
    let lightness = kept.get("exposure", keys.0[0]).cloned();
    assert_eq!(lightness, Some(ControlValue::Number(40.0)));
    assert_eq!(kept.text("exposure", keys.1), None);
    kept.clear_reference("exposure", keys);
    assert_eq!(kept, ToolSettings::default());

    let folder = Folder::new("reference-conf");
    let overrides = conf(&["tools.exposure.reference_lightness=60"]).expect("read");
    let (_, settings) = Keeper::open_with(folder.storage(), &overrides);
    let mut kept = settings.tool_settings;
    let given = Some(ControlValue::Number(60.0));
    assert_eq!(kept.get("exposure", keys.0[0]).cloned(), given);
    let photo = "/photos/IMG_2041.CR3".to_owned();
    kept.set_reference("exposure", keys, &measured(62.0), Some(photo));
    kept.clear_reference("exposure", keys);
    assert_eq!(kept.get("exposure", keys.0[0]).cloned(), given);
    assert_eq!(kept.text("exposure", keys.1), None);
}

/// A reference (decision 88): none until one is set, its L sent with the picker's
/// commands and its photo's path never; both survive a restart, and clearing removes
/// both keys from the file.
#[test]
fn a_reference_is_kept_across_a_restart_and_cleared_whole() {
    let folder = Folder::new("reference");
    let (mut keeper, mut settings) = Keeper::open(folder.storage());
    let kept = &mut settings.tool_settings;
    assert_eq!(kept.get("exposure", "reference_lightness"), None);
    assert_eq!(kept.text("exposure", "reference_photo"), None);
    kept.set(
        "exposure",
        "reference_lightness",
        ControlValue::Number(62.5),
    );
    let photo = "/photos/IMG_2041.CR3";
    kept.set_text("exposure", "reference_photo", photo.to_owned());
    // A text is no setting a pick reads.
    assert!(
        kept.of("exposure")
            .iter()
            .all(|(s, _)| *s != "reference_photo")
    );
    assert!(
        kept.of("exposure")
            .contains(&("reference_lightness", ControlValue::Number(62.5)))
    );
    keeper.frame(Instant::now(), &settings);
    keeper.flush();
    drop(keeper);
    let (mut keeper, mut again) = Keeper::open(folder.storage());
    assert_eq!(again.tool_settings, settings.tool_settings);
    assert_eq!(again.tool_settings.texts().collect::<Vec<_>>(), [photo]);
    again.tool_settings.clear("exposure", "reference_lightness");
    again.tool_settings.clear("exposure", "reference_photo");
    keeper.frame(Instant::now(), &again);
    keeper.flush();
    let written = folder.text();
    assert!(!written.contains("reference"), "{written}");
    drop(keeper);
    let (_, cleared) = Keeper::open(folder.storage());
    assert_eq!(cleared.tool_settings, ToolSettings::default());
}

/// Two running Apertrusts change different halves of the same reference, one its L and
/// the other its photo: whichever writes last, the file holds its pair whole, never one's
/// L beside the other's photo (decision 88).
#[test]
fn two_keepers_changing_a_reference_s_halves_leave_one_pair() {
    let keys = (&["reference_lightness"][..], "reference_photo");
    let measured = |l| [("reference_lightness", ControlValue::Number(l))];
    let (a, b) = ("/photos/A.CR3", "/photos/B.CR3");
    for one_last in [false, true] {
        let folder = Folder::new(&format!("reference-two-{one_last}"));
        let (mut seed, mut settings) = Keeper::open(folder.storage());
        settings
            .tool_settings
            .set_reference("exposure", keys, &measured(40.0), Some(a.to_owned()));
        seed.frame(Instant::now(), &settings);
        seed.flush();
        drop(seed);
        let (mut one, mut ones) = Keeper::open(folder.storage());
        let (mut two, mut twos) = Keeper::open(folder.storage());
        // One measures a new L on the same photo; two keeps that L and turns to another.
        let kept = &mut ones.tool_settings;
        kept.set_reference("exposure", keys, &measured(62.0), Some(a.to_owned()));
        let kept = &mut twos.tool_settings;
        kept.set_reference("exposure", keys, &measured(40.0), Some(b.to_owned()));
        one.frame(Instant::now(), &ones);
        two.frame(Instant::now(), &twos);
        let (first, second) = if one_last {
            (&mut two, &mut one)
        } else {
            (&mut one, &mut two)
        };
        first.flush();
        second.flush();
        let (_, written) = Keeper::open(folder.storage());
        let kept = written.tool_settings;
        let pair = (
            kept.get("exposure", keys.0[0]).cloned(),
            kept.text("exposure", keys.1),
        );
        let last = if one_last {
            (ControlValue::Number(62.0), a)
        } else {
            (ControlValue::Number(40.0), b)
        };
        assert_eq!(
            pair,
            (Some(last.0), Some(last.1)),
            "one writes last: {one_last}"
        );
    }
}

#[test]
fn the_background_follows_the_theme_until_one_is_chosen() {
    use apertrust_ui::Background;
    assert_eq!(VIEWER_BACKGROUND.default(), Background::Dark);
    let (_, settings) = Keeper::nowhere();
    assert_eq!(settings.viewer.background, None);

    let folder = Folder::new("background-file");
    let text = "version = 1\n[viewer]\nbackground = \"very-dark\"\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.viewer.background, Some(Background::VeryDark));

    let overrides = conf(&["viewer.background=white"]).expect("read");
    let (_, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert_eq!(settings.viewer.background, Some(Background::White));
    assert!(conf(&["viewer.background=grey"]).is_err());
}

/// The accent is the theme's own until one is chosen, kept as `#RRGGBB` once it is,
/// read back at the next start, and removed from the file by its reset, the theme's own
/// again then and at the next start.
#[test]
fn the_accent_is_kept_as_rrggbb_and_its_reset_removes_it() {
    let folder = Folder::new("accent-kept");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.accent, None);
    let settings = keeper.apply(&settings, "accent", Some(&"#2F80ED".into()));
    assert_eq!(settings.accent, Some(BLUE));
    keeper.flush();
    assert!(folder.text().contains("\naccent = \"#2F80ED\"\n"));
    // The next start.
    let (mut keeper, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.accent, Some(BLUE));
    let settings = keeper.apply(&settings, "accent", None);
    assert_eq!(settings.accent, None);
    keeper.flush();
    assert!(!folder.text().contains("accent"), "{}", folder.text());
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.accent, None);
    // A frame's accent is written upper case, as the theme files write theirs, and read
    // in either case.
    let written = Folder::new("accent-written");
    let yellow = Color32::from_rgb(0xAB, 0xCD, 0x0F);
    let changed = Settings {
        accent: Some(yellow),
        ..Settings::default()
    };
    change(&written, &changed);
    assert!(written.text().contains("\naccent = \"#ABCD0F\"\n"));
    let (read_, names) = read("version = 2\naccent = \"#abcd0f\"\n");
    assert_eq!((read_.accent, names.as_slice()), (Some(yellow), &[][..]));
}

/// An accent that is no `#RRGGBB`, a colour with its alpha among them, is warned of and
/// the theme's own used, as any value that cannot be read gets its default; it stays in
/// the file until the user changes it. `--conf` gives one for the run.
#[test]
fn an_accent_that_is_no_rrggbb_is_warned_of_and_stays() {
    for text in ["\"teal\"", "\"#2F80ED80\"", "\"#2F80E\"", "3"] {
        let (settings, names) = read(&format!("version = 2\naccent = {text}\n"));
        assert_eq!((settings.accent, names), (None, vec!["accent".to_owned()]));
    }
    let folder = Folder::new("accent-unreadable");
    std::fs::write(folder.settings(), "version = 2\naccent = \"teal\"\n").expect("written");
    let (_, settings) = Keeper::open(folder.storage());
    change(
        &folder,
        &Settings {
            scale: 1.5,
            ..settings.clone()
        },
    );
    let table: Table = folder.text().parse().expect("TOML");
    assert_eq!(table["accent"].as_str(), Some("teal"));
    change(
        &folder,
        &Settings {
            accent: Some(BLUE),
            ..settings
        },
    );
    let table: Table = folder.text().parse().expect("TOML");
    assert_eq!(table["accent"].as_str(), Some("#2F80ED"));

    let overrides = conf(&["accent=#2F80ED"]).expect("read");
    let (_, settings) = Keeper::open_with(Folder::new("accent-conf").storage(), &overrides);
    assert_eq!(settings.accent, Some(BLUE));
    let overrides = conf(&["accent=teal"]).expect("a text");
    let (keeper, settings) =
        Keeper::open_with(Folder::new("accent-conf-teal").storage(), &overrides);
    assert_eq!(settings.accent, None);
    let warned = warnings(&keeper.store);
    assert_eq!(
        warned.iter().map(|(from, _)| *from).collect::<Vec<_>>(),
        [CONF_FLAG]
    );
}

/// `--conf` sets the app's settings and the engine's for the run, over the file: what
/// the app shows and the engine takes, reported as overridden, and never written, so a
/// change the user makes to one leaves the file's value as it is, byte for byte, while
/// the others are written (decision 43).
#[test]
fn a_conf_wins_over_the_file_and_is_never_written() {
    use apertrust_engine::settings::Source;
    let folder = Folder::new("conf");
    let text = "version = 1\nscale = 2\n[engine]\nmemory_budget = 4096\n";
    std::fs::write(folder.settings(), text).expect("written");
    let given = ["scale=1.5", "theme=light", "engine.memory_budget=1024"];
    let overrides = conf(&given).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert_eq!((settings.scale, settings.theme), (1.5, Builtin::Light));
    assert!(keeper.store.overridden(&SCALE) && keeper.store.overridden(&THEME));
    assert!(!keeper.store.overridden(&TOOLS_PANEL_TAB_NAMES));
    let options = keeper.engine();
    assert_eq!(options.budget, Some(1024 << 20));
    assert_eq!(options.sources[1], Source::Conf);
    // The user zooms and changes the theme back, and hides the tabs' names.
    let changed = Settings {
        scale: 1.7,
        theme: Builtin::Dark,
        tab_names: false,
        ..settings
    };
    keeper.frame(Instant::now(), &changed);
    keeper.flush();
    let expected = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 2
scale = 2

[engine]
memory_budget = 4096

[tools_panel]
tab_names = false
";
    assert_eq!(folder.text(), expected);
    // Read without them, the file's own.
    let (keeper, settings) = Keeper::open(folder.storage());
    assert_eq!((settings.scale, settings.theme), (2.0, Builtin::Dark));
    assert_eq!(keeper.engine().budget, Some(4096 << 20));

    // A file without the setting never gains it.
    let folder = Folder::new("conf-none");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    let resized = Settings {
        scale: 1.6,
        window: Window {
            size: Some([1280.0, 800.0]),
            ..settings.window
        },
        ..settings
    };
    keeper.frame(Instant::now(), &resized);
    keeper.flush();
    let table: Table = folder.text().parse().expect("TOML");
    assert!(!table.contains_key("scale") && !table.contains_key("theme"));
    assert!(!table.contains_key("engine"));
    assert_eq!(table["window"]["size"][0].as_integer(), Some(1280));
}

/// Don't ask again turns `export.ask_before_overwrite` off in the file, where the next
/// run reads it; with `--conf` giving the setting, the run keeps asking and the file is
/// not written (`alerts::Question`).
#[test]
fn a_yes_that_stops_the_overwrite_question_is_kept_unless_conf_gives_the_setting() {
    use crate::alerts::{Purpose, Question};
    use crate::dialog_host::Answer;
    let table = |folder: &Folder| -> Table { folder.text().parse().expect("TOML") };

    let folder = Folder::new("ask-overwrite");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    assert!(settings.ask_before_overwrite);
    let mut overwrite = Question::overwrite(settings.ask_before_overwrite, false);
    overwrite.answered(Purpose::Overwrite, Answer::Ticked(0));
    let stopped = Settings {
        ask_before_overwrite: overwrite.asks(),
        ..settings
    };
    keeper.frame(Instant::now(), &stopped);
    keeper.flush();
    assert_eq!(
        table(&folder)["export"]["ask_before_overwrite"].as_bool(),
        Some(false)
    );
    // The next run reads it.
    let (_, next) = Keeper::open(folder.storage());
    assert!(!next.ask_before_overwrite);

    // Given by `--conf`, true over a file that says false: the run asks, and the file
    // keeps its own.
    let text = "version = 1\n[export]\nask_before_overwrite = false\n";
    let folder = Folder::new("ask-overwrite-conf");
    std::fs::write(folder.settings(), text).expect("written");
    let overrides = conf(&["export.ask_before_overwrite=true"]).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert!(settings.ask_before_overwrite);
    assert!(keeper.overridden(&EXPORT_ASK_BEFORE_OVERWRITE));
    let mut overwrite = Question::overwrite(settings.ask_before_overwrite, true);
    overwrite.answered(Purpose::Overwrite, Answer::Ticked(0));
    assert!(overwrite.asks());
    let same = Settings {
        ask_before_overwrite: overwrite.asks(),
        tab_names: false,
        ..settings
    };
    keeper.frame(Instant::now(), &same);
    keeper.flush();
    assert_eq!(
        table(&folder)["export"]["ask_before_overwrite"].as_bool(),
        Some(false)
    );
}

/// The window's position and its scale factor are kept together, so while `--conf`
/// gives either, the window's moves write neither: the file never holds one without
/// the other.
#[test]
fn a_conf_of_half_the_window_s_position_keeps_the_pair_as_the_file_has_it() {
    let moved = |settings: &Settings| Settings {
        window: Window {
            position: Some(Position {
                pixels: [50.0, 60.0],
                scale_factor: 2.0,
            }),
            ..settings.window
        },
        // Something else changes, so the file is written.
        tab_names: false,
        ..settings.clone()
    };
    // The pair in the file, the position given.
    let folder = Folder::new("conf-position");
    let text = "version = 1\n[window]\nposition = [10, 20]\nscale_factor = 1.0\n";
    std::fs::write(folder.settings(), text).expect("written");
    let overrides = conf(&["window.position=[30, 40]"]).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    let given = Position {
        pixels: [30.0, 40.0],
        scale_factor: 1.0,
    };
    assert_eq!(settings.window.position, Some(given));
    keeper.frame(Instant::now(), &moved(&settings));
    keeper.flush();
    let table: Table = folder.text().parse().expect("TOML");
    let pair = (
        &table["window"]["position"],
        &table["window"]["scale_factor"],
    );
    let file = (
        &Value::Array(vec![10.into(), 20.into()]),
        &Value::Float(1.0),
    );
    assert_eq!(pair, file);
    assert_eq!(table["tools_panel"]["tab_names"].as_bool(), Some(false));

    // An empty file, the scale factor given.
    let folder = Folder::new("conf-scale-factor");
    let overrides = conf(&["window.scale_factor=2"]).expect("read");
    let (mut keeper, settings) = Keeper::open_with(folder.storage(), &overrides);
    assert_eq!(settings.window.position, None);
    keeper.frame(Instant::now(), &moved(&settings));
    keeper.flush();
    let table: Table = folder.text().parse().expect("TOML");
    assert!(!table.contains_key("window"), "{table}");

    // A position given without a scale factor is warned of as `--conf`'s.
    let overrides = conf(&["window.position=[30, 40]"]).expect("read");
    let (keeper, settings) = Keeper::open_in(None, &overrides);
    assert_eq!(settings.window.position, None);
    let warned = warnings(&keeper.store);
    let why = "window.position has no scale factor; not used".to_owned();
    assert_eq!(warned, [("--conf", why)]);
}

/// Every setting the app reads, its own and the engine's, by its kind, as the file is
/// read; a key that is none of them, or a value that cannot be read, is refused,
/// naming it.
#[test]
fn a_conf_is_checked_against_the_app_s_settings_and_the_engine_s() {
    let overrides = conf(&["locale=UK", "engine.adapter=M4", "tools_panel.width=2000"]);
    let (keeper, settings) = Keeper::open_in(None, &overrides.expect("read"));
    // A language's tag in any case, as the file's; out of range, the nearer end.
    assert_eq!(settings.locale, Some(Locale::Uk));
    assert_eq!(settings.panel_width, Some(*crate::PANEL_WIDTHS.end()));
    let named = apertrust_engine::gpu::AdapterChoice::Named("M4".to_owned());
    assert_eq!(keeper.engine().gpu.adapter, named);
    // A backend typed for the run is kept, even one this build lacks, which opening
    // the device then refuses; Metal is no option of the setting's, Automatic on macOS.
    let overrides = conf(&["engine.backend=dx12"]).expect("read");
    let (keeper, _) = Keeper::open_in(None, &overrides);
    let options = keeper.engine();
    assert_eq!(options.gpu.backend, apertrust_engine::gpu::Backend::Dx12);
    if std::env::var_os("WGPU_BACKEND").is_none() {
        assert_eq!(options.sources[2], apertrust_engine::settings::Source::Conf);
    }
    let refused = conf(&["engine.backend=metal"]).expect_err("refused");
    assert_eq!(
        refused.to_string(),
        "--conf engine.backend: cannot be \"metal\""
    );
    assert_eq!(
        conf(&["density=compact"]).map(drop),
        Err(OverrideError::Unknown("density".to_owned()))
    );
    let refused = conf(&["scale=1.2", "theme=solarized"]).expect_err("refused");
    assert_eq!(refused.to_string(), "--conf theme: cannot be \"solarized\"");
}

/// `Settings::default()` with `window`'s place at `position` and `size`.
fn placed(window: &str, position: Option<Position>, size: Option<[f32; 2]>) -> Settings {
    let mut settings = Settings::default();
    let place = match window {
        "settings" => &mut settings.settings_window,
        "jobs" => &mut settings.jobs_window,
        "log" => &mut settings.log.window,
        "import" => &mut settings.import_window,
        other => unreachable!("no window called {other}"),
    };
    *place = WindowPlace { position, size };
    settings
}

/// Each window's place is read from its own keys and written back under them alone, byte
/// for byte as before: Settings' and the jobs window's position with its scale factor, the
/// log window's and its size, and the Import window's size alone (decision 113).
#[test]
fn each_window_s_place_is_read_and_written_under_its_own_keys() {
    let head = "\
# Apertrust's settings. Apertrust writes here only what changes, without comments;
# keys it does not know stay.

version = 2
";
    let at = Position {
        pixels: [960.0, 520.0],
        scale_factor: 2.0,
    };
    let size = [720.0, 400.0];
    let position = "position = [960, 520]\nscale_factor = 2.0\n";
    let cases = [
        (
            "settings",
            format!("[settings_window]\n{position}"),
            Some(at),
            None,
        ),
        ("jobs", format!("[jobs_window]\n{position}"), Some(at), None),
        (
            "log",
            format!("[log_window]\n{position}size = [720, 400]\n"),
            Some(at),
            Some(size),
        ),
        (
            "import",
            "[import]\nwindow_size = [720, 400]\n".to_owned(),
            None,
            Some(size),
        ),
    ];
    for (window, table, position, size) in cases {
        let text = format!("{head}{table}");
        let (read, warnings) = read(&text);
        assert_eq!(read, placed(window, position, size), "{window}");
        assert!(warnings.is_empty(), "{window}: {warnings:?}");
        // Written from the defaults: the same bytes, its keys alone.
        let folder = Folder::new(&format!("place-{window}"));
        change(&folder, &read);
        assert_eq!(folder.text(), text, "{window}");
        // Moved: its lines alone change.
        let moved = Position {
            pixels: [100.0, 80.0],
            scale_factor: 1.5,
        };
        let size_moved = [800.0, 500.0];
        let moved_settings = placed(window, position.map(|_| moved), size.map(|_| size_moved));
        change(&folder, &moved_settings);
        let expected = text
            .replace("[960, 520]", "[100, 80]")
            .replace("scale_factor = 2.0", "scale_factor = 1.5")
            .replace("[720, 400]", "[800, 500]");
        assert_eq!(folder.text(), expected, "{window}");
        assert_eq!(Keeper::open(folder.storage()).1, moved_settings, "{window}");
        // Unkept: its table goes with its keys.
        change(&folder, &Settings::default());
        assert_eq!(folder.text(), head, "{window}");
    }
}
