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

//! The shell's part of the actions' availability each frame (`docs/gui.md`, A frame): what
//! the shell holds of the zoom, the Toolbar's customise mode, the workspace's tabs and the
//! dialogs it opens itself, beside what the app adds from the session's mirror.

use apertrust_ui::{Background, Mode, theme};
use eframe::egui;

use crate::actions::{self, ActionId, Focus, State};
use crate::{Shell, help, workspaces, zoom};

impl Shell {
    /// What the actions' availability depends on this frame; `photo` and `edited` come
    /// from the session mirror.
    pub(crate) fn state(&self, ctx: &egui::Context, photo: bool, edited: bool) -> State {
        let recents = self.recent_states();
        let zoom_in = self.zoom_to_step(zoom::ZoomStep::In).is_some();
        let zoom_out = self.zoom_to_step(zoom::ZoomStep::Out).is_some();
        let toolbar_kept = match &self.customising.draft {
            Some(draft) => draft.resettable(),
            None => self.workspace.shown.keeps_toolbar(),
        };
        let every = self.every_section(None);
        State {
            view: self.view,
            photo,
            // The app's, from the session's mirror ([`App::shell_state`]).
            waiting: false,
            editable: false,
            tool_actions: 0,
            shown_as_sliders: self.shown_as_bits(),
            temperature_scale: self.temperature_scale,
            // The shell's own; the app adds the mirror's ([`App::shell_state`]).
            can: actions::ActionSet::of([
                (ActionId::RESET, edited),
                (ActionId::ZOOM_IN, zoom_in),
                (ActionId::ZOOM_IN_ALL, zoom_in),
                (ActionId::ZOOM_OUT, zoom_out),
                (ActionId::ZOOM_OUT_ALL, zoom_out),
                (ActionId::RESET_TOOLBAR, toolbar_kept),
                (
                    ActionId::SHOW_HIDDEN_TOOLS,
                    !self.workspace.show_hidden_given,
                ),
                (ActionId::EXPAND_ALL_TOOLS, !every.open),
                (ActionId::COLLAPSE_ALL_TOOLS, !every.closed),
                (ActionId::GUIDE, help::offered(&self.help, ctx.os())),
            ]),
            checked: actions::ActionSet::of([
                (
                    ActionId::ZOOM_FIT,
                    self.zoom.zoomed.scale == zoom::Scale::Fit,
                ),
                (
                    ActionId::ZOOM_100,
                    self.zoom.zoomed.scale == zoom::Scale::Factor(1.0),
                ),
                (
                    ActionId::FULL_SCREEN,
                    ctx.input(|i| i.viewport().fullscreen).unwrap_or(false),
                ),
                (ActionId::TOOLBAR_LABELS, self.labels_shown()),
                (ActionId::SHOW_HIDDEN_TOOLS, self.workspace.show_hidden),
                (ActionId::GUIDES, self.guides),
                (
                    ActionId::CLIPPING,
                    self.scopes.highlight_clipping
                        && self.scopes.shadow_clipping
                        && self.scopes.gamut_clipping,
                ),
                (
                    ActionId::CLIPPING_HIGHLIGHTS,
                    self.scopes.highlight_clipping,
                ),
                (ActionId::CLIPPING_SHADOWS, self.scopes.shadow_clipping),
                (ActionId::CLIPPING_GAMUT, self.scopes.gamut_clipping),
                (ActionId::SCOPES_CLIPPING_MARKS, self.scopes.clipping_marks),
                (ActionId::TOUCH_MODE, self.mode == Mode::Touch),
            ]),
            view_only: false,
            // The app's, from the photo's history ([`App::shell_state`]).
            unreadable: false,
            discard_why: None,
            compress_why: None,
            no_alert: false,
            samples_why: None,
            // The app's, from the mirror ([`App::shell_state`]).
            auto_adjust_why: None,
            // The app's, from the photo ([`App::shell_state`]).
            exportable: photo,
            text: Focus::of(ctx) == Focus::Text,
            // The app's, from the mirror ([`App::shell_state`]).
            select: actions::Selectable::default(),
            // The app's, from the mirror ([`App::shell_state`]).
            rating: None,
            // One photo until the catalogue.
            photos: usize::from(photo),
            // The app's, from the selection ([`App::shell_state`]).
            exported: usize::from(photo),
            // The app's, from the update check ([`App::shell_state`]).
            update_waiting: false,
            recents,
            // While Find Tool… is open, the tabs give way to its field: their keys and Tools
            // Panel Tab's items do nothing.
            tabs: match self.workspace.find {
                Some(_) => [false; workspaces::MOST_TABS],
                None => self.workspace.shown.enabled(),
            },
            hidden_tab: (self.workspace.find.is_none() && self.hidden_shown())
                .then_some(self.workspace.hidden_chosen),
            scale: ctx.zoom_factor(),
            mode: self.mode,
            zoomed: (self.zoom.room)
                .is_some_and(|room| zoom::overflows(&room.place(&self.zoom.zoomed))),
            dialog: self.about.is_open()
                || self.customising.draft.is_some()
                || self.inside.is_some(),
            // About is modal over the window, and so are the Toolbar's customise mode and a
            // task inside the main window; the open dialog and the host's dialogs are the
            // app's ([`with_dialogs`]).
            modal: self.about.is_open()
                || self.customising.draft.is_some()
                || self.inside.is_some(),
            // The host's, with the focus ([`with_dialogs`]); a task inside the main window
            // holds it as a dialog's own window would: what acts on the window or its photo
            // rests, and Close Window closes the task (decision 114).
            dialog_window: self.inside.is_some(),
            inside: self.inside.is_some(),
            customising: self.customising.draft.is_some(),
            toolbar_place: (self.customising.draft.as_ref())
                .and_then(|draft| Some((draft.selected()?, draft.list().len()))),
            panel_tab: self.workspace.panel_tab,
            workspace: actions::workspace(&self.workspace.shown.id),
            workspace_given: self.workspace.given,
            panel_position: self.panel_position,
            panel_position_given: self.panel_position_given,
            browser_position_given: self.browser_position_given,
            panel_shown: self.panel_shown,
            panel_shown_given: self.panel_shown_given,
            sheet: self.sheet_shown(ctx),
            section: self
                .focused_section(ctx)
                .and_then(|tool| self.placing(tool)),
            viewer: actions::viewer_focused(ctx),
            // A History step's menu's own, as it opens ([`Shell::step_menu`]).
            step: None,
            // A job's row's menu's own, as it is built (`jobs::Do::Menu`).
            job: None,
            browser: self.browser,
            browser_given: self.browser_given,
            grid: self.grid.on,
            // The app's, from the folder it shows ([`App::shell_state`]).
            shown: false,
            background: Background::of(theme(ctx).colors.photo_surround),
            guide: self.guide.kind,
            guide_flip: self.guide.flip,
            guide_type_given: self.guide_type_given,
            guide_flip_given: self.guide_flip_given,
            temperature_scale_given: self.temperature_scale_given,
            escape_kept: self.workspace.escape_kept,
        }
    }
}
