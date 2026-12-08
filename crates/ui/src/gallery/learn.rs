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

//! Learn's panel, with the links the app gives it in the language chosen, each by its
//! message's id.

use egui::Ui;

use crate::Icon;
use crate::components::{Learn, LearnGroup, LearnLink};

/// Learn's panel as the app fills it, in `ctx`'s language, each link's id its message's,
/// Keyboard shortcuts drawn disabled until its action is built.
pub fn learn_panel(ctx: &egui::Context) -> Learn {
    let words = crate::translator(ctx);
    let link = |id: &str, icon: Icon| LearnLink::new(id, icon, words.text(id));
    let detailed =
        |id: &str, icon: Icon| link(id, icon).detail(words.text(&format!("{id}-detail")));
    let group = |id: &str, links: Vec<LearnLink>| LearnGroup::new(words.text(id), links);
    let left = vec![
        group(
            "learn-start",
            vec![detailed("learn-first-edit", Icon::Edited)],
        ),
        group(
            "learn-tasks",
            vec![
                link("learn-brighten", Icon::WorksOn),
                link("learn-highlights", Icon::ClipHighlights),
                link("learn-colour-cast", Icon::Pick),
                link("learn-horizon", Icon::Straighten),
                link("learn-import-card", Icon::HardDrive),
                link("learn-export-web", Icon::Export),
            ],
        ),
    ];
    let tiles = vec![
        link("learn-browser", Icon::BrowserLeft),
        link("learn-viewer", Icon::Photo),
        link("learn-tools-panel", Icon::ToolsPanelRight),
        link("learn-toolbar", Icon::Toolbar),
        link("learn-import", Icon::Import),
        link("learn-export", Icon::Export),
        link("learn-tools", Icon::Adjust),
        link("learn-settings", Icon::Settings),
    ];
    let right = vec![
        group(
            "learn-app",
            vec![detailed("learn-window", Icon::PhotosSelected)],
        )
        .tiles(tiles),
        group(
            "learn-concepts",
            vec![
                link("learn-scene-referred", Icon::Info),
                link("learn-two-kinds", Icon::Info),
                link("learn-edit-file", Icon::Info),
                link("learn-processing-order", Icon::Info),
            ],
        ),
    ];
    let footer = vec![
        LearnLink::new("action-guide", Icon::Learn, words.text("action-guide")).strong(),
        link("learn-keyboard-shortcuts", Icon::Keyboard).disabled(words.text("learn-later")),
    ];
    Learn::new(words.text("action-learn"))
        .left(left)
        .right(right)
        .footer(footer, words.text("learn-opens-in-browser"))
}

/// The panel in place, as wide as the page's content, as the sheet is.
pub(super) fn learn(ui: &mut Ui) {
    ui.scope(|ui| {
        ui.set_max_width(560.0);
        let _ = learn_panel(ui.ctx()).show_inside(ui);
    });
}
