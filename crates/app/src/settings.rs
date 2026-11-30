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
//! version = 2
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
//! show_hidden = true
//! position = "left"
//! width = 480
//!
//! [viewer]
//! margin = 16
//! proof_margin = 0.25
//!
//! [edit.sections]
//! exposure = false
//!
//! [edit.groups.agx]
//! advanced_curve_parameters = true
//!
//! [scopes]
//! graph = "waveform"
//! channels = ["red", "green", "blue", "luminance"]
//!
//! [browser]
//! position = "right"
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
//! system's. The Tools panel's side, right or left, is kept once chosen, app-wide. Its
//! width is in points, as the user dragged it, within the widths it can be dragged to;
//! until then it is the theme's. A tool's collapsible
//! groups are kept by the tool's id and the group's, only those the user opened or
//! closed, the others starting closed (decision 29). The scopes' view is kept by part:
//! the graph, the scale (`linear` or `logarithmic`), the channels shown and whether each
//! clipping overlay is on, each once the user changes it. So is the Browser's: the
//! sort's key and direction, the thumbnails' size, where it is, the rows it shows at the
//! bottom and the columns at a side, each a whole number, whether the thumbnails show
//! their captions and whether each fills its square (`docs/gui.md`, The Browser and The
//! browser bar). The person's notes for the ratings and colour labels are kept only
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

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apertrust_base::folders::Folders;
use apertrust_base::settings::{
    CONF_FLAG, Declared, FileStorage, OverrideError, Overrides, Setting, Storage, Store, Stored,
};
use apertrust_engine::session::library::ImportSettings;
use apertrust_engine::session::{ControlValue, StyleMode};
use apertrust_engine::settings as engine;
use apertrust_tools::{ControlKind, Row, SettingRow, TOOLS};
use apertrust_ui::components::{
    BrowserBarAction, BrowserPosition, Channel, ImportWindow, Marker, MenuButtonStyle, RatingNotes,
    ScopeView, Sort, ThumbnailSize, ToolsPanelPosition,
};
use apertrust_ui::{Builtin, Locale};

use apertrust_export::settings::registry::EXPORT_ASK_BEFORE_OVERWRITE;

use crate::export::Values;
use crate::import::cards::CardConnected;
use registry::*;

/// The app's settings as the settings schema declares them, generated from it by
/// `build.rs` as typed statics, each named after its id, and `ALL`, every one of them, for
/// the store (decision 43).
pub mod registry {
    include!(concat!(env!("OUT_DIR"), "/settings.rs"));

    /// The defaults the schema marks computed, each under its setting's name.
    mod computed {
        use apertrust_ui::{Background, Locale, Theme};

        /// The system's language, the interface's until the user chooses one.
        pub fn locale() -> Locale {
            crate::system_locale()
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
    /// The language the user chose; None follows the system's.
    pub locale: Option<Locale>,
    /// The interface's scale, egui's zoom factor on top of the system's.
    pub scale: f32,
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
    /// Where Settings' own window was last left, on the Mac; None opens it centred over
    /// the main window.
    pub settings_window: Option<Position>,
    /// Where the jobs window was last left; None opens it centred over the main window.
    pub jobs_window: Option<Position>,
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
    /// Whether the Tools panel shows the Hidden tab, Show Hidden Tools (decision 96).
    pub show_hidden: bool,
    /// Where the Tools panel is, at the window's right or left, `tools_panel.position`.
    pub panel_position: ToolsPanelPosition,
    /// The Tools panel's width in points, within `PANEL_WIDTHS`, as the user dragged it;
    /// None for the theme's.
    pub panel_width: Option<f32>,
    /// The margins round the Viewer's photo and caption.
    pub viewer: Viewer,
    /// The guides drawn over the photo while Guides is on.
    pub guides: Guides,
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
    pub sheet_column: f32,
    /// The size the Import window was last left at, in points without the host's frame,
    /// `import.window_size` (decision 113); None opens it at its share of the main window.
    pub import_window: Option<[f32; 2]>,
    /// Where Import opens, in its window or inside the main window, `import.window`
    /// (decision 114).
    pub import_opens: ImportWindow,
    /// What the app does as a card comes in, `import.card_connected`, Settings › Import's
    /// When a card is connected (decision 85).
    pub card_connected: CardConnected,
    /// The Import tool's settings, `import.*` as the library declares them (decision 85).
    pub import: Import,
}

/// The Import tool's settings as the store keeps them, those the library declares
/// (`apertrust_library::import::settings::registry`): Folder, the default folder, Subfolder and
/// Import name; and the app's own, Source's place and folder last used, each a path, empty
/// for none (`import.place`, `import.folder`); written at once as they change, with no
/// history step (decision 85).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub base_folder: String,
    pub default_folder: String,
    pub subfolder: String,
    pub job_code: String,
    pub place: String,
    pub folder: String,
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
    }

