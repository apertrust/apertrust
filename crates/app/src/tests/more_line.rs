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

//! More and Less in the Tools panel (decision 152, `docs/gui.md`, Main controls first),
//! through the app's frame: the line at a tool's foot, ⋯'s Show All Controls, the open
//! state kept, the changed count, the tabs behind More, the Tone Equalizer's warning and
//! a workspace that shows every control.

use super::*;

use apertrust_engine::session::ReadoutReading;
use apertrust_plugin::{Histogram, Percentile, ReadoutValue};
use apertrust_tools::processing::tone_equalizer;
use apertrust_ui::components::TwoViewsOpenIn;

const VIGNETTING: &str = "vignetting";
const DYNAMIC_RANGE: &str = "dynamic_range";
const TONE_EQUALIZER: &str = "tone_equalizer";

/// `tool` shown in the Essentials workspace, which shows main controls first, with the
/// photo open and live, its values as `edit` leaves them.
fn essentials_bench(tool: &'static str, edit: impl FnOnce(&mut Values)) -> Harness<'static, Bench> {
    essentials_with(tool, edit, &Settings::default())
}

/// [`essentials_bench`] with the shell as `settings` leave it, in a window tall enough to
/// lay out a whole page.
fn essentials_with(
    tool: &'static str,
    edit: impl FnOnce(&mut Values),
    settings: &Settings,
) -> Harness<'static, Bench> {
    let mut harness = bench_in(
        OperatingSystem::Nix,
        settings,
        egui::vec2(1200.0, 2400.0),
        1.0,
    );
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    edit(&mut values);
    harness.state().queue(Event::Values(values));
    harness.run();
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    assert!(workspace.main_controls_first());
    harness.state_mut().shell.open_workspace(workspace);
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(tool, &ctx);
    harness.run();
    harness
}

/// Whether a slider named `name` is drawn.
fn slider(harness: &Harness<'_, Bench>, name: &str) -> bool {
    harness
        .query_all_by_role_and_label(Role::Slider, name)
        .next()
        .is_some()
}

/// The name of the More line's button, which is "More, n hidden" or "Less" to screen
/// readers, or none where the tool has no line.
fn line(harness: &Harness<'_, Bench>) -> Option<String> {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|name| name.starts_with("More, ") || name == "Less")
}

fn press_line(harness: &mut Harness<'_, Bench>) {
    let name = line(harness).expect("the More line");
    harness.get_by_role_and_label(Role::Button, &name).click();
    harness.run();
}

/// Vignetting's Saturation is behind More: the line says how many lines are behind it, the
/// press opens it, the rows show in place and the line says Less, which closes it again.
#[test]
fn more_opens_the_hidden_rows_and_less_closes_them() {
    let mut harness = essentials_bench(VIGNETTING, |_| {});
    assert!(slider(&harness, "Brightness"));
    assert!(!slider(&harness, "Saturation"));
    assert_eq!(line(&harness).as_deref(), Some("More, 6 hidden"));
    press_line(&mut harness);
    assert!(slider(&harness, "Saturation"));
    assert_eq!(line(&harness).as_deref(), Some("Less"));
    press_line(&mut harness);
    assert!(!slider(&harness, "Saturation"));
    assert_eq!(line(&harness).as_deref(), Some("More, 6 hidden"));
}

/// The line is the last stop of the tool's page: after its last row, never before it.
#[test]
fn the_line_comes_after_the_last_row() {
    let harness = essentials_bench(VIGNETTING, |_| {});
    let last = harness
        .get_by_role_and_label(Role::Slider, "Brightness")
        .rect();
    let name = line(&harness).unwrap();
    let more = harness.get_by_role_and_label(Role::Button, &name).rect();
    assert!(more.top() >= last.bottom(), "{more:?} {last:?}");
}

/// Hidden rows off their defaults are counted after More, edit values only: Saturation
/// changed makes "· 1 changed", and the line's name says so; a value back at its default no
/// longer counts.
#[test]
fn a_changed_hidden_row_is_counted_after_more() {
    let harness = essentials_bench(VIGNETTING, |values| {
        set_in(values, VIGNETTING, "saturation", ControlValue::Number(0.5));
    });
    assert_eq!(line(&harness).as_deref(), Some("More, 6 hidden, 1 changed"));
    let harness = essentials_bench(VIGNETTING, |_| {});
    assert_eq!(line(&harness).as_deref(), Some("More, 6 hidden"));
}

