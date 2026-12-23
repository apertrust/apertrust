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
    // Every graph can be chosen, and each clipping overlay turned on.
    let vectorscope = harness.get_by_role_and_label(Role::RadioButton, "Vectorscope");
    assert!(!vectorscope.accesskit_node().is_disabled());
    for name in ["Show shadow clipping", "Show highlight clipping"] {
        let control = harness.get_by_label(name).accesskit_node();
        assert!(!control.is_disabled(), "{name}");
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

/// How many bands in the clipping colours the scopes' graph draws, shadows' and
/// highlights', each a filled rectangle inside the graph.
fn marks(harness: &Harness<'_, Bench>, name: &str) -> (usize, usize) {
    let colors = &apertrust_ui::theme(&harness.ctx).colors;
    let frame = harness.get_by_role_and_label(Role::Image, name).rect();
    let count = |colour: egui::Color32| {
        let bands = harness.output().shapes.iter().filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(rect)
                if rect.fill == colour && frame.contains_rect(rect.rect))
        });
        bands.count()
    };
    (count(colors.clip_shadows), count(colors.clip_highlights))
}

/// ⋯'s Show Clipping Marks is checked at first, with the graph's marks drawn; chosen it
/// hides them and keeps `scopes.clipping_marks = false` for the next run; chosen again it
/// brings them back. What the graph says to screen readers and the photo's overlays stay
/// as they were.
#[test]
fn show_clipping_marks_hides_and_shows_the_graph_s_marks_and_is_kept() {
    let folder = crate::testing::settings::Folder::new("scopes-clipping-marks");
    let said = "Shadows clipped: 0.01%, highlights clipped: 5%";
    let ready = |folder: &crate::testing::settings::Folder| {
        let mut harness = kept_bench(folder);
        harness.run();
        let reading = crate::testing::scopes::reading(true, false, false);
        harness.state_mut().mirror.scopes.receive(&reading);
        harness.run();
        harness
    };
    let choose = |harness: &mut Harness<'_, Bench>| {
        harness
            .get_by_role_and_label(Role::Button, "Scopes options")
            .click();
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Show Clipping Marks");
        let checked = item.accesskit_node().toggled();
        item.click();
        harness.run();
        checked
    };
    let mut harness = ready(&folder);
    assert!(harness.state().shell.scopes.clipping_marks);
    assert_eq!(marks(&harness, "Histogram"), (1, 1));
    // Chosen: unchecked from then on, the marks gone, the rest as it was.
    assert_eq!(choose(&mut harness), Some(egui::accesskit::Toggled::True));
    assert!(!harness.state().shell.scopes.clipping_marks);
    assert_eq!(marks(&harness, "Histogram"), (0, 0));
    assert_eq!(graph_says(&harness, "Histogram"), said);
    let view = harness.state().shell.scopes;
    assert!(!view.shadow_clipping && !view.highlight_clipping && !view.gamut_clipping);
    harness.state_mut().keeper.flush();
    let text = folder.text();
    let scopes = text.split("[scopes]").nth(1).expect("[scopes]");
    assert!(scopes.contains("clipping_marks = false"), "{text}");
    // The next run starts with them hidden, the item unchecked; chosen, they are back.
    drop(harness);
    let mut harness = ready(&folder);
    assert_eq!(marks(&harness, "Histogram"), (0, 0));
    assert_eq!(choose(&mut harness), Some(egui::accesskit::Toggled::False));
    assert!(harness.state().shell.scopes.clipping_marks);
    assert_eq!(marks(&harness, "Histogram"), (1, 1));
    assert_eq!(graph_says(&harness, "Histogram"), said);
}

/// The pixels of `harness`'s frame, drawn, within an 8-bit step of `colour`.
fn painted(harness: &mut Harness<'_, Bench>, colour: egui::Color32) -> usize {
    let drawn = harness.render().expect("drawn");
    let (pixels, _) = drawn.as_raw().as_chunks::<4>();
    let near = |pixel: &[u8; 4]| {
        let wanted = [colour.r(), colour.g(), colour.b()];
        pixel[..3]
            .iter()
            .zip(wanted)
            .all(|(a, b)| a.abs_diff(b) <= 1)
    };
    pixels.iter().filter(|pixel| near(pixel)).count()
}

