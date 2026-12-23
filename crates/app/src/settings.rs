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

//! The app's settings (`docs/gui.md`, Settings and workspace): how the app looks and is laid
//! out, kept between runs in one versioned TOML file, `settings.toml` in the user data
//! folder, which `apertrust_base::folders` chooses: `--user-data-dir`'s, then
//! `APERTRUST_USER_DATA_DIR`'s, then the platform's (decision 43). Never edits, which live
//! beside their photos (decision 48), and never the last photo.
//!
//! ```toml
//! version = 1
//! theme = "light"
//! locale = "uk"
//! scale = 1.2
//! workspace = "portraits"
//!
//! [window]
//! size = [1600, 1000]
//! position = [160, 120]
//! scale_factor = 2.0
//! maximized = false
//!
//! [settings_window]
//! position = [960, 520]
//! scale_factor = 2.0
//!
//! [jobs_window]
//! position = [1200, 160]
//! scale_factor = 2.0
//!
//! [log]
//! keep = true
//! domains = ["gpu", "perf"]
//!
//! [log_window]
//! position = [400, 300]
//! scale_factor = 2.0
//! size = [960, 466]
//! folder = "/Users/you/Downloads"
//!
//! [interface]
//! mode = "touch"
//!
//! [sliders]
//! marker = "triangle"
//!
//! [toolbar]
//! menu_button = "menu"
//! labels = false
//!
//! [tools_panel]
//! tab_names = false
//! wheel_scrolls_panel = false
//! single_tool = true
//! two_views_open_in = "graphs"
//! show_hidden = true
//! position = "left"
//! shown = false
//! width = 480
//!
//! [viewer]
//! margin = 16
//! proof_margin = 0.25
//!
//! [edit]
//! temperature_scale = "logarithmic"
//!
//! [edit.sections]
//! exposure = false
//!
//! [edit.groups.dynamic_range]
//! agx_curve = true
//!
//! [edit.show_as_sliders]
//! tone_equalizer = false
//!
//! [scopes]
//! graph = "waveform"
//! channels = ["red", "green", "blue", "luminance"]
//!
//! [browser]
//! position = "right"
//! shown = false
//! columns = 2
//! rows = 2
//! sort = "file-name"
//! descending = true
//! thumbnails = "large"
//! labels = false
//! square_thumbnails = true
//!
//! [ratings.note]
//! stars_3 = "Print candidates"
//!
//! [labels.note]
//! purple = "Sent to client"
//!
//! [keys]
//! undo = ["Ctrl+K"]
//! quit = []
//! ```
//!
//! A setting the user never changed is not written, so a missing one is its default.
//! The language is kept only once the user chooses one; until then it follows the
//! system's. The Tools panel's side, right or left, is each workspace's, in its file, `tools_panel.position`
//! only the default for one that names none; whether the panel is shown is kept here (`docs/gui.md`, Hiding the Tools panel). Its width is in points, as the user dragged it, within the widths it can be dragged to;
//! until then it is the theme's. A tool's collapsible
//! groups are kept by the tool's id and the group's, only those the user opened or
//! closed, the others starting closed (decision 29). A tool's tabs shown as a graph, not
//! as sliders, are kept by the tool's id, only those the user chose (decision 137). The scopes' view is kept by part:
//! the graph, the scale (`linear` or `logarithmic`), the channels shown and whether each
//! clipping overlay, out of gamut's too, is on, each once the user changes it. So is the Browser's: the
//! sort's key and direction, the thumbnails' size, where it is, whether it is shown, the
//! rows it shows at the bottom and the columns at a side, each a whole number, whether the
//! thumbnails show their captions and whether each fills its square (`docs/gui.md`, The
//! Browser and The browser bar). The person's notes for the ratings and colour labels are kept only
//! once given, the person's words, never a photo's (`docs/settings.md`, Ratings and
//! labels). Keys are kept only where they
//! differ from the defaults, in the form `Shortcut::text` writes (`actions`), the same on
//! every platform. The Viewer's two margins have no page in the Settings dialog:
//! the margin round the photo and its caption, in points, and the one Proof margin takes,
//! a fraction of the slot's smaller side (`docs/gui.md`, The photo frame). The window's
//! position is in physical pixels, with the display's scale
//! factor then, as egui-winit keeps it, and so is the place Settings' own window was last
//! left in, on the Mac.
//!
//! **Declared** in the settings schema, `data/settings.schema.toml` (decision 43):
//! [`registry`] holds the app's settings, generated from it by `build.rs`. **Read and
//! written** by `apertrust-base`'s store (`apertrust_base::settings::Store`), which has the
//! file's rules: a value it cannot read gets its default with a warning and stays in the
//! file until the user changes it, unknown keys stay, a damaged file is set aside as
//! `settings.toml.bak`, a newer version's is never overwritten, and what changes is merged
//! into the file as it is, on a thread of its own, once it has stood still for a second
//! and on exit. [`Settings`] is the app's own view of them, which [`Keeper`] reads from the
//! store before the window opens and hands back each frame: only what differs from the
//! app's reading of the store is set, so a value the app reads otherwise than as it is
//! kept, as a position without its scale factor or channels named twice, stays until the
//! user changes it.
//!
//! The same store reads the engine's settings, `[engine]`, declared in the schema with
//! `owner = "engine"` and generated in `apertrust_engine::settings`: [`Keeper::engine`]
//! turns them into the plain options the engine takes, so the engine never opens the file
//! (decision 43). The app writes them only as the Settings dialog changes them
//! ([`Keeper::apply`]), which also keeps what Settings changes of the app's own and the
//! page it last showed.
//!
//! `--conf KEY=VALUE` sets one of either for this run ([`overrides`]): the store holds it
//! over the file and never writes it, so a change the user makes to it meanwhile, as the
//! scale by its keys, leaves the file's value as it is.

use std::collections::BTreeMap;
use std::path::PathBuf;

use apertrust_base::settings::{
    CONF_FLAG, Declared, OverrideError, Overrides, Setting, Store, Stored,
};
use apertrust_engine::session::StyleMode;
use apertrust_engine::session::library::ImportSettings;
use apertrust_engine::settings as engine;
use apertrust_tools::TemperatureScale;
use apertrust_ui::components::{
    BrowserBarAction, BrowserPosition, Channel, ImportWindow, Marker, MenuButtonStyle, RatingNotes,
    ScopeView, Sort, ThumbnailSize, ToolsPanelPosition, TwoViewsOpenIn,
};
use apertrust_ui::{Builtin, Locale, Mode};
use eframe::egui::Color32;

use apertrust_export::settings::registry::EXPORT_ASK_BEFORE_OVERWRITE;

use crate::export::Values;
use crate::import::cards::CardConnected;
use registry::*;

mod keeper;
mod tool;

