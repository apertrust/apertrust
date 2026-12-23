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

//! The actions' state in which everything built can run, the registry as the app starts,
//! and what the tests of the actions' modules share: the platforms, a key, and keys as
//! settings keep them.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use apertrust_ui::Background;
use apertrust_ui::components::ToolsPanelPosition;

use eframe::egui::{Key, Modifiers};

use crate::actions::{
    ACTIONS, ActionId, Bound, Keymap, Registry, Selectable, Shortcut, State, View, first_tabs,
    workspace,
};

/// The registry as the app starts, with the built-in workspaces, built once for the tests
/// that read it; a test that adds to it builds its own.
pub(crate) fn registry() -> &'static Registry {
    static BUILT: OnceLock<Registry> = OnceLock::new();
    BUILT.get_or_init(Registry::new)
}

/// `keymap`'s keys bound to [`registry`]'s actions, as the shell lends them together.
pub(crate) fn bound(keymap: &Keymap) -> Bound<'_> {
    Bound {
        registry: registry(),
        keymap,
    }
}

/// A state in which everything built can run.
pub(crate) fn everything() -> State {
    State {
        view: View::Edit,
        photo: true,
        rating: Some(Default::default()),
        waiting: false,
        editable: true,
        tool_actions: u64::MAX,
        shown_as_sliders: 0,
        temperature_scale: Default::default(),
        // Every declared action's own fact holding, but Reset Toolbar's: no list kept to
        // take out.
        can: (ACTIONS.iter().map(|action| action.id))
            .filter(|id| *id != ActionId::RESET_TOOLBAR)
            .collect(),
        // Zoomed to Fit, the Toolbar's words and the guides on.
        checked: [
            ActionId::ZOOM_FIT,
            ActionId::TOOLBAR_LABELS,
            ActionId::GUIDES,
        ]
        .into_iter()
        .collect(),
        view_only: false,
        unreadable: false,
        discard_why: None,
        compress_why: None,
        no_alert: false,
        samples_why: None,
        auto_adjust_why: None,
        exportable: true,
        text: false,
        select: Selectable {
            all: true,
            none: true,
            invert: true,
            unedited: true,
            previous: true,
        },
        photos: 2,
        exported: 2,
        update_waiting: false,
        recents: [Some(true); crate::recents::MOST],
        tabs: first_tabs(7),
        hidden_tab: Some(false),
        scale: 1.5,
        mode: apertrust_ui::Mode::Standard,
        zoomed: true,
        dialog: false,
        modal: false,
        dialog_window: false,
        inside: false,
        customising: false,
        toolbar_place: None,
        panel_tab: 0,
        workspace: workspace(crate::workspaces::COMPLETE),
        workspace_given: false,
        panel_position: ToolsPanelPosition::Right,
        panel_position_given: false,
        browser_position_given: false,
        panel_shown: true,
        panel_shown_given: false,
        sheet: false,
        section: None,
        viewer: false,
        step: None,
        job: None,
        browser: crate::settings::BrowserSettings::default(),
        browser_given: false,
        grid: false,
        shown: true,
        background: Some(Background::Dark),
        // A type that takes a flip, so every flip can run.
        guide: apertrust_ui::guides::Guide::GoldenMean,
        guide_flip: apertrust_ui::guides::GuideFlip::None,
        guide_type_given: false,
        guide_flip_given: false,
        temperature_scale_given: false,
        escape_kept: false,
    }
}

/// `state`, but with the own facts of `ids` no longer letting them run ([`State::can`]).
pub(crate) fn without(mut state: State, ids: &[ActionId]) -> State {
    state.can.extend(ids.iter().map(|id| (*id, false)));
    state
}

pub(crate) use crate::actions::PLATFORMS;

pub(crate) fn key(modifiers: Modifiers, key: Key) -> Shortcut {
    Shortcut { modifiers, key }
}

pub(crate) fn overrides(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(id, keys)| (id.to_string(), keys.iter().map(|k| k.to_string()).collect()))
        .collect()
}
