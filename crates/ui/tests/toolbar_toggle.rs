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

//! A Toolbar toggle that is on draws its filled icon in `text_strong`, never the accent
//! (decision 92, States), labelled or not, the Toolbar being always in view and its Browser
//! on by default; an icon button's toggle elsewhere, a viewer bar's or a picker's, draws it
//! in `accent_text` (decision 81).

use apertrust_ui::components::{IconButton, Toolbar, ToolbarButton, ToolbarEntry};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Theme};
use egui::accesskit::Role;
use egui::{Color32, Rect, Shape, TextureId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const BROWSER: &str = "Browser";
const ELSEWHERE: &str = "Guides elsewhere";

/// The Toolbar with Browser on, labelled or not, and below it an icon button toggled
/// on, in theme `which`.
fn drawn(which: Builtin, labels: bool) -> Harness<'static> {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 160.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(which)))
        .build_ui(move |ui| {
            let browser = ToolbarButton::new("browser", Icon::BrowserLeft, BROWSER).toggled(true);
            Toolbar::new()
                .entries(vec![ToolbarEntry::Button(browser)])
                .labels(labels)
                .show(ui);
            IconButton::new(Icon::Guides, ELSEWHERE)
                .toggled(true)
                .show(ui);
        });
    harness.run();
    harness
}

/// The tints of the icons drawn inside the button named `name`.
fn icon_tints(harness: &Harness<'_>, name: &str) -> Vec<Color32> {
    let rect: Rect = harness.get_by_role_and_label(Role::Button, name).rect();
    let tints: Vec<Color32> = (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh)
                if mesh.texture_id != TextureId::default()
                    && rect.contains_rect(mesh.calc_bounds()) =>
            {
                mesh.vertices.first().map(|vertex| vertex.color)
            }
            _ => None,
        })
        .collect();
    assert!(!tints.is_empty(), "{name}'s icon drawn");
    tints
}

#[test]
fn a_toolbar_toggle_on_is_text_strong_and_one_elsewhere_the_accent() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        assert_ne!(c.text_strong, c.accent_text, "{which:?}");
        for labels in [false, true] {
            let harness = drawn(which, labels);
            let at = format!("{which:?}, labels {labels}");
            assert_eq!(icon_tints(&harness, BROWSER), [c.text_strong], "{at}");
            assert_eq!(icon_tints(&harness, ELSEWHERE), [c.accent_text], "{at}");
        }
    }
}