pub use keeper::Keeper;
pub use tool::ToolSettings;

/// The app's settings as the settings schema declares them, generated from it by
/// `build.rs` as typed statics, each named after its id, and `ALL`, every one of them, for
/// the store (decision 43).
pub mod registry {
    include!(concat!(env!("OUT_DIR"), "/settings.rs"));

    /// The defaults the schema marks computed, each under its setting's name.
    mod computed {
        use apertrust_ui::{Background, Locale, Mode, Theme};
        use eframe::egui::os::OperatingSystem;

        /// The system's language, the interface's until the user chooses one.
        pub fn locale() -> Locale {
            crate::system_locale()
        }

        /// The platform's mode, Touch on Android, until the user chooses one (decision 94).
        pub fn interface_mode() -> Mode {
            Mode::default_on(OperatingSystem::from_target_os())
        }

        /// The theme's width, the default theme's here; the shell takes the width of the
        /// theme in use (`Shell::panel_edge`).
        pub fn tools_panel_width() -> f32 {
            Theme::builtin(super::THEME.default()).sizes.tools_panel
        }

        /// The default theme's own surround; the shell keeps the theme in use's while
        /// none is chosen.
        pub fn viewer_background() -> Background {
            let theme = Theme::builtin(super::THEME.default());
            Background::of(theme.colors.photo_surround).unwrap_or(Background::Dark)
        }
    }
}

/// What the app keeps between runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: Builtin,
    /// The accent chosen in place of the theme's, `accent`; None for the theme's own, and
    /// for a text that is no `#RRGGBB`, which stays in the file ([`crate::palette`]).
    pub accent: Option<Color32>,
    /// Whether an On rocker's paddle in a processing tool's header is drawn in the accent,
    /// `accent_colour_on_rockers`.
    pub accent_on_rockers: bool,
    /// The language the user chose; None follows the system's.
    pub locale: Option<Locale>,
    /// The interface's scale, egui's zoom factor on top of the system's.
    pub scale: f32,
    /// Standard or Touch, `interface.mode` (decision 94).
    pub mode: Mode,
    /// The marker on the sliders' tracks and the curve's handles (decision 75).
    pub marker: Marker,
    /// How the Toolbar's menu button is drawn on Windows and Linux, `toolbar.menu_button`.
    pub menu_button: MenuButtonStyle,
    /// Whether the window has the system's title bar on Windows and Linux,
    /// `window.system_title_bar` (decision 39); the Mac keeps its frame.
    pub system_title_bar: bool,
    /// Whether the Toolbar's actions show their words under their icons, `toolbar.labels`
    /// (decision 92).
    pub toolbar_labels: bool,
    pub window: Window,
    /// Where Settings' own window was last left, on the Mac, its position alone; none
    /// opens it centred over the main window.
    pub settings_window: WindowPlace,
    /// Where the jobs window was last left, its position alone; none opens it centred over
    /// the main window.
    pub jobs_window: WindowPlace,
    /// The log kept in memory, and its window's place and folder.
    pub log: Log,
    /// Whether the Tools panel's tabs show their names.
    pub tab_names: bool,
    /// Whether the mouse wheel scrolls the Tools panel, a row taking it only with Ctrl
    /// (Option on the Mac); off, darktable's default, a row under the pointer takes it.
    pub wheel_scrolls_panel: bool,
    /// Whether opening a processing tool closes the tab shown's other processing tools,
    /// Open one processing tool at a time; off by default, unlike darktable's.
    pub single_tool: bool,
    /// The view tools with two views open in, `tools_panel.two_views_open_in`: choosing one
    /// clears the views chosen on the tools (`docs/gui.md`, Show as).
    pub two_views_open_in: TwoViewsOpenIn,
    /// Whether the Tools panel shows the Hidden tab, Show Hidden Tools (decision 96).
    pub show_hidden: bool,
    /// Where the Tools panel is, at the window's right or left, `tools_panel.position`.
    pub panel_position: ToolsPanelPosition,
    /// Whether the Tools panel is shown, or hidden for the Viewer to take its room: the
    /// `tools-panel` action, `tools_panel.shown`.
    pub panel_shown: bool,
    /// The Tools panel's width in points, within `PANEL_WIDTHS`, as the user dragged it;
    /// None for the theme's.
    pub panel_width: Option<f32>,
    /// The margins round the Viewer's photo and caption.
    pub viewer: Viewer,
    /// The guides drawn over the photo while Guides is on.
    pub guides: Guides,
    /// The tools unchecked in the Toolbar's Auto adjust list, by id, `auto_adjust.skipped`
    /// (decision 143): ids this build has no tool for stay.
    pub auto_adjust_skipped: Vec<String>,
    /// The workspace the Tools panel shows, by id, as kept: one with no workspace stays
    /// until another is chosen (decision 96).
    pub workspace: String,
    /// Edit's own state.
    pub edit: ViewState,
    /// What the Scopes section shows, and which clipping overlays the photo shows.
    pub scopes: ScopeView,
    /// How the Browser shows the folder's photos.
    pub browser: BrowserSettings,
    /// The keys that differ from the defaults, by action id, in `Shortcut::text`'s form,
    /// with what the keymap could not use as it was read; an empty list leaves an action
    /// without a key.
    pub keys: BTreeMap<String, Vec<String>>,
    /// The Export tool's last settings, `export.*`, kept as they are left.
    pub export: Values,
    /// The Metadata tool's view, `metadata.*`: its rows shown and hidden and its groups
    /// open (decision 110).
    pub metadata: crate::metadata::View,
    /// The tools' settings, `tools.<tool>.*` (decision 29).
    pub tool_settings: ToolSettings,
    /// Whether Export and Export Again ask before replacing files, `export.ask_before_overwrite`:
    /// kept apart from the tool's settings, since the tool does not edit it and its
    /// Default settings do not reset it.
    pub ask_before_overwrite: bool,
    /// Whether Discard History asks first, `history.ask_before_discard`.
    pub ask_before_discard: bool,
    /// How a click on a style applies it, `styles.mode` (decision 106).
    pub style_mode: StyleMode,
    /// The person's notes for the ratings and colour labels, `ratings.note.*` and
    /// `labels.note.*`: app-wide, never written to a photo.
    pub rating_notes: RatingNotes,
    /// The Import window's tool column's width, `import.column_width` (decision 86).
    pub import_column: f32,
    /// Where the Import window was last left, its size alone, in points without the host's
    /// frame, `import.window_size` (decision 113); none opens it at its share of the
    /// main window.
    pub import_window: WindowPlace,
    /// Where Import opens, in its window or inside the main window, `import.window`
    /// (decision 114).
    pub import_opens: ImportWindow,
    /// What the app does as a card comes in, `import.card_connected`, Settings › Import's
    /// When a card is connected (decision 85).
    pub card_connected: CardConnected,
    /// The Import tool's settings, `import.*` as the library declares them (decision 85).
    pub import: Import,
    /// Where Help opens the Apertrust Guide, and the address the person agreed to open
    /// (decision 97); the sample photos' release Help gets (decision 129).
    pub help: Help,
    /// The display's profile, `display.profile`: `system`, or an ICC file's path
    /// (decision 26).
    pub display_profile: String,
    /// Whether the pointers are the system's shapes alone, `interface.system_pointers`
    /// (decision 130).
    pub system_pointers: bool,
}

