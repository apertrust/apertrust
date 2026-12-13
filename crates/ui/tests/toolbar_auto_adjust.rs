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

//! The Toolbar's Auto adjust (decision 143; `docs/gui.md`, Auto adjust), as the gallery
//! draws it: a face, a chevron opening a check item for each tool with an auto adjust, in
//! the order given, which opens while the face is disabled too, a choice reporting its
//! tool, and no line in its tooltip for a right-click it lacks.

use apertrust_ui::components::{Toolbar, ToolbarAction, ToolbarButton, ToolbarEntry};
use apertrust_ui::gallery::auto_adjust;
use apertrust_ui::testing::themed;
use apertrust_ui::{Builtin, Icon, Mode, translator};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const FACE: &str = "Auto adjust";
const CHEVRON: &str = "Auto adjust options";

/// What the Toolbar is drawn from, and what it reported.
struct Bench {
    /// Whether the face can run.
    enabled: bool,
    reported: Vec<ToolbarAction>,
}

fn bar(enabled: bool) -> Harness<'static, Bench> {
    themed(
        Builtin::Dark,
        Mode::Standard,
        egui::vec2(400.0, 150.0),
        1.0,
        egui::os::OperatingSystem::Nix,
    )
    .build_ui_state(
        |ui, bench: &mut Bench| {
            let words = translator(ui.ctx());
            let face = ToolbarButton::new("auto-adjust", Icon::WandSparkles, FACE)
                .label(FACE)
                .enabled(bench.enabled);
            let tools = [("exposure", true), ("colour_balance", false)];
            let button = ToolbarEntry::Button(auto_adjust(face, &words, &tools));
            let bar = Toolbar::new().entries(vec![button]).labels(true);
            bench.reported.extend(bar.show(ui));
        },
        Bench {
            enabled,
            reported: Vec::new(),
        },
    )
}

/// The chevron opens the list with the face disabled, each tool checked as it is given,
/// and a choice reports the tool's id.
#[test]
fn the_list_opens_while_the_face_is_disabled_and_checks_each_tool() {
    let mut harness = bar(false);
    harness.run();
    let face = harness.get_by_role_and_label(Role::Button, FACE);
    assert!(face.accesskit_node().is_disabled());
    let chevron = harness.get_by_role_and_label(Role::Button, CHEVRON);
    assert!(!chevron.accesskit_node().is_disabled());
    chevron.click();
    harness.run();
    let items: Vec<_> = (harness.query_all_by_role(Role::MenuItemCheckBox))
        .map(|node| {
            let node = node.accesskit_node();
            (node.label().unwrap_or_default(), node.toggled())
        })
        .collect();
    assert_eq!(
        items,
        [
            ("Exposure".to_owned(), Some(Toggled::True)),
            ("Colour balance".to_owned(), Some(Toggled::False)),
        ]
    );
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Colour balance")
        .click();
    harness.run();
    assert_eq!(
        harness.state().reported,
        [ToolbarAction::Button("colour_balance")]
    );
}

/// The face reports its own action while it can run, and nothing while it cannot.
#[test]
fn the_face_runs_only_while_it_is_enabled() {
    let mut harness = bar(true);
    harness.run();
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert_eq!(
        harness.state().reported,
        [ToolbarAction::Button("auto-adjust")]
    );
    let mut harness = bar(false);
    harness.run();
    harness.get_by_role_and_label(Role::Button, FACE).click();
    harness.run();
    assert!(harness.state().reported.is_empty());
}
