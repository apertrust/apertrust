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

//! The keeper of the app's settings, which reads them from the store and hands them back.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use apertrust_base::folders::Folders;
use apertrust_base::settings::{
    CONF_FLAG, Declared, FileStorage, Overrides, Storage, Store, Unsaved,
};
use apertrust_engine::settings as engine;

use super::registry::{self, *};
use super::{Settings, registries, warnings};
use crate::palette::Palette;

/// Keeps the app's settings in the store: reads them once, then hands each frame's to it,
/// which writes them on a thread of its own once they have stood still, and on exit.
pub struct Keeper {
    pub(super) store: Store,
    /// The settings [`apply`](Keeper::apply) took since the last frame, which Settings
    /// changed or the app hands it itself, so [`frame_shown`](Keeper::frame_shown) never
    /// hands them back.
    applied: Vec<&'static str>,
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

    /// What reading the settings could not use, the store's own and the app's, as
    /// [`keep`](Keeper::keep) logs them.
    #[cfg(test)]
    pub fn warnings(&self) -> Vec<String> {
        let mut all = self.store.warnings().to_vec();
        all.extend(
            warnings(&self.store)
                .into_iter()
                .map(|(_, warning)| warning),
        );
        all
    }

    /// Sets `setting` to `text` as `--conf` reads it, as a test changes one the file holds.
    #[cfg(test)]
    pub fn set_text(&mut self, setting: &dyn Declared, text: &str) -> bool {
        self.store.set_text(setting, text)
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
        let keeper = Keeper {
            store,
            applied: Vec::new(),
        };
        (keeper, settings)
    }

    /// Why changes to `settings.toml` are not saved, None while they are: a newer file, one
    /// that cannot be written, or a write that failed since, until one succeeds. Settings
    /// says it (`docs/settings.md`).
    pub fn unsaved(&self) -> Option<Unsaved> {
        self.store.unsaved()
    }

    /// Calls `wake` on the settings writer's thread each time [`unsaved`](Keeper::unsaved)
    /// changes, so Settings shows it without waiting for other input; set once.
    pub fn wake_with(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.store.wake_with(wake);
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
    /// its move into `state.toml`, where it holds no tab for the Complete workspace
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

    /// Whether the app looks for updates on its own, `updates.check`, which Welcome's
    /// Updates page shows chosen.
    pub fn updates_check(&self) -> bool {
        self.store.get(&UPDATES_CHECK)
    }

    /// The Settings dialog's page last shown.
    pub fn page(&self) -> apertrust_base::settings::Page {
        self.store.get(&SETTINGS_WINDOW_PAGE)
    }

    /// The palette the settings choose, for the Settings dialog's own window, which makes
    /// it again as its theme changes.
    pub fn palette(&self) -> Palette {
        Palette::of(&Settings::read(&self.store))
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
        let setting = registries().into_iter().find(|s| s.id() == id);
        self.applied.extend(setting.map(|setting| setting.id()));
        match (setting, value) {
            (Some(setting), Some(value)) => {
                if !self.store.set_value(setting, value) {
                    tracing::warn!(target: "settings", "{id} cannot be {value}; not kept");
                }
            }
            (Some(setting), None) => self.store.reset_value(setting),
            (None, _) => tracing::warn!(target: "settings", "no setting {id}; not kept"),
        }
        let mut updated = Settings::read(&self.store);
        // Zoom keys, the panel edge and View › Touch Mode remain usable when --conf chose
        // their initial value. An unrelated dialog row must not restore that value.
        if self.store.overridden(&INTERFACE_MODE) {
            updated.mode = settings.mode;
        }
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

    /// The interpolator every warp samples with, as `processing.warp_interpolator` gives
    /// it now, which the session takes as it starts and again each time it changes
    /// (decision 123).
    pub fn warp_interpolator(&self) -> apertrust_plugin::WarpInterpolator {
        self.store
            .get(&engine::registry::PROCESSING_WARP_INTERPOLATOR)
    }

    /// Whether a slow slider drag renders at a lower scale, as `engine.lower_slow_drags`
    /// gives it now, which the session takes as it starts and again each time it changes
    /// (decision 132).
    pub fn lower_slow_drags(&self) -> bool {
        self.store.get(&engine::registry::ENGINE_LOWER_SLOW_DRAGS)
    }

    /// Whether a geometry drag moves the last frame in the Viewer, as
    /// `engine.move_geometry_drags` gives it now, which the session takes as it starts and
    /// again each time it changes (decision 181).
    pub fn move_geometry_drags(&self) -> bool {
        self.store
            .get(&engine::registry::ENGINE_MOVE_GEOMETRY_DRAGS)
    }

    /// The method Dynamic Range starts on in a photo with no edit, as `engine.tone_mapper`
    /// gives it now, which the session takes as it starts and again each time it changes
    /// (decisions 33 and 142).
    pub fn tone_mapper(&self) -> apertrust_tools::processing::dynamic_range::Method {
        self.store.get(&engine::registry::ENGINE_TONE_MAPPER)
    }

    /// Takes in a frame's settings at `now`, which the store writes once they have stood
    /// still for a second. Returns how long until they will have, for a frame then.
    pub fn frame(&mut self, now: Instant, settings: &Settings) -> Option<Duration> {
        self.applied.clear();
        settings.write(&mut self.store);
        self.store.poll(now)
    }

    /// Takes in a frame's settings as [`frame`](Keeper::frame) does, and returns, with how
    /// long until they will have stood still, what that changed of `shown`'s values, the
    /// Settings dialog's rows', as `settings.toml` keeps them (none for an optional
    /// setting's none): what the main window changed, as View › Touch Mode does, for an
    /// open Settings to show. A setting [`apply`](Keeper::apply) took since the last frame
    /// is left out: Settings changed it, or the app hands it Settings itself, and the frame
    /// may still hold the value it changed from, as the scale, which egui takes at its next
    /// frame.
    pub fn frame_shown(
        &mut self,
        now: Instant,
        settings: &Settings,
        shown: &[&'static dyn Declared],
    ) -> (Option<Duration>, Vec<(&'static str, Option<toml::Value>)>) {
        let before: Vec<_> = (shown.iter())
            .filter(|setting| !self.applied.contains(&setting.id()))
            .map(|setting| (*setting, self.value(*setting)))
            .collect();
        let wait = self.frame(now, settings);
        let changed = before.into_iter().filter_map(|(setting, was)| {
            let value = self.value(setting);
            (value != was).then_some((setting.id(), value))
        });
        (wait, changed.collect())
    }

    /// When winit reports `Suspended` on Android, as the app leaves the screen: hands what
    /// changed since the last write to the writer at once and waits until it has written it,
    /// or tried, the writer going on ([`Store::save`]).
    pub fn save(&mut self) {
        self.store.save();
    }

    /// On exit: has what changed since the last write written, and waits for it.
    pub fn flush(&mut self) {
        self.store.flush();
    }
}