/// Help's settings (decision 97): `help.url`, where it opens the Apertrust Guide, hidden,
/// changed only in `settings.toml`; `help.allowed`, the `help.url` the person agreed to
/// open, none until they first do; and `samples.release`, the release of the sample photos
/// Get Sample Photos… downloads, hidden too, none the build's own (decision 129).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Help {
    pub url: String,
    pub allowed: Option<String>,
    pub samples: Option<u32>,
}

impl Default for Help {
    fn default() -> Self {
        Help {
            url: HELP_URL.default().to_owned(),
            allowed: None,
            samples: None,
        }
    }
}

/// The Import tool's settings as the store keeps them, those the library declares
/// (`apertrust_library::import::settings::registry`): Folder, the default folder, Subfolder and
/// Import name; and the app's own, Source's place and folder last used, each a path, empty
/// for none (`import.place`, `import.folder`), the person's own places (`import.places`) and
/// whether Pictures, Home and the volumes are listed (`import.show_*`); written at once as
/// they change, with no history step (decision 85).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub base_folder: String,
    pub default_folder: String,
    pub subfolder: String,
    pub job_code: String,
    pub place: String,
    pub folder: String,
    pub places: Vec<String>,
    pub show_pictures: bool,
    pub show_home: bool,
    pub show_mounted: bool,
}

impl Default for Import {
    /// The schema's defaults, darktable's.
    fn default() -> Self {
        use apertrust_library::import::settings::registry::*;
        Import {
            base_folder: IMPORT_BASE_FOLDER.default().to_owned(),
            default_folder: IMPORT_DEFAULT_FOLDER.default().to_owned(),
            subfolder: IMPORT_SUBFOLDER.default().to_owned(),
            job_code: IMPORT_JOB_CODE.default().to_owned(),
            place: registry::IMPORT_PLACE.default().to_owned(),
            folder: registry::IMPORT_FOLDER.default().to_owned(),
            places: Vec::new(),
            show_pictures: registry::IMPORT_SHOW_PICTURES.default(),
            show_home: registry::IMPORT_SHOW_HOME.default(),
            show_mounted: registry::IMPORT_SHOW_MOUNTED.default(),
        }
    }
}

impl Import {
    /// What `store` holds.
    fn read(store: &Store) -> Self {
        use apertrust_library::import::settings::registry::*;
        Import {
            base_folder: store.get(&IMPORT_BASE_FOLDER),
            default_folder: store.get(&IMPORT_DEFAULT_FOLDER),
            subfolder: store.get(&IMPORT_SUBFOLDER),
            job_code: store.get(&IMPORT_JOB_CODE),
            place: store.get(&registry::IMPORT_PLACE),
            folder: store.get(&registry::IMPORT_FOLDER),
            places: store.get(&registry::IMPORT_PLACES),
            show_pictures: store.get(&registry::IMPORT_SHOW_PICTURES),
            show_home: store.get(&registry::IMPORT_SHOW_HOME),
            show_mounted: store.get(&registry::IMPORT_SHOW_MOUNTED),
        }
    }

    /// Writes into `store` what differs from `was`.
    fn write(&self, store: &mut Store, was: &Import) {
        use apertrust_library::import::settings::registry::*;
        if self.base_folder != was.base_folder {
            store.set(&IMPORT_BASE_FOLDER, self.base_folder.clone());
        }
        if self.default_folder != was.default_folder {
            store.set(&IMPORT_DEFAULT_FOLDER, self.default_folder.clone());
        }
        if self.subfolder != was.subfolder {
            store.set(&IMPORT_SUBFOLDER, self.subfolder.clone());
        }
        if self.job_code != was.job_code {
            store.set(&IMPORT_JOB_CODE, self.job_code.clone());
        }
        if self.place != was.place {
            store.set(&registry::IMPORT_PLACE, self.place.clone());
        }
        if self.folder != was.folder {
            store.set(&registry::IMPORT_FOLDER, self.folder.clone());
        }
        if self.places != was.places {
            store.set(&registry::IMPORT_PLACES, self.places.clone());
        }
        let flags = [
            (
                &registry::IMPORT_SHOW_PICTURES,
                self.show_pictures,
                was.show_pictures,
            ),
            (&registry::IMPORT_SHOW_HOME, self.show_home, was.show_home),
            (
                &registry::IMPORT_SHOW_MOUNTED,
                self.show_mounted,
                was.show_mounted,
            ),
        ];
        for (setting, now, was) in flags {
            if now != was {
                store.set(setting, now);
            }
        }
    }

    /// The setting `key`, named in full, set to `value`, as `--conf` writes it: a list as
    /// its TOML list ([`list_text`]), a flag `true` or `false`. Another key, or a value its
    /// kind cannot read, changes nothing.
    pub fn set(&mut self, key: &str, value: &str) {
        let flag = match key {
            "import.show_pictures" => Some(&mut self.show_pictures),
            "import.show_home" => Some(&mut self.show_home),
            "import.show_mounted" => Some(&mut self.show_mounted),
            _ => None,
        };
        if let Some(flag) = flag {
            if let Ok(on) = value.parse() {
                *flag = on;
            }
            return;
        }
        if key == "import.places" {
            if let Some(places) = read_list(value) {
                self.places = places;
            }
            return;
        }
        let kept = match key {
            "import.base_folder" => &mut self.base_folder,
            "import.default_folder" => &mut self.default_folder,
            "import.subfolder" => &mut self.subfolder,
            "import.job_code" => &mut self.job_code,
            "import.place" => &mut self.place,
            "import.folder" => &mut self.folder,
            _ => return,
        };
        value.clone_into(kept);
    }

    /// As the preview and the copy are given them, with the client's `places`.
    pub fn settings(&self, places: apertrust_library::import::settings::Places) -> ImportSettings {
        ImportSettings {
            base_folder: self.base_folder.clone(),
            default_folder: self.default_folder.clone(),
            subfolder: self.subfolder.clone(),
            job_code: self.job_code.clone(),
            places,
        }
    }
}

/// `items` as a list setting travels as text, `--conf`'s: its TOML list, which
/// [`Import::set`] reads back.
pub fn list_text(items: &[String]) -> String {
    let items = items.iter().cloned().map(toml::Value::String).collect();
    toml::Value::Array(items).to_string()
}

