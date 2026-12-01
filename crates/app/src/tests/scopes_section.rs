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

//! The Scopes section: its readings and its graphs.

use super::*;

/// What the scopes' graph, `name`, says to screen readers.
fn graph_says(harness: &Harness<'_, Bench>, name: &str) -> String {
    let graph = harness.get_by_role_and_label(Role::Image, name);
    let said = graph.accesskit_node().description();
    said.unwrap_or_default().to_owned()
}

fn counted(histogram: bool, waveform: bool, vectorscope: bool) -> Command {
    Command::Scopes(Some(Graphs {
        histogram,
        waveform,
        vectorscope,
    }))
}

#[test]
fn scopes_are_pinned_over_the_adjust_tab_s_tools_and_count_the_histogram() {
    let folder = crate::testing::settings::Folder::new("scopes-pinned");
    let mut harness = kept_bench(&folder);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    let scopes = harness.get_by_role_and_label(Role::Button, "Scopes").rect();
    let exposure = harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .rect();
    let graph = harness
        .get_by_role_and_label(Role::Image, "Histogram")
        .rect();
    assert!(
        scopes.bottom() <= graph.top() && graph.bottom() <= exposure.top(),
        "Scopes {scopes:?}, its graph {graph:?}, Exposure {exposure:?}"
    );
    assert_eq!(graph_says(&harness, "Histogram"), "Nothing measured yet");
    // Every graph can be chosen; the overlays wait for the app to draw them.
    let vectorscope = harness.get_by_role_and_label(Role::RadioButton, "Vectorscope");
    assert!(!vectorscope.accesskit_node().is_disabled());
    for name in ["Show shadow clipping", "Show highlight clipping"] {
        let control = harness.get_by_label(name).accesskit_node();
        assert!(control.is_disabled(), "{name}");
    }
    assert_eq!(scopes_sent(&harness), [counted(true, false, false)]);
    // Every editing tab pins it.
    harness.get_by_role_and_label(Role::Tab, "Geometry").click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, 3);
    harness.get_by_role_and_label(Role::Button, "Scopes");
    assert_eq!(scopes_sent(&harness), [counted(true, false, false)]);
}

#[test]
fn the_latest_reading_reaches_the_scopes() {
    let folder = crate::testing::settings::Folder::new("scopes-reading");
    let mut harness = kept_bench(&folder);
    harness.run();
    let reading = crate::testing::scopes::reading(true, false, false);
    harness.state_mut().mirror.scopes.receive(&reading);
    harness.run();
    assert_eq!(
        graph_says(&harness, "Histogram"),
        "Shadows clipped: 0.01%, highlights clipped: 5%"
    );
    // The waveform chosen, the reading in hand has none until the next arrives.
    harness
        .get_by_role_and_label(Role::RadioButton, "Waveform")
        .click();
    harness.run();
    assert_eq!(graph_says(&harness, "Waveform"), "Nothing measured yet");
    let reading = crate::testing::scopes::reading(false, true, false);
    harness.state_mut().mirror.scopes.receive(&reading);
    harness.run();
    assert_eq!(
        graph_says(&harness, "Waveform"),
        "Shadows clipped: 0.01%, highlights clipped: 5%"
    );
    // A photo closing takes its reading with it.
    harness.state_mut().mirror.scopes.forget();
    harness.run();
    assert_eq!(graph_says(&harness, "Waveform"), "Nothing measured yet");
}

#[test]
fn the_scopes_ask_again_as_the_graph_changes_and_the_section_opens_and_closes() {
    let folder = crate::testing::settings::Folder::new("scopes-asking");
    let mut harness = kept_bench(&folder);
    harness.run();
    let sent = |harness: &Harness<'_, Bench>| scopes_sent(harness);
    assert_eq!(sent(&harness), [counted(true, false, false)]);
    // The waveform's counts serve the RGB parade too.
    for graph in ["Waveform", "RGB parade"] {
        harness
            .get_by_role_and_label(Role::RadioButton, graph)
            .click();
        harness.run();
    }
    assert_eq!(
        sent(&harness),
        [counted(true, false, false), counted(false, true, false)]
    );
    // Closed, the totals alone; open again, the graph shown.
    let graph = |harness: &Harness<'_, Bench>| {
        let parade = harness.query_by_role_and_label(Role::Image, "RGB parade");
        parade.is_some()
    };
    for open in [false, true] {
        harness
            .get_by_role_and_label(Role::Button, "Scopes")
            .click();
        harness.run();
        assert_eq!(graph(&harness), open);
    }
    assert_eq!(
        sent(&harness),
        [
            counted(true, false, false),
            counted(false, true, false),
            counted(false, false, false),
            counted(false, true, false)
        ]
    );
}

#[test]
fn the_vectorscope_is_counted_while_it_is_chosen_and_open_and_shown_on_the_next_run() {
    let folder = crate::testing::settings::Folder::new("scopes-vectorscope");
    let mut harness = kept_bench(&folder);
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Vectorscope")
        .click();
    harness.run();
    let sent = |harness: &Harness<'_, Bench>| scopes_sent(harness);
    let vectorscope = counted(false, false, true);
    assert_eq!(
        sent(&harness),
        [counted(true, false, false), vectorscope.clone()]
    );
    // Closed, the totals alone; open again, the vectorscope.
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::Button, "Scopes")
            .click();
        harness.run();
    }
    assert_eq!(
        sent(&harness)[2..],
        [counted(false, false, false), vectorscope.clone()]
    );
    // Kept in settings, the next run shows it and asks for it from the start.
    harness.state_mut().keeper.flush();
    drop(harness);
    let mut harness = kept_bench(&folder);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Vectorscope");
    assert_eq!(sent(&harness), [vectorscope]);
}

#[test]
fn a_reading_with_the_vectorscope_reaches_its_graph() {
    let folder = crate::testing::settings::Folder::new("scopes-vectorscope-reading");
    let mut harness = kept_bench(&folder);
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Vectorscope")
        .click();
    harness.run();
    // The vectorscope's counts, as a texture as tall as the graph.
    let drawn = |harness: &Harness<'_, Bench>| {
        harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Mesh(mesh)
                if mesh.texture_id != egui::TextureId::default()
                    && mesh.calc_bounds().height() > 100.0)
        })
    };
    // A reading without it, as one counted before it was chosen, measures nothing.
    let histogram = crate::testing::scopes::reading(true, false, false);
    harness.state_mut().mirror.scopes.receive(&histogram);
    harness.run();
    assert_eq!(graph_says(&harness, "Vectorscope"), "Nothing measured yet");
    assert!(!drawn(&harness));
    let reading = crate::testing::scopes::reading(false, false, true);
    harness.state_mut().mirror.scopes.receive(&reading);
    harness.run();
    assert_eq!(
        graph_says(&harness, "Vectorscope"),
        "Shadows clipped: 0.01%, highlights clipped: 5%"
    );
    assert!(drawn(&harness));
}