/// While More is open the changed count goes: Less says no count, the rows are drawn.
#[test]
fn the_changed_count_goes_while_more_is_open() {
    let mut harness = essentials_bench(VIGNETTING, |values| {
        set_in(values, VIGNETTING, "saturation", ControlValue::Number(0.5));
    });
    press_line(&mut harness);
    assert_eq!(line(&harness).as_deref(), Some("Less"));
    assert!(slider(&harness, "Saturation"));
}

/// ⋯'s Show All Controls is the line's state: unchecked while closed, working on a closed
/// tool, then checked with the line saying Less; chosen again it closes.
#[test]
fn show_all_controls_is_the_lines_state() {
    let mut harness = essentials_bench(VIGNETTING, |_| {});
    let choose = |harness: &mut Harness<'_, Bench>| {
        harness
            .get_by_role_and_label(Role::Button, "Vignetting options")
            .click();
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Show All Controls");
        let checked = item.accesskit_node().toggled();
        item.click();
        harness.run();
        checked
    };
    // The tool's section closed: the item still works.
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .shell
        .set_section_open(VIGNETTING, false);
    harness.run();
    drop(ctx);
    assert_eq!(choose(&mut harness), Some(egui::accesskit::Toggled::False));
    harness.state_mut().shell.set_section_open(VIGNETTING, true);
    harness.run();
    assert_eq!(line(&harness).as_deref(), Some("Less"));
    assert!(slider(&harness, "Saturation"));
    assert_eq!(choose(&mut harness), Some(egui::accesskit::Toggled::True));
    assert_eq!(line(&harness).as_deref(), Some("More, 6 hidden"));
    assert!(!slider(&harness, "Saturation"));
}

/// More is open per tool and for every workspace: opened in Essentials it is open in
/// Complete's page too, and in another tool it is not.
#[test]
fn the_open_state_is_kept_across_workspaces_and_per_tool() {
    let mut harness = essentials_bench(VIGNETTING, |_| {});
    press_line(&mut harness);
    assert!(
        harness
            .state()
            .shell
            .group_open(VIGNETTING, crate::more::OPEN)
    );
    assert!(!harness.state().shell.group_open("grain", crate::more::OPEN));
    // Another workspace with main controls first keeps it open.
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    harness.state_mut().shell.open_workspace(workspace);
    harness.run();
    assert_eq!(line(&harness).as_deref(), Some("Less"));
    // Complete shows every control and never says More; its open state is not lost.
    harness
        .state_mut()
        .shell
        .open_workspace(workspaces::Workspace::builtin_complete());
    harness.run();
    assert_eq!(line(&harness), None);
    assert!(
        harness
            .state()
            .shell
            .group_open(VIGNETTING, crate::more::OPEN)
    );
}

/// A workspace that shows every control draws a tool as it always has: no line, no Show
/// All Controls, every row, which is what a workspace with Main controls first off must
/// leave unchanged.
#[test]
fn a_workspace_showing_every_control_has_no_more() {
    let mut harness = revealed(VIGNETTING, |_| {});
    harness
        .state_mut()
        .shell
        .open_workspace(workspaces::Workspace::builtin_complete());
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(VIGNETTING, &ctx);
    harness.run();
    assert!(slider(&harness, "Saturation"));
    assert_eq!(line(&harness), None);
    harness
        .get_by_role_and_label(Role::Button, "Vignetting options")
        .click();
    harness.run();
    // The menu is open, with its other items, and has no Show All Controls.
    assert!(harness.query_all_by_role(Role::MenuItem).next().is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItemCheckBox, "Show All Controls")
            .is_none()
    );
}

/// AgX's Colours tab is behind More while it is closed, so Dynamic Range draws its Tones
/// alone, with no tab strip; open, both tabs are drawn and the choice made on Colours is
/// kept through Less, which draws Tones meanwhile.
#[test]
fn a_tab_behind_more_is_drawn_only_while_more_is_open() {
    let mut harness = essentials_bench(DYNAMIC_RANGE, |_| {});
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Colours")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Tones")
            .is_none()
    );
    press_line(&mut harness);
    harness.get_by_role_and_label(Role::Tab, "Tones");
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    assert!(slider(&harness, "Red fade"));
    // Less: Tones drawn, no strip; the choice is kept, so More shows Colours again.
    press_line(&mut harness);
    assert!(!slider(&harness, "Red fade"));
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Colours")
            .is_none()
    );
    press_line(&mut harness);
    assert!(slider(&harness, "Red fade"));
}