/// The list of texts `text` writes as [`list_text`] does, where it is one.
fn read_list(text: &str) -> Option<Vec<String>> {
    let table: toml::Table = format!("list = {text}").parse().ok()?;
    let list = table.get("list")?.as_array()?;
    list.iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

impl Default for Settings {
    /// The schema's defaults. What it computes, the language and the Tools panel's width,
    /// and what is kept only once the window or the user sets it, the window's size and
    /// place and Edit's tab, start unkept, as do the tables of sections, groups and keys;
    /// the interface's mode, computed too, is the platform's.
    fn default() -> Self {
        let channels = SCOPES_CHANNELS.default();
        Settings {
            theme: THEME.default(),
            accent: None,
            accent_on_rockers: ACCENT_COLOUR_ON_ROCKERS.default(),
            locale: None,
            scale: SCALE.default(),
            mode: INTERFACE_MODE.default(),
            marker: SLIDERS_MARKER.default(),
            menu_button: TOOLBAR_MENU_BUTTON.default(),
            system_title_bar: WINDOW_SYSTEM_TITLE_BAR.default(),
            toolbar_labels: TOOLBAR_LABELS.default(),
            window: Window {
                size: None,
                position: None,
                maximized: WINDOW_MAXIMIZED.default(),
            },
            settings_window: WindowPlace::default(),
            jobs_window: WindowPlace::default(),
            log: Log::default(),
            tab_names: TOOLS_PANEL_TAB_NAMES.default(),
            wheel_scrolls_panel: TOOLS_PANEL_WHEEL_SCROLLS_PANEL.default(),
            single_tool: TOOLS_PANEL_SINGLE_TOOL.default(),
            two_views_open_in: TOOLS_PANEL_TWO_VIEWS_OPEN_IN.default(),
            show_hidden: TOOLS_PANEL_SHOW_HIDDEN.default(),
            panel_position: TOOLS_PANEL_POSITION.default(),
            panel_shown: TOOLS_PANEL_SHOWN.default(),
            panel_width: None,
            viewer: Viewer::default(),
            guides: Guides::default(),
            auto_adjust_skipped: AUTO_ADJUST_SKIPPED
                .default()
                .iter()
                .map(|id| (*id).to_owned())
                .collect(),
            workspace: WORKSPACE.default().to_owned(),
            edit: ViewState::default(),
            scopes: ScopeView {
                scope: SCOPES_GRAPH.default(),
                scale: SCOPES_SCALE.default(),
                channels: Channel::ALL.map(|channel| channels.contains(&channel)),
                shadow_clipping: SCOPES_SHADOW_CLIPPING.default(),
                highlight_clipping: SCOPES_HIGHLIGHT_CLIPPING.default(),
                gamut_clipping: SCOPES_GAMUT_CLIPPING.default(),
                clipping_marks: SCOPES_CLIPPING_MARKS.default(),
            },
            browser: BrowserSettings::default(),
            keys: BTreeMap::new(),
            export: Values::default(),
            metadata: crate::metadata::View::default(),
            tool_settings: ToolSettings::default(),
            ask_before_overwrite: EXPORT_ASK_BEFORE_OVERWRITE.default(),
            ask_before_discard: HISTORY_ASK_BEFORE_DISCARD.default(),
            style_mode: STYLES_MODE.default(),
            rating_notes: RatingNotes::default(),
            import_column: IMPORT_COLUMN_WIDTH.default(),
            import_window: WindowPlace::default(),
            import_opens: IMPORT_WINDOW.default(),
            card_connected: IMPORT_CARD_CONNECTED.default(),
            import: Import::default(),
            help: Help::default(),
            display_profile: DISPLAY_PROFILE.default().to_owned(),
            system_pointers: INTERFACE_SYSTEM_POINTERS.default(),
        }
    }
}

impl Settings {
    /// The settings as `store` holds them: what is kept only once set (the language, the
    /// window's size and place, the Tools panel's width, Edit's tab) as kept, the rest as
    /// their values, kept or their defaults.
    fn read(store: &Store) -> Settings {
        let shown = store.get(&SCOPES_CHANNELS);
        Settings {
            theme: store.get(&THEME),
            accent: store
                .get(&ACCENT)
                .as_deref()
                .and_then(apertrust_ui::theme::read_rgb),
            accent_on_rockers: store.get(&ACCENT_COLOUR_ON_ROCKERS),
            locale: store.kept(&LOCALE),
            scale: store.get(&SCALE),
            mode: store.get(&INTERFACE_MODE),
            marker: store.get(&SLIDERS_MARKER),
            menu_button: store.get(&TOOLBAR_MENU_BUTTON),
            system_title_bar: store.get(&WINDOW_SYSTEM_TITLE_BAR),
            toolbar_labels: store.get(&TOOLBAR_LABELS),
            window: Window {
                size: store.kept(&WINDOW_SIZE),
                position: read_position(store, MAIN_WINDOW),
                maximized: store.get(&WINDOW_MAXIMIZED),
            },
            settings_window: WindowPlace::read(store, &WindowKeys::SETTINGS),
            jobs_window: WindowPlace::read(store, &WindowKeys::JOBS),
            log: Log {
                keep: store.get(&LOG_KEEP),
                domains: store.get(&LOG_DOMAINS),
                window: WindowPlace::read(store, &WindowKeys::LOG),
                folder: store.get(&LOG_WINDOW_FOLDER).map(PathBuf::from),
            },
            tab_names: store.get(&TOOLS_PANEL_TAB_NAMES),
            wheel_scrolls_panel: store.get(&TOOLS_PANEL_WHEEL_SCROLLS_PANEL),
            single_tool: store.get(&TOOLS_PANEL_SINGLE_TOOL),
            two_views_open_in: store.get(&TOOLS_PANEL_TWO_VIEWS_OPEN_IN),
            show_hidden: store.get(&TOOLS_PANEL_SHOW_HIDDEN),
            panel_position: store.get(&TOOLS_PANEL_POSITION),
            panel_shown: store.get(&TOOLS_PANEL_SHOWN),
            panel_width: store.kept(&TOOLS_PANEL_WIDTH),
            viewer: Viewer {
                margin: store.get(&VIEWER_MARGIN),
                proof_margin: store.get(&VIEWER_PROOF_MARGIN),
                background: store.kept(&VIEWER_BACKGROUND),
            },
            guides: Guides {
                kind: store.get(&GUIDES_TYPE),
                flip: store.get(&GUIDES_FLIP),
            },
            auto_adjust_skipped: store.get(&AUTO_ADJUST_SKIPPED),
            workspace: store.get(&WORKSPACE),
            edit: ViewState {
                sections: store.get(&EDIT_SECTIONS),
                groups: store.get(&EDIT_GROUPS),
                show_as_sliders: store.get(&EDIT_SHOW_AS_SLIDERS),
                temperature_scale: store.get(&EDIT_TEMPERATURE_SCALE),
            },
            scopes: ScopeView {
                scope: store.get(&SCOPES_GRAPH),
                scale: store.get(&SCOPES_SCALE),
                // Each named once or more; the others hidden.
                channels: Channel::ALL.map(|channel| shown.contains(&channel)),
                shadow_clipping: store.get(&SCOPES_SHADOW_CLIPPING),
                highlight_clipping: store.get(&SCOPES_HIGHLIGHT_CLIPPING),
                gamut_clipping: store.get(&SCOPES_GAMUT_CLIPPING),
                clipping_marks: store.get(&SCOPES_CLIPPING_MARKS),
            },
            browser: BrowserSettings {
                sort: Sort {
                    key: store.get(&BROWSER_SORT),
                    descending: store.get(&BROWSER_DESCENDING),
                },
                thumbnails: store.get(&BROWSER_THUMBNAILS),
                rows: store.get(&BROWSER_ROWS) as usize,
                position: store.get(&BROWSER_POSITION),
                shown: store.get(&BROWSER_SHOWN),
                columns: store.get(&BROWSER_COLUMNS) as usize,
                labels: store.get(&BROWSER_LABELS),
                square_thumbnails: store.get(&BROWSER_SQUARE_THUMBNAILS),
            },
            keys: store.get(&KEYS),
            export: Values::read(store),
            metadata: crate::metadata::View::read(store),
            tool_settings: ToolSettings::read(store),
            ask_before_overwrite: store.get(&EXPORT_ASK_BEFORE_OVERWRITE),
            ask_before_discard: store.get(&HISTORY_ASK_BEFORE_DISCARD),
            style_mode: store.get(&STYLES_MODE),
            rating_notes: RatingNotes {
                reject: store.get(&RATINGS_NOTE_REJECT),
                stars: STARS_NOTES.map(|setting| store.get(setting)),
                labels: LABELS_NOTES.map(|setting| store.get(setting)),
            },
            import_column: store.get(&IMPORT_COLUMN_WIDTH),
            import_window: WindowPlace::read(store, &WindowKeys::IMPORT),
            import_opens: store.get(&IMPORT_WINDOW),
            card_connected: store.get(&IMPORT_CARD_CONNECTED),
            import: Import::read(store),
            help: Help {
                url: store.get(&HELP_URL),
                allowed: store.get(&HELP_ALLOWED),
                // A whole number above 0 (`decimals = 0`, `above = 0`).
                samples: store.get(&SAMPLES_RELEASE).map(|release| release as u32),
            },
            display_profile: store.get(&DISPLAY_PROFILE),
            system_pointers: store.get(&INTERFACE_SYSTEM_POINTERS),
        }
    }

    /// Sets in `store` what differs from the app's reading of it ([`Settings::read`]). A
    /// setting `--conf` gives that the user changed, as the scale by its keys, is offered
    /// each frame and refused by the store, so the file keeps its own value.
    #[expect(
        clippy::too_many_lines,
        reason = "one write per setting, field for field, as `read` reads them"
    )]
    fn write(&self, store: &mut Store) {
        let (s, was) = (self, &Settings::read(store));
        if s.theme != was.theme {
            store.set(&THEME, s.theme);
        }
        if s.accent != was.accent {
            store.set(&ACCENT, s.accent.map(apertrust_ui::theme::write_rgb));
        }
        if s.accent_on_rockers != was.accent_on_rockers {
            store.set(&ACCENT_COLOUR_ON_ROCKERS, s.accent_on_rockers);
        }
        if s.locale != was.locale {
            keep(store, &LOCALE, s.locale);
        }
        if s.scale != was.scale {
            store.set(&SCALE, s.scale);
        }
        if s.mode != was.mode {
            store.set(&INTERFACE_MODE, s.mode);
        }
        if s.marker != was.marker {
            store.set(&SLIDERS_MARKER, s.marker);
        }
        if s.menu_button != was.menu_button {
            store.set(&TOOLBAR_MENU_BUTTON, s.menu_button);
        }
        if s.system_title_bar != was.system_title_bar {
            store.set(&WINDOW_SYSTEM_TITLE_BAR, s.system_title_bar);
        }
        if s.toolbar_labels != was.toolbar_labels {
            store.set(&TOOLBAR_LABELS, s.toolbar_labels);
        }
        if s.window.size != was.window.size {
            keep(store, &WINDOW_SIZE, s.window.size);
        }
        // Each position and its scale factor, kept and removed together: neither while
        // `--conf` gives one, so the file never holds one without the other.
        if s.window.position != was.window.position {
            keep_position(store, MAIN_WINDOW, s.window.position);
        }
        s.settings_window
            .write(store, was.settings_window, &WindowKeys::SETTINGS);
        s.jobs_window
            .write(store, was.jobs_window, &WindowKeys::JOBS);
        let (log, before) = (&s.log, &was.log);
        if log.keep != before.keep {
            store.set(&LOG_KEEP, log.keep);
        }
        if log.domains != before.domains {
            store.set(&LOG_DOMAINS, log.domains.clone());
        }
        log.window.write(store, before.window, &WindowKeys::LOG);
        if log.folder != before.folder {
            let folder = log.folder.as_ref();
            store.set(
                &LOG_WINDOW_FOLDER,
                folder.map(|f| f.to_string_lossy().into_owned()),
            );
        }
        if s.window.maximized != was.window.maximized {
            store.set(&WINDOW_MAXIMIZED, s.window.maximized);
        }
        if s.tab_names != was.tab_names {
            store.set(&TOOLS_PANEL_TAB_NAMES, s.tab_names);
        }
        if s.wheel_scrolls_panel != was.wheel_scrolls_panel {
            store.set(&TOOLS_PANEL_WHEEL_SCROLLS_PANEL, s.wheel_scrolls_panel);
        }
        if s.single_tool != was.single_tool {
            store.set(&TOOLS_PANEL_SINGLE_TOOL, s.single_tool);
        }
        if s.two_views_open_in != was.two_views_open_in {
            store.set(&TOOLS_PANEL_TWO_VIEWS_OPEN_IN, s.two_views_open_in);
        }
        if s.show_hidden != was.show_hidden {
            store.set(&TOOLS_PANEL_SHOW_HIDDEN, s.show_hidden);
        }
        if s.panel_position != was.panel_position {
            store.set(&TOOLS_PANEL_POSITION, s.panel_position);
        }
        if s.panel_shown != was.panel_shown {
            store.set(&TOOLS_PANEL_SHOWN, s.panel_shown);
        }
        if s.panel_width != was.panel_width {
            keep(store, &TOOLS_PANEL_WIDTH, s.panel_width);
        }
        if s.import_column != was.import_column {
            store.set(&IMPORT_COLUMN_WIDTH, s.import_column);
        }
        s.import_window
            .write(store, was.import_window, &WindowKeys::IMPORT);
        if s.import_opens != was.import_opens {
            store.set(&IMPORT_WINDOW, s.import_opens);
        }
        if s.card_connected != was.card_connected {
            store.set(&IMPORT_CARD_CONNECTED, s.card_connected);
        }
        if s.import != was.import {
            s.import.write(store, &was.import);
        }
        if s.help.url != was.help.url {
            store.set(&HELP_URL, s.help.url.clone());
        }
        if s.help.allowed != was.help.allowed {
            store.set(&HELP_ALLOWED, s.help.allowed.clone());
        }
        if s.display_profile != was.display_profile {
            store.set(&DISPLAY_PROFILE, s.display_profile.clone());
        }
        if s.system_pointers != was.system_pointers {
            store.set(&INTERFACE_SYSTEM_POINTERS, s.system_pointers);
        }
        if s.help.samples != was.help.samples {
            store.set(
                &SAMPLES_RELEASE,
                s.help.samples.map(|release| release as f32),
            );
        }
        if s.viewer.margin != was.viewer.margin {
            store.set(&VIEWER_MARGIN, s.viewer.margin);
        }
        if s.viewer.proof_margin != was.viewer.proof_margin {
            store.set(&VIEWER_PROOF_MARGIN, s.viewer.proof_margin);
        }
        if s.viewer.background != was.viewer.background {
            keep(store, &VIEWER_BACKGROUND, s.viewer.background);
        }
        if s.guides.kind != was.guides.kind {
            store.set(&GUIDES_TYPE, s.guides.kind);
        }
        if s.guides.flip != was.guides.flip {
            store.set(&GUIDES_FLIP, s.guides.flip);
        }
        if s.auto_adjust_skipped != was.auto_adjust_skipped {
            store.set(&AUTO_ADJUST_SKIPPED, s.auto_adjust_skipped.clone());
        }
        if s.workspace != was.workspace {
            store.set(&WORKSPACE, s.workspace.clone());
        }
        if s.edit.sections != was.edit.sections {
            store.set(&EDIT_SECTIONS, s.edit.sections.clone());
        }
        if s.edit.groups != was.edit.groups {
            store.set(&EDIT_GROUPS, s.edit.groups.clone());
        }
        if s.edit.show_as_sliders != was.edit.show_as_sliders {
            store.set(&EDIT_SHOW_AS_SLIDERS, s.edit.show_as_sliders.clone());
        }
        if s.edit.temperature_scale != was.edit.temperature_scale {
            store.set(&EDIT_TEMPERATURE_SCALE, s.edit.temperature_scale);
        }
        let (view, before) = (s.scopes, was.scopes);
        if view.scope != before.scope {
            store.set(&SCOPES_GRAPH, view.scope);
        }
        if view.scale != before.scale {
            store.set(&SCOPES_SCALE, view.scale);
        }
        if view.channels != before.channels {
            let shown = Channel::ALL.into_iter().filter(|c| view.shows(*c));
            store.set(&SCOPES_CHANNELS, shown.collect());
        }
        if view.shadow_clipping != before.shadow_clipping {
            store.set(&SCOPES_SHADOW_CLIPPING, view.shadow_clipping);
        }
        if view.highlight_clipping != before.highlight_clipping {
            store.set(&SCOPES_HIGHLIGHT_CLIPPING, view.highlight_clipping);
        }
        if view.gamut_clipping != before.gamut_clipping {
            store.set(&SCOPES_GAMUT_CLIPPING, view.gamut_clipping);
        }
        if view.clipping_marks != before.clipping_marks {
            store.set(&SCOPES_CLIPPING_MARKS, view.clipping_marks);
        }
        let (browser, before) = (s.browser, was.browser);
        if browser.sort.key != before.sort.key {
            store.set(&BROWSER_SORT, browser.sort.key);
        }
        if browser.sort.descending != before.sort.descending {
            store.set(&BROWSER_DESCENDING, browser.sort.descending);
        }
        if browser.thumbnails != before.thumbnails {
            store.set(&BROWSER_THUMBNAILS, browser.thumbnails);
        }
        if browser.rows != before.rows {
            store.set(&BROWSER_ROWS, browser.rows as f32);
        }
        if browser.position != before.position {
            store.set(&BROWSER_POSITION, browser.position);
        }
        if browser.shown != before.shown {
            store.set(&BROWSER_SHOWN, browser.shown);
        }
        if browser.columns != before.columns {
            store.set(&BROWSER_COLUMNS, browser.columns as f32);
        }
        if browser.labels != before.labels {
            store.set(&BROWSER_LABELS, browser.labels);
        }
        if browser.square_thumbnails != before.square_thumbnails {
            store.set(&BROWSER_SQUARE_THUMBNAILS, browser.square_thumbnails);
        }
        if s.keys != was.keys {
            store.set(&KEYS, s.keys.clone());
        }
        if s.export != was.export {
            s.export.write(store);
        }
        if s.metadata != was.metadata {
            s.metadata.write(store);
        }
        if s.tool_settings != was.tool_settings {
            s.tool_settings.write(store, &was.tool_settings);
        }
        if s.ask_before_overwrite != was.ask_before_overwrite {
            store.set(&EXPORT_ASK_BEFORE_OVERWRITE, s.ask_before_overwrite);
        }
        if s.ask_before_discard != was.ask_before_discard {
            store.set(&HISTORY_ASK_BEFORE_DISCARD, s.ask_before_discard);
        }
        if s.style_mode != was.style_mode {
            store.set(&STYLES_MODE, s.style_mode);
        }
        let (notes, before) = (&s.rating_notes, &was.rating_notes);
        if notes.reject != before.reject {
            store.set(&RATINGS_NOTE_REJECT, notes.reject.clone());
        }
        let stars = STARS_NOTES
            .iter()
            .zip(notes.stars.iter().zip(&before.stars));
        let labels = LABELS_NOTES
            .iter()
            .zip(notes.labels.iter().zip(&before.labels));
        for (setting, (note, was)) in stars.chain(labels) {
            if note != was {
                store.set(*setting, note.clone());
            }
        }
    }
}