/// The Scopes' corner toggles turn each clipping overlay on the live photo on and off,
/// marking what clips in the theme's colours: highlights on the photo's left half, shadows
/// on its right.
#[test]
fn the_clipping_toggles_mark_what_clips_on_the_photo() {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized([3000, 2000]);
    let pixel = |x: u32, _| {
        let v = if x < 150 { 1.2 } else { -0.1 };
        [v, v, v, 1.0]
    };
    harness.state().frame_drawn([3000, 2000], pixel);
    harness.run();
    let colors = &apertrust_ui::theme(&harness.ctx).colors;
    let (highlights, shadows) = (colors.clip_highlights, colors.clip_shadows);
    // Fewer than the photo's half, the rest of the window in those colours.
    let marks = |harness: &mut Harness<'_, Bench>| {
        (painted(harness, highlights), painted(harness, shadows))
    };
    let unmarked = marks(&mut harness);
    // A half of the photo is well over a few thousand pixels.
    let half = 5_000;
    let toggle = |harness: &mut Harness<'_, Bench>, name: &str| {
        harness.get_by_label(name).click();
        harness.run();
    };
    toggle(&mut harness, "Show highlight clipping");
    let (h, s) = marks(&mut harness);
    assert!(
        h > unmarked.0 + half && s == unmarked.1,
        "{unmarked:?} then {h}, {s}"
    );
    toggle(&mut harness, "Show shadow clipping");
    let (h, s) = marks(&mut harness);
    assert!(
        h > unmarked.0 + half && s > unmarked.1 + half,
        "{unmarked:?} then {h}, {s}"
    );
    toggle(&mut harness, "Show highlight clipping");
    let (h, s) = marks(&mut harness);
    assert!(
        h == unmarked.0 && s > unmarked.1 + half,
        "{unmarked:?} then {h}, {s}"
    );
    toggle(&mut harness, "Show shadow clipping");
    assert_eq!(marks(&mut harness), unmarked);
}

/// While a tool's view is on, the clipping overlay marks nothing on its frame, which is not
/// the edit's, the toggles kept on; once it ends, the marks come back.
#[test]
fn the_clipping_overlay_marks_nothing_while_a_view_shows() {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized([3000, 2000]);
    let pixel = |x: u32, _| {
        let v = if x < 150 { 1.2 } else { -0.1 };
        [v, v, v, 1.0]
    };
    harness.state().frame_drawn([3000, 2000], pixel);
    harness.run();
    let colors = &apertrust_ui::theme(&harness.ctx).colors;
    let (highlights, shadows) = (colors.clip_highlights, colors.clip_shadows);
    let marks = |harness: &mut Harness<'_, Bench>| {
        (painted(harness, highlights), painted(harness, shadows))
    };
    let unmarked = marks(&mut harness);
    for name in ["Show highlight clipping", "Show shadow clipping"] {
        harness.get_by_label(name).click();
        harness.run();
    }
    let marked = marks(&mut harness);
    assert!(
        marked.0 > unmarked.0 + 5_000 && marked.1 > unmarked.1 + 5_000,
        "{unmarked:?} then {marked:?}"
    );
    // The session reports the Tone Equalizer's zones on, then off.
    let report = |harness: &mut Harness<'_, Bench>, view| {
        let mut values = photo_values(0.0, harness.state().record.count());
        values.extent = [3000, 2000];
        let at = values.tools.iter().position(|t| t.tool == "tone_equalizer");
        values.tools[at.expect("the Tone Equalizer among the tools")].view = view;
        harness.state().queue(Event::Values(values));
        harness.run();
    };
    report(&mut harness, Some("zones"));
    assert_eq!(marks(&mut harness), unmarked);
    let view = harness.state().shell.scopes;
    assert!(view.highlight_clipping && view.shadow_clipping);
    report(&mut harness, None);
    assert_eq!(marks(&mut harness), marked);
}