/// The mask histogram of the Tone Equalizer as the session reads it, its shadows
/// overflowing the bands.
fn overflowing() -> Event {
    Event::Readout(ReadoutReading {
        tool: TONE_EQUALIZER.to_owned(),
        readout: tone_equalizer::MASK_HISTOGRAM.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [-12.0, 0.0],
            channels: vec![vec![1; 256]],
            pixels: 256,
            percentiles: [(0.05, -10.0), (0.95, -3.0)]
                .map(|(share, value)| Percentile { share, value })
                .to_vec(),
        })),
        too_large: false,
    })
}

/// The Tone Equalizer's warning names where Fit zones is: More › Zones while the Zones group
/// is behind More, Zones once More is open.
#[test]
fn the_equalizer_warning_points_to_more_while_zones_is_hidden() {
    let settings = Settings {
        two_views_open_in: TwoViewsOpenIn::Graphs,
        ..Settings::default()
    };
    let mut harness = essentials_with(TONE_EQUALIZER, |_| {}, &settings);
    harness.state().queue(overflowing());
    harness.run();
    harness.run();
    let said = |harness: &Harness<'_, Bench>| {
        let graph = harness.get_by_role_and_label(Role::Group, "Tone Equalizer, curve");
        graph.accesskit_node().description().unwrap_or_default()
    };
    assert!(
        said(&harness).contains("in More › Zones"),
        "{}",
        said(&harness)
    );
    press_line(&mut harness);
    assert!(said(&harness).contains("in Zones"), "{}", said(&harness));
    assert!(!said(&harness).contains("More ›"), "{}", said(&harness));
}

/// Vignetting's page with More closed, open, and closed over a changed row hidden, at the
/// Tools panel's width, in the dark and light themes and the pseudo-locale, whose longer
/// words show what the line leaves.
#[test]
fn the_more_line_in_a_tool_closed_open_and_over_changed_rows() {
    let mut results = egui_kittest::SnapshotResults::new();
    let cases = [
        (Builtin::Dark, None, "dark"),
        (Builtin::Light, None, "light"),
        (Builtin::Dark, Some(Locale::Pseudo), "pseudo"),
    ];
    for (which, locale, theme) in cases {
        for (state, changed, open) in [
            ("closed", false, false),
            ("open", false, true),
            ("changed", true, false),
        ] {
            let folder = crate::testing::settings::Folder::new("more-line-snapshot");
            let size = egui::vec2(320.0, if open { 620.0 } else { 300.0 });
            let mut harness = tools_panel_localised(&folder, size, which, locale);
            // The panel alone is drawn, so the mirror takes the events as the app would.
            harness
                .state_mut()
                .mirror
                .apply(Event::Opened(photo_at(OPEN_PHOTO)));
            let mut values = photo_values(0.0, 1);
            if changed {
                set_in(
                    &mut values,
                    VIGNETTING,
                    "saturation",
                    ControlValue::Number(0.5),
                );
            }
            harness.state_mut().mirror.apply(Event::Values(values));
            let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
            let shell = &mut harness.state_mut().shell;
            shell.open_workspace(workspace);
            shell.set_group_open(VIGNETTING, crate::more::OPEN, open);
            let effects = shell.workspace.shown.position("effects").unwrap();
            shell.choose_tab(effects);
            for tool in apertrust_tools::TOOLS {
                let id = tool.definition().tool.id;
                shell.set_section_open(id, id == VIGNETTING);
            }
            shell.set_section_open(scopes::ID, false);
            harness.run();
            harness.run();
            let said = (harness.query_all_by_role(Role::Button))
                .filter_map(|node| node.accesskit_node().label())
                .find(|name| name.starts_with("More, ") || name == "Less");
            let expected = match (open, changed) {
                (true, _) => "Less",
                (false, true) => "More, 6 hidden, 1 changed",
                (false, false) => "More, 6 hidden",
            };
            if locale.is_none() {
                assert_eq!(said.as_deref(), Some(expected), "{state}");
            }
            harness.snapshot(format!("more-line-{state}-{theme}"));
            results.extend(harness.take_snapshot_results());
        }
    }
}

/// While Less draws Tones in place of the Colours tab chosen behind More, the readouts asked
/// for are Tones' own, as before Colours was chosen, so its strip keeps its histogram.
#[test]
fn the_tab_less_draws_asks_for_its_readouts() {
    let mut harness = essentials_bench(DYNAMIC_RANGE, |_| {});
    let tones = super::graph_histograms::asked(&harness, DYNAMIC_RANGE);
    assert!(!tones.is_empty());
    press_line(&mut harness);
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    harness.run();
    assert_ne!(
        super::graph_histograms::asked(&harness, DYNAMIC_RANGE),
        tones
    );
    press_line(&mut harness);
    harness.run();
    assert_eq!(
        super::graph_histograms::asked(&harness, DYNAMIC_RANGE),
        tones
    );
}