/// The notes of a rating of 1 to 5 stars, and of each colour label, red to purple.
pub const STARS_NOTES: [&Setting<&'static str>; 5] = [
    &RATINGS_NOTE_STARS_1,
    &RATINGS_NOTE_STARS_2,
    &RATINGS_NOTE_STARS_3,
    &RATINGS_NOTE_STARS_4,
    &RATINGS_NOTE_STARS_5,
];
pub const LABELS_NOTES: [&Setting<&'static str>; 5] = [
    &LABELS_NOTE_RED,
    &LABELS_NOTE_YELLOW,
    &LABELS_NOTE_GREEN,
    &LABELS_NOTE_BLUE,
    &LABELS_NOTE_PURPLE,
];

/// The position `store` holds under `(pixels, scale_factor)`; None unless it holds both.
fn read_position(store: &Store, (pixels, scale_factor): PositionKeys) -> Option<Position> {
    Some(Position {
        pixels: store.get(pixels)?,
        scale_factor: store.get(scale_factor)?,
    })
}

/// Keeps `position` in `pixels` and `scale_factor`, or removes both for None, unless
/// `--conf` gives either, so the file never holds one without the other.
fn keep_position(
    store: &mut Store,
    (pixels, scale_factor): PositionKeys,
    position: Option<Position>,
) {
    if store.overridden(pixels) || store.overridden(scale_factor) {
        return;
    }
    store.set(pixels, position.map(|p| p.pixels));
    store.set(scale_factor, position.map(|p| p.scale_factor));
}

