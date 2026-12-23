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

//! What settings keep of the shell (`docs/settings.md`), and the shell following what the
//! Settings dialog changed: its theme, language, scale and the rest, shown in the main
//! window at once.

use apertrust_ui::Mode;
use eframe::egui;

use crate::settings::{self, Settings};
use crate::{Shell, alerts, offered, pointers};

impl Shell {
    /// What settings keep of the shell, and of the interface's scale, which egui holds.
    pub(crate) fn to_settings(&self, ctx: &egui::Context) -> Settings {
        Settings {
            theme: self.theme,
            accent: self.accent,
            accent_on_rockers: self.workspace.accent_on_rockers,
            locale: self.kept_locale,
            scale: ctx.zoom_factor(),
            mode: self.mode,
            marker: self.marker,
            menu_button: self.menu_button,
            system_title_bar: self.system_title_bar,
            toolbar_labels: self.toolbar_labels,
            window: self.window,
            settings_window: self.settings_window,
            jobs_window: self.jobs_window,
            log: self.log.clone(),
            tab_names: self.workspace.tab_names,
            wheel_scrolls_panel: self.wheel_scrolls_panel,
            single_tool: self.workspace.single_tool,
            two_views_open_in: self.two_views_open_in,
            show_hidden: self.workspace.show_hidden,
            // The app-wide setting, which a change of the panel's place in a workspace
            // leaves as it is.
            panel_position: self.workspace.workspaces.app_wide().tools_panel,
            panel_shown: self.panel_shown,
            panel_width: self.panel_width,
            viewer: self.viewer,
            guides: self.guide,
            auto_adjust_skipped: self.auto_adjust_skipped.clone(),
            workspace: self.workspace.kept.clone(),
            edit: settings::ViewState {
                sections: self.workspace.sections.clone(),
                groups: self.groups.clone(),
                show_as_sliders: self.show_as_sliders.clone(),
                temperature_scale: self.temperature_scale,
            },
            scopes: self.scopes,
            browser: settings::BrowserSettings {
                position: self.workspace.workspaces.app_wide().browser,
                ..self.browser
            },
            keys: self.keymap.overrides().clone(),
            export: self.kept_export.clone(),
            metadata: self.kept_metadata.clone(),
            tool_settings: self.tool_settings.clone(),
            ask_before_overwrite: self.overwrite.asks(),
            ask_before_discard: self.discard.asks(),
            style_mode: self.style_mode,
            rating_notes: self.rating_notes.clone(),
            import_column: self.import.column,
            import_window: self.import.window,
            import_opens: self.import.opens,
            card_connected: self.import.card_connected,
            import: self.import.settings.clone(),
            help: self.help.clone(),
            display_profile: self.display_profile.clone(),
            system_pointers: self.system_pointers,
        }
    }

    /// Takes in what the Settings dialog's rows show of `settings` and shows it in the main
    /// window, `ctx`'s: the theme and its accent, the language, the interface's size and
    /// mode, whether rockers take the accent, the sliders' marker, the menu button, the system's title bar, the tab names,
    /// what the wheel does over the Tools panel, whether one processing tool is open at a
    /// time, the view tools with two views open in, square thumbnails, whether Export asks before overwriting and the display's
    /// profile. The engine's settings are the session's at its next start, and nothing of
    /// the shell's.
    pub(crate) fn follow(&mut self, settings: &Settings, ctx: &egui::Context) {
        // Made again from the theme as written, whichever of the two changed.
        if (settings.theme, settings.accent) != (self.theme, self.accent) {
            self.theme = settings.theme;
            self.accent = settings.accent;
            apertrust_ui::set_theme(ctx, self.look());
        }
        self.workspace.accent_on_rockers = settings.accent_on_rockers;
        if settings.locale != self.kept_locale {
            self.kept_locale = settings.locale;
            let locale = settings
                .locale
                .filter(|l| offered(*l, cfg!(debug_assertions)));
            self.locale = locale.unwrap_or(self.system_locale);
            apertrust_ui::set_locale(ctx, self.locale);
            // The built-in styles are named in it.
            self.styles.listed = None;
        }
        if settings.scale != ctx.zoom_factor() {
            ctx.set_zoom_factor(settings.scale);
        }
        self.set_mode(settings.mode, ctx);
        self.marker = settings.marker;
        apertrust_ui::components::set_marker(ctx, self.marker);
        self.menu_button = settings.menu_button;
        // The system's frame comes or goes at once where the app would draw its own; the
        // Mac keeps its frame.
        if settings.system_title_bar != self.system_title_bar {
            self.system_title_bar = settings.system_title_bar;
            if self.caption_buttons {
                let decorations = egui::ViewportCommand::Decorations(self.system_title_bar);
                ctx.send_viewport_cmd(decorations);
            }
        }
        self.toolbar_labels = settings.toolbar_labels;
        self.workspace.tab_names = settings.tab_names;
        self.wheel_scrolls_panel = settings.wheel_scrolls_panel;
        apertrust_ui::components::set_wheel_scrolls_panel(ctx, self.wheel_scrolls_panel);
        self.workspace.single_tool = settings.single_tool;
        // Choosing a view for every tool clears the views chosen on the tools, which then
        // change one tool alone.
        if settings.two_views_open_in != self.two_views_open_in {
            self.two_views_open_in = settings.two_views_open_in;
            self.show_as_sliders.clear();
        }
        self.browser.square_thumbnails = settings.browser.square_thumbnails;
        self.log.keep = settings.log.keep;
        self.log.domains.clone_from(&settings.log.domains);
        self.overwrite =
            alerts::Question::overwrite(settings.ask_before_overwrite, self.overwrite.held());
        self.discard = alerts::Question::discard(settings.ask_before_discard, self.discard.held());
        self.style_mode = settings.style_mode;
        self.rating_notes.clone_from(&settings.rating_notes);
        apertrust_ui::components::set_rating_notes(ctx, self.rating_notes.clone());
        // Settings › Import's default folder and Subfolder, which the Import tool opens with
        // next, When a card is connected, which the app follows at its next drain
        // ([`App::follow_cards`]), and Open Import, where Import opens next (decision 114).
        self.import.settings.clone_from(&settings.import);
        self.import.card_connected = settings.card_connected;
        self.import.opens = settings.import_opens;
        // The display's profile, whose transform the app builds and swaps in at its next
        // frame (`display_colour::follow`).
        self.display_profile.clone_from(&settings.display_profile);
        // Whether pointers may be Apertrust's own, `--safe-mode` keeping them the system's.
        if settings.system_pointers != self.system_pointers {
            self.system_pointers = settings.system_pointers;
            pointers::allow_art(ctx, pointers::art(self.system_pointers, self.safe_mode));
        }
        ctx.request_repaint();
    }

    /// Makes `mode` the interface's, `interface.mode`, and the one the components of
    /// `ctx`'s window ask (decision 94): as Settings or View › Touch Mode sets it. Select
    /// mode, Touch mode's, ends with it.
    pub(crate) fn set_mode(&mut self, mode: Mode, ctx: &egui::Context) {
        self.mode = mode;
        self.select_mode &= mode == Mode::Touch;
        apertrust_ui::set_mode(ctx, mode);
    }
}