    /// The setting `key`, named in full, set to `value`; another key is none of these.
    pub fn set(&mut self, key: &str, value: &str) {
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

impl Default for Settings {
    /// The schema's defaults. What it computes, the language and the Tools panel's width,
    /// and what is kept only once the window or the user sets it, the window's size and
    /// place and Edit's tab, start unkept, as do the tables of sections, groups and keys.
    fn default() -> Self {
        let channels = SCOPES_CHANNELS.default();
        Settings {
            theme: THEME.default(),
            locale: None,
            scale: SCALE.default(),
            marker: SLIDERS_MARKER.default(),
            menu_button: TOOLBAR_MENU_BUTTON.default(),
            system_title_bar: WINDOW_SYSTEM_TITLE_BAR.default(),
            toolbar_labels: TOOLBAR_LABELS.default(),
            window: Window {
                size: None,
                position: None,
                maximized: WINDOW_MAXIMIZED.default(),
            },
            settings_window: None,
            jobs_window: None,
            log: Log::default(),
            tab_names: TOOLS_PANEL_TAB_NAMES.default(),
            wheel_scrolls_panel: TOOLS_PANEL_WHEEL_SCROLLS_PANEL.default(),
            single_tool: TOOLS_PANEL_SINGLE_TOOL.default(),
            show_hidden: TOOLS_PANEL_SHOW_HIDDEN.default(),
            panel_position: TOOLS_PANEL_POSITION.default(),
            panel_width: None,
            viewer: Viewer::default(),
            guides: Guides::default(),
            workspace: WORKSPACE.default().to_owned(),
            edit: ViewState::default(),
            scopes: ScopeView {
                scope: SCOPES_GRAPH.default(),
                scale: SCOPES_SCALE.default(),
                channels: Channel::ALL.map(|channel| channels.contains(&channel)),
                shadow_clipping: SCOPES_SHADOW_CLIPPING.default(),
                highlight_clipping: SCOPES_HIGHLIGHT_CLIPPING.default(),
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
            sheet_column: IMPORT_COLUMN_WIDTH.default(),
            import_window: None,
            import_opens: IMPORT_WINDOW.default(),
            card_connected: IMPORT_CARD_CONNECTED.default(),
            import: Import::default(),
        }
    }
}

impl Settings {
    /// The settings as `store` holds them: what is kept only once set (the language, the
    /// window's size and place, the Tools panel's width, Edit's tab) as kept, the rest as
    /// their values, kept or their defaults.
    fn read(store: &Store) -> Settings {
        let position = |pixels: Option<[f32; 2]>, scale_factor| {
            Some(Position {
                pixels: pixels?,
                scale_factor: scale_factor?,
            })
        };
        let window = position(store.get(&WINDOW_POSITION), store.get(&WINDOW_SCALE_FACTOR));
        let settings_window = position(
            store.get(&SETTINGS_WINDOW_POSITION),
            store.get(&SETTINGS_WINDOW_SCALE_FACTOR),
        );
        let jobs_window = position(
            store.get(&JOBS_WINDOW_POSITION),
            store.get(&JOBS_WINDOW_SCALE_FACTOR),
        );
        let log_window = position(
            store.get(&LOG_WINDOW_POSITION),
            store.get(&LOG_WINDOW_SCALE_FACTOR),
        );
        let shown = store.get(&SCOPES_CHANNELS);
        Settings {
            theme: store.get(&THEME),
            locale: store.kept(&LOCALE),
            scale: store.get(&SCALE),
            marker: store.get(&SLIDERS_MARKER),
            menu_button: store.get(&TOOLBAR_MENU_BUTTON),
            system_title_bar: store.get(&WINDOW_SYSTEM_TITLE_BAR),
            toolbar_labels: store.get(&TOOLBAR_LABELS),
            window: Window {
                size: store.kept(&WINDOW_SIZE),
                position: window,
                maximized: store.get(&WINDOW_MAXIMIZED),
            },
            settings_window,
            jobs_window,
            log: Log {
                keep: store.get(&LOG_KEEP),
                domains: store.get(&LOG_DOMAINS),
                window: log_window,
                size: store.get(&LOG_WINDOW_SIZE),
                folder: store.get(&LOG_WINDOW_FOLDER).map(PathBuf::from),
            },
            tab_names: store.get(&TOOLS_PANEL_TAB_NAMES),
            wheel_scrolls_panel: store.get(&TOOLS_PANEL_WHEEL_SCROLLS_PANEL),
            single_tool: store.get(&TOOLS_PANEL_SINGLE_TOOL),
            show_hidden: store.get(&TOOLS_PANEL_SHOW_HIDDEN),
            panel_position: store.get(&TOOLS_PANEL_POSITION),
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
            workspace: store.get(&WORKSPACE),
            edit: ViewState {
                sections: store.get(&EDIT_SECTIONS),
                groups: store.get(&EDIT_GROUPS),
            },
            scopes: ScopeView {
                scope: store.get(&SCOPES_GRAPH),
                scale: store.get(&SCOPES_SCALE),
                // Each named once or more; the others hidden.
                channels: Channel::ALL.map(|channel| shown.contains(&channel)),
                shadow_clipping: store.get(&SCOPES_SHADOW_CLIPPING),
                highlight_clipping: store.get(&SCOPES_HIGHLIGHT_CLIPPING),
            },
            browser: BrowserSettings {
                sort: Sort {
                    key: store.get(&BROWSER_SORT),
                    descending: store.get(&BROWSER_DESCENDING),
                },
                thumbnails: store.get(&BROWSER_THUMBNAILS),
                rows: store.get(&BROWSER_ROWS) as usize,
                position: store.get(&BROWSER_POSITION),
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
            sheet_column: store.get(&IMPORT_COLUMN_WIDTH),
            import_window: store.get(&IMPORT_WINDOW_SIZE),
            import_opens: store.get(&IMPORT_WINDOW),
            card_connected: store.get(&IMPORT_CARD_CONNECTED),
            import: Import::read(store),
        }
    }

    /// Sets in `store` what differs from the app's reading of it ([`Settings::read`]). A
    /// setting `--conf` gives that the user changed, as the scale by its keys, is offered
    /// each frame and refused by the store, so the file keeps its own value.
    #[expect(
        clippy::too_many_lines,
        reason = "one write per setting, field for field; #882 writes the window places once"
    )]
    fn write(&self, store: &mut Store) {
        let (s, was) = (self, &Settings::read(store));
        if s.theme != was.theme {
            store.set(&THEME, s.theme);
        }
        if s.locale != was.locale {
            keep(store, &LOCALE, s.locale);
        }
        if s.scale != was.scale {
            store.set(&SCALE, s.scale);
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
            keep_position(
                store,
                &WINDOW_POSITION,
                &WINDOW_SCALE_FACTOR,
                s.window.position,
            );
        }
        if s.settings_window != was.settings_window {
            let (pixels, scale_factor) = (&SETTINGS_WINDOW_POSITION, &SETTINGS_WINDOW_SCALE_FACTOR);
            keep_position(store, pixels, scale_factor, s.settings_window);
        }
        if s.jobs_window != was.jobs_window {
            let (pixels, scale_factor) = (&JOBS_WINDOW_POSITION, &JOBS_WINDOW_SCALE_FACTOR);
            keep_position(store, pixels, scale_factor, s.jobs_window);
        }
        let (log, before) = (&s.log, &was.log);
        if log.keep != before.keep {
            store.set(&LOG_KEEP, log.keep);
        }
        if log.domains != before.domains {
            store.set(&LOG_DOMAINS, log.domains.clone());
        }
        if log.window != before.window {
            let (pixels, scale_factor) = (&LOG_WINDOW_POSITION, &LOG_WINDOW_SCALE_FACTOR);
            keep_position(store, pixels, scale_factor, log.window);
        }
        if log.size != before.size {
            store.set(&LOG_WINDOW_SIZE, log.size);
        }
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
        if s.show_hidden != was.show_hidden {
            store.set(&TOOLS_PANEL_SHOW_HIDDEN, s.show_hidden);
        }
        if s.panel_position != was.panel_position {
            store.set(&TOOLS_PANEL_POSITION, s.panel_position);
        }
        if s.panel_width != was.panel_width {
            keep(store, &TOOLS_PANEL_WIDTH, s.panel_width);
        }
        if s.sheet_column != was.sheet_column {
            store.set(&IMPORT_COLUMN_WIDTH, s.sheet_column);
        }
        if s.import_window != was.import_window {
            store.set(&IMPORT_WINDOW_SIZE, s.import_window);
        }
        if s.import_opens != was.import_opens {
            store.set(&IMPORT_WINDOW, s.import_opens);
        }
        if s.card_connected != was.card_connected {
            store.set(&IMPORT_CARD_CONNECTED, s.card_connected);
        }
        if s.import != was.import {
            s.import.write(store, &was.import);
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
        if s.workspace != was.workspace {
            store.set(&WORKSPACE, s.workspace.clone());
        }
        if s.edit.sections != was.edit.sections {
            store.set(&EDIT_SECTIONS, s.edit.sections.clone());
        }
        if s.edit.groups != was.edit.groups {
            store.set(&EDIT_GROUPS, s.edit.groups.clone());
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

/// The tools' settings (decision 29; `docs/pickers.md`, A tool's settings): each kept
/// setting of [`apertrust_tools::settings::registry`], by its tool and its id there,
/// as the value its row (`Row::Setting`) shows and the picker's commands carry, and a
/// reference row's two (`Row::Reference`, decision 88), its L and its photo's path, each
/// optional, none until a pick measures one and none again once cleared. Kept by the app
/// as darktable keeps its darktablerc, never in an edit, and sent with
/// `PickerCommand::On` and `Settings`, a photo's path never. One `--conf` gives keeps its
/// value for the run, as the store keeps it (decision 43): a set of it is refused, a
/// measured value's too, and its row is drawn disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSettings {
    values: BTreeMap<(&'static str, &'static str), ControlValue>,
    /// A reference's photo's path, by its tool and its setting.
    texts: BTreeMap<(&'static str, &'static str), String>,
    /// Those `--conf` gives for this run.
    overridden: BTreeSet<(&'static str, &'static str)>,
}

/// Each kept setting at its default, darktable's; a reference none.
impl Default for ToolSettings {
    fn default() -> ToolSettings {
        ToolSettings {
            values: kept()
                .filter_map(|(tool, id, kind, _)| match kind {
                    Kept::Row(row) => Some(((tool, id), row.default())),
                    Kept::Optional | Kept::Text => None,
                })
                .collect(),
            texts: BTreeMap::new(),
            overridden: BTreeSet::new(),
        }
    }
}

impl ToolSettings {
    /// None kept, nothing overridden.
    pub const fn new() -> ToolSettings {
        ToolSettings {
            values: BTreeMap::new(),
            texts: BTreeMap::new(),
            overridden: BTreeSet::new(),
        }
    }

    /// Every kept setting's value in `store`, read by its row's kind: a number, the
    /// option a choice's id names, or a boolean; one that cannot be read is its default,
    /// a reference's none. Those `--conf` gives are marked so.
    pub fn read(store: &Store) -> ToolSettings {
        let mut settings = ToolSettings::new();
        for (tool, id, kind, declared) in kept() {
            let value = store.value(declared);
            match kind {
                Kept::Row(row) => {
                    let value = value.as_ref().and_then(|value| control_value(row, value));
                    let value = value.unwrap_or_else(|| row.default());
                    settings.values.insert((tool, id), value);
                }
                Kept::Optional => {
                    let number = value.as_ref().and_then(toml::Value::as_float).or_else(|| {
                        value
                            .as_ref()
                            .and_then(toml::Value::as_integer)
                            .map(|n| n as f64)
                    });
                    if let Some(number) = number {
                        let number = ControlValue::Number(number as f32);
                        settings.values.insert((tool, id), number);
                    }
                }
                Kept::Text => {
                    if let Some(text) = value.as_ref().and_then(toml::Value::as_str) {
                        settings.texts.insert((tool, id), text.to_owned());
                    }
                }
            }
            if store.overridden(declared) {
                settings.overridden.insert((tool, id));
            }
        }
        // A reference's L `--conf` gives was measured on no photo the file names: the
        // photo left out for the run, the file keeping it (decision 88).
        for (tool, lightness, photo) in references() {
            if settings.overridden(tool, lightness) {
                settings.texts.remove(&(tool, photo));
            }
        }
        settings
    }

    /// Whether `--conf` gives `tool`'s setting `setting` for this run.
    pub fn overridden(&self, tool: &str, setting: &str) -> bool {
        (self.overridden.iter()).any(|&(m, s)| m == tool && s == setting)
    }

    /// Sets in `store` each value that differs from `was`, and removes a reference's that
    /// was cleared.
    fn write(&self, store: &mut Store, was: &ToolSettings) {
        for (tool, id, kind, declared) in kept() {
            let value = match kind {
                Kept::Row(row) => {
                    let value = self.get(tool, id);
                    if value == was.get(tool, id) {
                        continue;
                    }
                    value.and_then(|value| toml_value(row, value))
                }
                Kept::Optional => {
                    let value = self.get(tool, id);
                    if value == was.get(tool, id) {
                        continue;
                    }
                    match value {
                        Some(ControlValue::Number(n)) => Some(toml::Value::Float(f64::from(*n))),
                        _ => None,
                    }
                }
                Kept::Text => {
                    let text = self.text(tool, id);
                    if text == was.text(tool, id) {
                        continue;
                    }
                    text.map(|text| toml::Value::String(text.to_owned()))
                }
            };
            match value {
                Some(value) => {
                    store.set_value(declared, &value);
                }
                None if !matches!(kind, Kept::Row(_)) => store.reset_value(declared),
                None => {}
            }
        }
    }

    /// `tool`'s setting `setting`, if it is kept and has a value.
    pub fn get(&self, tool: &str, setting: &str) -> Option<&ControlValue> {
        self.values
            .iter()
            .find(|((m, s), _)| *m == tool && *s == setting)
            .map(|(_, value)| value)
    }

    /// `tool`'s text setting `setting`, a reference's photo's path, if it has one.
    pub fn text(&self, tool: &str, setting: &str) -> Option<&str> {
        self.texts
            .iter()
            .find(|((m, s), _)| *m == tool && *s == setting)
            .map(|(_, text)| text.as_str())
    }

    /// Sets `tool`'s setting `setting`, if it is kept, a number or a choice, and `--conf`
    /// does not give it.
    pub fn set(&mut self, tool: &str, setting: &str, value: ControlValue) {
        if self.overridden(tool, setting) {
            return;
        }
        let found = kept()
            .find(|(m, s, kind, _)| *m == tool && *s == setting && !matches!(kind, Kept::Text));
        if let Some((tool, setting, _, _)) = found {
            self.values.insert((tool, setting), value);
        }
    }

    /// Sets `tool`'s text setting `setting`, if it is kept and `--conf` does not give it.
    pub fn set_text(&mut self, tool: &str, setting: &str, text: String) {
        if self.overridden(tool, setting) {
            return;
        }
        let found = kept()
            .find(|(m, s, kind, _)| *m == tool && *s == setting && matches!(kind, Kept::Text));
        if let Some((tool, setting, _, _)) = found {
            self.texts.insert((tool, setting), text);
        }
    }

    /// Sets `tool`'s reference whole (decision 88): its L in `lightness` and the path of
    /// the photo it was measured on in `photo`, or no path where none is known, so an L
    /// never stays beside another photo's path. Both or neither: nothing where `--conf`
    /// gives either.
    pub fn set_reference(
        &mut self,
        tool: &str,
        (lightness, photo): (&str, &str),
        value: ControlValue,
        path: Option<String>,
    ) {
        if self.overridden(tool, lightness) || self.overridden(tool, photo) {
            return;
        }
        self.set(tool, lightness, value);
        match path {
            Some(path) => self.set_text(tool, photo, path),
            None => self.clear(tool, photo),
        }
    }

    /// Clears `tool`'s reference whole, its L and its photo's path: both or neither,
    /// nothing where `--conf` gives either.
    pub fn clear_reference(&mut self, tool: &str, (lightness, photo): (&str, &str)) {
        if self.overridden(tool, lightness) || self.overridden(tool, photo) {
            return;
        }
        self.clear(tool, lightness);
        self.clear(tool, photo);
    }

    /// Clears `tool`'s optional setting `setting`, a reference's L or its photo, unless
    /// `--conf` gives it.
    pub fn clear(&mut self, tool: &str, setting: &str) {
        if self.overridden(tool, setting) {
            return;
        }
        let optional = kept()
            .any(|(m, s, kind, _)| m == tool && s == setting && !matches!(kind, Kept::Row(_)));
        if optional {
            self.values
                .retain(|(m, s), _| !(*m == tool && *s == setting));
            self.texts
                .retain(|(m, s), _| !(*m == tool && *s == setting));
        }
    }

    /// Every text setting's value, the references' photos' paths.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.texts.values().map(String::as_str)
    }

    /// `tool`'s kept settings that have a value, as its picker's commands carry them: no
    /// text, which no pick reads.
    pub fn of(&self, tool: &str) -> Vec<(&'static str, ControlValue)> {
        (self.values.iter())
            .filter(|((m, _), _)| *m == tool)
            .map(|((_, setting), value)| (*setting, value.clone()))
            .collect()
    }
}

/// How a kept tool setting is kept: as its row's kind, as an optional number, a
/// reference's L, or as an optional text, a reference's photo's path.
#[derive(Clone, Copy)]
enum Kept {
    Row(&'static SettingRow),
    Optional,
    Text,
}

/// Each tool's reference (`Row::Reference`): its tool's id, its L's setting and its photo's.
fn references() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    TOOLS.iter().flat_map(|tool| {
        let id = tool.definition().tool.id;
        tool.definition().rows().filter_map(move |row| match row {
            Row::Reference {
                lightness, photo, ..
            } => Some((id, *lightness, *photo)),
            _ => None,
        })
    })
}

/// Each kept tool setting: its tool's id, its id, how it is kept and its declaration.
fn kept() -> impl Iterator<Item = (&'static str, &'static str, Kept, &'static dyn Declared)> {
    TOOLS.iter().flat_map(|tool| {
        let id = tool.definition().tool.id;
        let declared = move |setting: &'static str, kind: Kept| {
            apertrust_tools::settings::setting(id, setting).map(|d| (id, setting, kind, d))
        };
        tool.definition()
            .rows()
            .flat_map(move |row| match row {
                Row::Setting(setting) => vec![declared(setting.id, Kept::Row(setting))],
                Row::Reference {
                    lightness, photo, ..
                } => vec![
                    declared(lightness, Kept::Optional),
                    declared(photo, Kept::Text),
                ],
                _ => Vec::new(),
            })
            .flatten()
    })
}

/// A tool setting's value as `settings.toml` keeps it, read as its row's kind.
fn control_value(row: &SettingRow, value: &toml::Value) -> Option<ControlValue> {
    match row.kind {
        ControlKind::Number { .. } => match value {
            toml::Value::Float(n) => Some(ControlValue::Number(*n as f32)),
            toml::Value::Integer(n) => Some(ControlValue::Number(*n as f32)),
            _ => None,
        },
        ControlKind::Choice { options, .. } => {
            let id = value.as_str()?;
            let index = options.iter().position(|option| *option == id)?;
            Some(ControlValue::Choice(index as u32))
        }
        ControlKind::Bool { .. } => value.as_bool().map(ControlValue::Bool),
        _ => None,
    }
}

/// A tool setting's value as `settings.toml` keeps it.
fn toml_value(row: &SettingRow, value: &ControlValue) -> Option<toml::Value> {
    match (row.kind, value) {
        (ControlKind::Number { .. }, ControlValue::Number(n)) => {
            Some(toml::Value::Float(f64::from(*n)))
        }
        (ControlKind::Choice { options, .. }, ControlValue::Choice(index)) => options
            .get(*index as usize)
            .map(|option| toml::Value::String((*option).to_owned())),
        (ControlKind::Bool { .. }, ControlValue::Bool(on)) => Some(toml::Value::Boolean(*on)),
        _ => None,
    }
}

/// Keeps `position` in `pixels` and `scale_factor`, or removes both for None, unless
/// `--conf` gives either, so the file never holds one without the other.
fn keep_position(
    store: &mut Store,
    pixels: &Setting<Option<[f32; 2]>>,
    scale_factor: &Setting<Option<f32>>,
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
/// factor, the main window's, Settings', the jobs window's or the log window's.
fn warnings(store: &Store) -> Vec<(&str, String)> {
    [
        (&WINDOW_POSITION, &WINDOW_SCALE_FACTOR),
        (&SETTINGS_WINDOW_POSITION, &SETTINGS_WINDOW_SCALE_FACTOR),
        (&JOBS_WINDOW_POSITION, &JOBS_WINDOW_SCALE_FACTOR),
        (&LOG_WINDOW_POSITION, &LOG_WINDOW_SCALE_FACTOR),
    ]
    .into_iter()
    .filter(|(pixels, scale_factor)| {
        store.get(*pixels).is_some() && store.get(*scale_factor).is_none()
    })
    .map(|(pixels, _)| {
        let from = if store.overridden(pixels) {
            CONF_FLAG
        } else {
            store.location().unwrap_or_default()
        };
        (from, format!("{} has no scale factor; not used", pixels.id))
    })
    .collect()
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
    /// Where the log window was last left; None opens it centred over the main window.
    pub window: Option<Position>,
    /// The size it was last left at, in points; None opens it at its design's.
    pub size: Option<[f32; 2]>,
    /// The folder Save to file… last wrote to; None opens its dialog in Downloads.
    pub folder: Option<PathBuf>,
}

impl Default for Log {
    fn default() -> Self {
        Log {
            keep: LOG_KEEP.default(),
            domains: LOG_DOMAINS.default().to_vec(),
            window: None,
            size: None,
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

    /// How many lines of cells it keeps where it is: rows at the bottom, columns at a side.
    pub fn lines(&self) -> usize {
        if self.position.is_column() {
            self.columns
        } else {
            self.rows
        }
    }

    /// Keeps `lines` lines of cells where it is.
    pub fn keep_lines(&mut self, lines: usize) {
        if self.position.is_column() {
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

/// A view's own state: the tab last shown is `state.toml`'s, by workspace (decision 96).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewState {
    /// The sections the user opened or closed, by id; the others start as their section
    /// does.
    pub sections: BTreeMap<String, bool>,
    /// The collapsible groups the user opened or closed, by tool and group, the same
    /// for every photo; the others start closed.
    pub groups: BTreeMap<String, BTreeMap<String, bool>>,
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

/// Keeps the app's settings in the store: reads them once, then hands each frame's to it,
/// which writes them on a thread of its own once they have stood still, and on exit.
pub struct Keeper {
    store: Store,
}

impl Keeper {
    /// Reads the settings from `storage`, `overrides` over them for this run, logging what
    /// it could not use, and starts the store's writer unless the storage must not be
    /// written.
    pub fn open_with(storage: Box<dyn Storage>, overrides: &Overrides) -> (Keeper, Settings) {
        Keeper::keep(Store::open(storage, &registries()), overrides)
    }

    /// Reads the settings from `settings.toml` in the user data folder of `folders`, as
    /// [`open_with`](Keeper::open_with) does, or keeps nothing where there is none
    /// ([`Folders::find`]), `overrides` over them either way.
    pub fn open_in(folders: Option<&Folders>, overrides: &Overrides) -> (Keeper, Settings) {
        match folders {
            Some(folders) => {
                let storage = Box::new(FileStorage::new(folders.settings()));
                Keeper::open_with(storage, overrides)
            }
            None => Keeper::keep(Store::nowhere(&registries()), overrides),
        }
    }

    /// [`open_with`](Keeper::open_with) with nothing set for the run, as tests open them.
    #[cfg(test)]
    pub fn open(storage: Box<dyn Storage>) -> (Keeper, Settings) {
        Keeper::open_with(storage, &Overrides::default())
    }

    /// A keeper with nowhere to keep anything, for a system that gives no folder for
    /// settings: the defaults, never written.
    #[cfg(test)]
    pub fn nowhere() -> (Keeper, Settings) {
        Keeper::open_in(None, &Overrides::default())
    }

    /// Keeps `store`'s settings with `overrides` over them, logging what it could not use
    /// and each of the app's own settings `overrides` give, under `-d settings`; the
    /// engine's are logged as [`engine`](Keeper::engine) reads them.
    fn keep(store: Store, overrides: &Overrides) -> (Keeper, Settings) {
        let store = store.with_overrides(overrides);
        for (from, warning) in warnings(&store) {
            tracing::warn!(target: "settings", "{from}: {warning}");
        }
        for &setting in registry::ALL {
            if let Some(value) = overrides.value(setting) {
                let id = setting.id();
                tracing::debug!(target: "settings", "{id}: {value}, from: {CONF_FLAG}");
            }
        }
        let settings = Settings::read(&store);
        (Keeper { store }, settings)
    }

    /// Whether `--conf` sets `setting` for this run, so the Settings dialog draws its row
    /// disabled, saying why (decision 43).
    pub fn overridden(&self, setting: &dyn Declared) -> bool {
        self.store.overridden(setting)
    }

    /// `setting`'s value, as `settings.toml` keeps it, for the Settings dialog's row.
    pub fn value(&self, setting: &dyn Declared) -> Option<toml::Value> {
        self.store.value(setting)
    }

    /// The recent folders an earlier build kept in settings, `library.recent_folders`,
    /// newest first: read only for their move into `state.toml`, where it has no list yet
    /// ([`crate::recents`]), and never written.
    pub fn old_recent_folders(&self) -> Vec<PathBuf> {
        let folders = self.store.get(&LIBRARY_RECENT_FOLDERS).into_iter();
        folders.map(PathBuf::from).collect()
    }

    /// The Tools panel's tab an earlier build kept in settings, `edit.tab`: read only for
    /// its move into `state.toml`, where it holds no tab for the Default workspace
    /// (`Recents::move_tab`), and never written: the file's own, never a `--conf` value for
    /// one run.
    pub fn old_tab(&self) -> Option<String> {
        self.store.kept_in_file(&EDIT_TAB)
    }

    /// Whether the start reopens what was open last, `library.reopen_last`, read once as
    /// the app starts (`docs/gui.md`, The start window).
    pub fn reopen_last(&self) -> bool {
        self.store.get(&LIBRARY_REOPEN_LAST)
    }

    /// The Settings dialog's page last shown.
    pub fn page(&self) -> apertrust_base::settings::Page {
        self.store.get(&SETTINGS_WINDOW_PAGE)
    }

    /// Takes in what the user changed in the Settings dialog: the setting `id` set to
    /// `value`, as `settings.toml` keeps it, or reset for none, after a frame's `settings`,
    /// so nothing the shell changed meanwhile is lost. Returns the settings as they are
    /// then, for the shell to show. A setting no registry of the store's has, or a value its
    /// kind cannot read, changes nothing, with a warning; one `--conf` gives is refused, as
    /// the store refuses every set of it.
    pub fn apply(
        &mut self,
        settings: &Settings,
        id: &str,
        value: Option<&toml::Value>,
    ) -> Settings {
        settings.write(&mut self.store);
        match (registries().into_iter().find(|s| s.id() == id), value) {
            (Some(setting), Some(value)) => {
                if !self.store.set_value(setting, value) {
                    tracing::warn!(target: "settings", "{id} cannot be {value}; not kept");
                }
            }
            (Some(setting), None) => self.store.reset_value(setting),
            (None, _) => tracing::warn!(target: "settings", "no setting {id}; not kept"),
        }
        let mut updated = Settings::read(&self.store);
        // Zoom keys and the panel edge remain usable when --conf chose their initial
        // geometry. An unrelated dialog row must not restore that initial value.
        if self.store.overridden(&SCALE) {
            updated.scale = settings.scale;
        }
        if self.store.overridden(&TOOLS_PANEL_WIDTH) {
            updated.panel_width = settings.panel_width;
        }
        updated
    }

    /// The engine's settings as `--conf` and the file give them, as the plain options the
    /// engine takes, each logged under `-d settings` with where it came from: `--conf`,
    /// the file or the default, since the app has no flag over them; wgpu's `WGPU_BACKEND`
    /// before `engine.backend`.
    pub fn engine(&self) -> engine::Options {
        engine::Options::read(&self.store, &engine::Flags::default())
    }

    /// The engine's settings as [`Keeper::engine`] gives them, but for the graphics card,
    /// `adapter`, and the graphics API, `api`, for this run, the file and `--conf` keeping
    /// theirs: `--safe-mode`, or a start after one that did not finish, `by` saying which
    /// (decision 82; `recovery`).
    pub fn engine_instead(
        &self,
        adapter: &str,
        api: apertrust_engine::gpu::Backend,
        by: &'static str,
    ) -> engine::Options {
        engine::Options::instead(&self.store, adapter, api, by)
    }

    /// The graphics card and graphics API settings as `--conf` and the file give them,
    /// unchecked: what a start tries to open its device with (`recovery`).
    pub fn graphics(&self) -> (String, apertrust_engine::gpu::Backend) {
        let adapter = self.store.get(&engine::registry::ENGINE_ADAPTER);
        let backend = self.store.get(&engine::registry::ENGINE_BACKEND);
        (adapter, backend)
    }

    /// The disk cache's limit as `cache.limited` and `cache.limit` give it now, which the
    /// session takes as it starts and again each time it changes (decision 76).
    pub fn cache_limit(&self) -> apertrust_base::cache::Limit {
        engine::cache_limit(&self.store)
    }

    /// From which size a photo with no edit shows a render of its raw, as
    /// `library.raw_thumbnails_from` gives it now, which the session is given as it starts
    /// and again each time it changes.
    pub fn raw_thumbnails(&self) -> apertrust_engine::session::library::RawThumbnails {
        self.store
            .get(&engine::registry::LIBRARY_RAW_THUMBNAILS_FROM)
    }

    /// Takes in a frame's settings at `now`, which the store writes once they have stood
    /// still for a second. Returns how long until they will have, for a frame then.
    pub fn frame(&mut self, now: Instant, settings: &Settings) -> Option<Duration> {
        settings.write(&mut self.store);
        self.store.poll(now)
    }

    /// On exit: has what changed since the last write written, and waits for it.
    pub fn flush(&mut self) {
        self.store.flush();
    }
}

/// What tests of settings share.
#[cfg(test)]
pub mod testing {
    use std::path::PathBuf;

    use apertrust_base::settings::{FileStorage, Storage};

    /// A folder of a test's own, empty, removed when the test ends.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Folder {
            let path = std::env::temp_dir()
                .join(format!("apertrust-settings-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("a temporary folder");
            Folder(path)
        }

        pub fn settings(&self) -> PathBuf {
            self.0.join("settings.toml")
        }

        pub fn storage(&self) -> Box<dyn Storage> {
            Box::new(FileStorage::new(self.settings()))
        }

        /// The names of the files in it, sorted.
        pub fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .expect("the folder")
                .map(|e| {
                    e.expect("an entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            names.sort();
            names
        }

        pub fn text(&self) -> String {
            std::fs::read_to_string(self.settings()).expect("the settings file")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests;