/// Keeps `value` for `setting`, or nothing for None, so that it follows its default.
fn keep<T: Stored>(store: &mut Store, setting: &Setting<T>, value: Option<T::Owned>) {
    match value {
        Some(value) => store.set(setting, value),
        None => store.reset(setting),
    }
}

/// What the app cannot use of what `store` read, beyond what the store itself warned of,
/// each after where it came from, the file or `--conf`: a position without its scale
/// factor, the main window's, Settings', the jobs window's or the log window's, and an
/// accent that is no `#RRGGBB`.
fn warnings(store: &Store) -> Vec<(&str, String)> {
    let from = |setting: &dyn Declared| {
        if store.overridden(setting) {
            CONF_FLAG
        } else {
            store.location().unwrap_or_default()
        }
    };
    let others = WindowKeys::ALL.iter().filter_map(|keys| keys.position);
    let positions = std::iter::once(MAIN_WINDOW)
        .chain(others)
        .filter(|(pixels, scale_factor)| {
            store.get(*pixels).is_some() && store.get(*scale_factor).is_none()
        })
        .map(|(pixels, _)| {
            let warning = format!("{} has no scale factor; not used", pixels.id);
            (from(pixels), warning)
        });
    let accent = store.get(&ACCENT);
    let accent = (accent.as_deref())
        .filter(|text| apertrust_ui::theme::read_rgb(text).is_none())
        .map(|text| {
            let text = toml::Value::from(text);
            let warning = format!("{} cannot be {text}; the theme's is used", ACCENT.id);
            (from(&ACCENT), warning)
        });
    positions.chain(accent).collect()
}

/// The margins round the Viewer's photo and its caption, and the background behind
/// them (`[viewer]`, which no page of the Settings dialog shows; `docs/gui.md`, The
/// photo frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewer {
    /// The default margin, in points.
    pub margin: f32,
    /// The margin while Proof margin is on, as a fraction of the slot's smaller side.
    pub proof_margin: f32,
    /// The background chosen behind the photo; None for the theme's own.
    pub background: Option<apertrust_ui::Background>,
}

/// The guides drawn over the photo while Guides is on, `[guides]` (decision 92; `docs/gui.md`,
/// Guides), which View › Guides and the Toolbar's Guides choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guides {
    /// darktable's guide type, `guides.type`.
    pub kind: apertrust_ui::guides::Guide,
    /// Its flip, `guides.flip`, which only a type that takes one follows.
    pub flip: apertrust_ui::guides::GuideFlip,
}

impl Default for Guides {
    fn default() -> Self {
        Guides {
            kind: GUIDES_TYPE.default(),
            flip: GUIDES_FLIP.default(),
        }
    }
}

/// The log the app keeps in memory, `[log]`, the Settings dialog's Diagnostics, and what
/// its window keeps, `[log_window]` (`docs/gui.md`, The log window).
#[derive(Clone, Debug, PartialEq)]
pub struct Log {
    /// Whether the session's log is kept, from the moment it is on.
    pub keep: bool,
    /// The domains it keeps, and `verbose`'s detail where it holds it, in `-d`'s order.
    pub domains: Vec<apertrust_base::log::Domain>,
    /// Where the log window was last left, None opening it centred over the main window,
    /// and the size it was left at, in points, None opening it at its design's.
    pub window: WindowPlace,
    /// The folder Save to file… last wrote to; None opens its dialog in Downloads.
    pub folder: Option<PathBuf>,
}

impl Default for Log {
    fn default() -> Self {
        Log {
            keep: LOG_KEEP.default(),
            domains: LOG_DOMAINS.default().to_vec(),
            window: WindowPlace::default(),
            folder: None,
        }
    }
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
            margin: VIEWER_MARGIN.default(),
            proof_margin: VIEWER_PROOF_MARGIN.default(),
            background: None,
        }
    }
}

/// How the Browser shows the folder's photos (`[browser]`, `docs/gui.md`, The
/// Browser and The browser bar).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrowserSettings {
    /// The order the photos are shown in.
    pub sort: Sort,
    /// The thumbnails' size.
    pub thumbnails: ThumbnailSize,
    /// The rows it shows at the bottom, as its edge was dragged.
    pub rows: usize,
    /// Where it is in the window.
    pub position: BrowserPosition,
    /// Whether it is shown, or hidden for the Viewer to take its room: the `browser` action.
    pub shown: bool,
    /// The columns it shows at the left or right, as its edge was dragged.
    pub columns: usize,
    /// Whether the thumbnails show their captions: the browser bar's Labels.
    pub labels: bool,
    /// Whether each thumbnail fills its square, cut at its longer sides.
    pub square_thumbnails: bool,
}

impl BrowserSettings {
    /// Whether `chosen` is what it holds, which the menus show checked.
    pub fn holds(&self, chosen: BrowserBarAction) -> bool {
        match chosen {
            BrowserBarAction::Sort(key) => self.sort.key == key,
            BrowserBarAction::Descending(descending) => self.sort.descending == descending,
            BrowserBarAction::Size(size) => self.thumbnails == size,
            BrowserBarAction::Position(position) => self.position == position,
            BrowserBarAction::Labels => self.labels,
        }
    }

    /// How many lines of cells it keeps for the Browser laid out `at`, where it is or along
    /// the bottom under a bottom sheet: rows at the bottom, columns at a side.
    pub fn lines(&self, at: BrowserPosition) -> usize {
        if at.is_column() {
            self.columns
        } else {
            self.rows
        }
    }

    /// Keeps `lines` lines of cells for the Browser laid out `at`.
    pub fn keep_lines(&mut self, at: BrowserPosition, lines: usize) {
        if at.is_column() {
            self.columns = lines;
        } else {
            self.rows = lines;
        }
    }

    /// Takes `chosen` in: Labels turns the captions on or off.
    pub fn apply(&mut self, chosen: BrowserBarAction) {
        match chosen {
            BrowserBarAction::Sort(key) => self.sort.key = key,
            BrowserBarAction::Descending(descending) => self.sort.descending = descending,
            BrowserBarAction::Size(size) => self.thumbnails = size,
            BrowserBarAction::Position(position) => self.position = position,
            BrowserBarAction::Labels => self.labels = !self.labels,
        }
    }
}

impl Default for BrowserSettings {
    fn default() -> Self {
        BrowserSettings {
            sort: Sort {
                key: BROWSER_SORT.default(),
                descending: BROWSER_DESCENDING.default(),
            },
            thumbnails: BROWSER_THUMBNAILS.default(),
            rows: BROWSER_ROWS.default() as usize,
            position: BROWSER_POSITION.default(),
            shown: BROWSER_SHOWN.default(),
            columns: BROWSER_COLUMNS.default() as usize,
            labels: BROWSER_LABELS.default(),
            square_thumbnails: BROWSER_SQUARE_THUMBNAILS.default(),
        }
    }
}

/// The window's placement, as it last stood while neither maximised nor full screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// The inner size, in logical pixels.
    pub size: Option<[f32; 2]>,
    /// The outer position, where the platform reports one (Wayland never does).
    pub position: Option<Position>,
    pub maximized: bool,
}

/// Where the window's corner was: in physical pixels, which Windows and Linux place windows
/// in and which are the same on every monitor there, with the display's scale factor, which
/// turns them into the points macOS places windows in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub pixels: [f32; 2],
    pub scale_factor: f32,
}

/// Where a window other than the main one was last left and the size it was left at, in
/// points without the host's frame, each only where the window keeps it ([`WindowKeys`]),
/// none until it has closed once (`docs/gui.md`, Dialogs and alerts).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowPlace {
    pub position: Option<Position>,
    pub size: Option<[f32; 2]>,
}

impl WindowPlace {
    /// The place `store` holds under `keys`.
    fn read(store: &Store, keys: &WindowKeys) -> WindowPlace {
        WindowPlace {
            position: keys.position.and_then(|keys| read_position(store, keys)),
            size: keys.size.and_then(|size| store.get(size)),
        }
    }

    /// Writes into `store`, under `keys`, what differs from `was`.
    fn write(self, store: &mut Store, was: WindowPlace, keys: &WindowKeys) {
        if let Some(position) = keys.position
            && self.position != was.position
        {
            keep_position(store, position, self.position);
        }
        if let Some(size) = keys.size
            && self.size != was.size
        {
            store.set(size, self.size);
        }
    }
}

/// A position's keys: its pixels, and the display's scale factor then.
type PositionKeys = (
    &'static Setting<Option<[f32; 2]>>,
    &'static Setting<Option<f32>>,
);

/// The main window's position's keys, `window.position` and `window.scale_factor`.
const MAIN_WINDOW: PositionKeys = (&WINDOW_POSITION, &WINDOW_SCALE_FACTOR);

/// The keys a window's place is kept under, each where it keeps one: Settings' window on
/// the Mac and the jobs window keep their position, the log window its position and size,
/// and the Import window, a task window, its size alone (decision 113). A new window's keys
/// go in [`WindowKeys::ALL`] too, so its position is warned of as the others' are.
struct WindowKeys {
    position: Option<PositionKeys>,
    size: Option<&'static Setting<Option<[f32; 2]>>>,
}

impl WindowKeys {
    const SETTINGS: WindowKeys = WindowKeys {
        position: Some((&SETTINGS_WINDOW_POSITION, &SETTINGS_WINDOW_SCALE_FACTOR)),
        size: None,
    };
    const JOBS: WindowKeys = WindowKeys {
        position: Some((&JOBS_WINDOW_POSITION, &JOBS_WINDOW_SCALE_FACTOR)),
        size: None,
    };
    const LOG: WindowKeys = WindowKeys {
        position: Some((&LOG_WINDOW_POSITION, &LOG_WINDOW_SCALE_FACTOR)),
        size: Some(&LOG_WINDOW_SIZE),
    };
    const IMPORT: WindowKeys = WindowKeys {
        position: None,
        size: Some(&IMPORT_WINDOW_SIZE),
    };
    /// Each of them, in the order their warnings are given.
    const ALL: [WindowKeys; 4] = [Self::SETTINGS, Self::JOBS, Self::LOG, Self::IMPORT];
}

/// A view's own state: the tab last shown is `state.toml`'s, by workspace (decision 96).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewState {
    /// The sections the user opened or closed, by id; the others start as their section
    /// does.
    pub sections: BTreeMap<String, bool>,
    /// The collapsible groups the user opened or closed, by tool and group, the same
    /// for every photo; the others start closed.
    pub groups: BTreeMap<String, BTreeMap<String, bool>>,
    /// Whether each tool's tabs show as sliders (true) or as their second view (false), by
    /// tool, the same for every photo (`docs/gui.md`, Show as); a tool not listed shows
    /// sliders.
    pub show_as_sliders: BTreeMap<String, bool>,
    /// Where a temperature sits along its slider's track, White Balance's and Colour
    /// calibration's, `edit.temperature_scale`: the place of a value only, never the
    /// edit.
    pub temperature_scale: TemperatureScale,
}

/// The settings the app's store reads: its own, then the engine's, which the app hands
/// the engine as options (decision 43), then the export settings the Export tool edits
/// (decision 56), the tools' and the import settings the Import tool edits (decision 85).
fn registries() -> Vec<&'static dyn Declared> {
    let engine = engine::registry::ALL.iter();
    let export = apertrust_export::settings::registry::ALL.iter();
    let tools = apertrust_tools::settings::registry::ALL.iter();
    let import = apertrust_library::import::settings::registry::ALL.iter();
    registry::ALL
        .iter()
        .chain(engine)
        .chain(export)
        .chain(tools)
        .chain(import)
        .copied()
        .collect()
}

/// The settings the Settings dialog shows as rows, every owner's the schema puts on a page,
/// in the schema's order (decision 43).
pub fn shown() -> Vec<&'static dyn Declared> {
    let mut shown: Vec<&'static dyn Declared> = registries()
        .into_iter()
        .filter(|setting| setting.page().is_some())
        .collect();
    shown.sort_by_key(|setting| setting.place());
    shown
}

/// `--conf KEY=VALUE`'s, `given` in order, read against the settings the app's store reads,
/// its own and the engine's, before anything else is (decision 43): a key that is none
/// of them, or a value that cannot be read for its kind, is an error, and the app does not
/// start.
pub fn overrides(given: &[String]) -> Result<Overrides, OverrideError> {
    Overrides::read(given, &registries())
}

#[cfg(test)]
mod tests;
