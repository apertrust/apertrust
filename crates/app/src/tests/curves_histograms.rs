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

//! Curves' histograms through the app's frame (decision 120; `docs/tools/curves.md`):
//! asked with the tab shown as their channel, so the session reads each tab at its
//! instance (decision 140), and drawn behind the tab's curve once its reading comes, one
//! grey on Luma, four on RGB, the channel's on Red, Green and Blue.

use apertrust_engine::session::{ReadoutId, ReadoutReading};
use apertrust_plugin::{Histogram, ReadoutValue};
use apertrust_tools::processing::curves;

use super::*;

const CURVES: &str = "curves";

/// The bench with the photo open and live and Curves shown, on Luma.
fn curves_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let values = photo_values(0.0, harness.state().record.count());
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(CURVES, &ctx);
    harness.run();
    harness.run();
    harness
}

fn choose_tab(harness: &mut Harness<'static, Bench>, tab: &str) {
    harness.get_by_role_and_label(Role::Tab, tab).click();
    harness.run();
    harness.run();
}

/// Curves' readouts the app asked the session to count last.
fn asked(harness: &Harness<'static, Bench>) -> Vec<ReadoutId> {
    let sent = harness.state().record.sent();
    let last = (sent.into_iter().rev()).find_map(|command| match command {
        Command::Readouts(asked) => Some(asked),
        _ => None,
    });
    let asked = last.expect("the readouts asked");
    asked.into_iter().filter(|id| id.tool == CURVES).collect()
}

/// Curves' histogram asked on the tab `tab`.
fn on(tab: &str) -> ReadoutId {
    ReadoutId {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        channel: Some(tab.to_owned()),
    }
}

/// A reading of Curves' four histograms on the tab `tab`, each channel's counts apart.
fn reading(tab: &str) -> Event {
    let bins = |channel: u32| (0..256).map(|k| 10 + (k + 40 * channel) % 64).collect();
    Event::Readout(ReadoutReading {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        channel: Some(tab.to_owned()),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [0.5 / 256.0, 255.5 / 256.0],
            channels: (0..4).map(bins).collect(),
            pixels: 4000,
            percentiles: Vec::new(),
        })),
    })
}

/// The hue of each histogram the frame drawn last fills inside `curve`'s plot, in order:
/// one mesh in one colour each, its dominant channel, `'r'`, `'g'` or `'b'`, or `'k'` for
/// a grey.
fn histograms_drawn(harness: &Harness<'static, Bench>, curve: &str) -> Vec<char> {
    let plot = harness.get_by_role_and_label(Role::ListBox, curve).rect();
    let hue = |c: egui::Color32| {
        let [r, g, b, _] = c.to_array();
        if r.abs_diff(g) <= 2 && g.abs_diff(b) <= 2 {
            'k'
        } else if r > g && r > b {
            'r'
        } else if g > b {
            'g'
        } else {
            'b'
        }
    };
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh)
                if !mesh.vertices.is_empty()
                    && plot.expand(0.5).contains_rect(mesh.calc_bounds())
                    && (mesh.vertices.iter()).all(|v| v.color == mesh.vertices[0].color) =>
            {
                Some(hue(mesh.vertices[0].color))
            }
            _ => None,
        })
        .collect()
}

/// Each tab shown asks for Curves' histogram with that tab as its channel, and draws the
/// histograms of its own reading alone: none before it comes, Luma's reading never on RGB.
#[test]
fn the_histograms_are_asked_and_drawn_on_the_tab_shown() {
    let mut harness = curves_bench();
    assert_eq!(asked(&harness), [on("luma")]);
    assert!(
        histograms_drawn(&harness, "Curves, Luma").is_empty(),
        "no reading yet"
    );
    harness.state().queue(reading("luma"));
    harness.run();
    harness.run();
    assert_eq!(histograms_drawn(&harness, "Curves, Luma"), ['k']);

    choose_tab(&mut harness, "RGB");
    assert_eq!(asked(&harness), [on("rgb")]);
    assert!(
        histograms_drawn(&harness, "Curves, RGB").is_empty(),
        "Luma's reading"
    );
    harness.state().queue(reading("rgb"));
    harness.run();
    harness.run();
    // Luminance first, then red, green and blue over it.
    assert_eq!(
        histograms_drawn(&harness, "Curves, RGB"),
        ['k', 'r', 'g', 'b']
    );

    for (tab, curve, hue) in [
        ("Red", "red", 'r'),
        ("Green", "green", 'g'),
        ("Blue", "blue", 'b'),
    ] {
        choose_tab(&mut harness, tab);
        assert_eq!(asked(&harness), [on(curve)], "{tab}");
        harness.state().queue(reading(curve));
        harness.run();
        harness.run();
        let label = format!("Curves, {tab}");
        assert_eq!(histograms_drawn(&harness, &label), [hue], "{tab}");
    }
}

/// With Curves' section closed, its histogram is not asked for.
#[test]
fn a_closed_section_asks_for_no_histogram() {
    let mut harness = curves_bench();
    assert_eq!(asked(&harness), [on("luma")]);
    harness.state_mut().shell.set_section_open(CURVES, false);
    harness.run();
    harness.run();
    assert!(asked(&harness).is_empty());
}

/// A reading of none for the tab drawn, as the session sends once Curves is off and no
/// instance runs, takes the histograms away.
#[test]
fn a_reading_of_none_draws_no_histogram() {
    let mut harness = curves_bench();
    harness.state().queue(reading("luma"));
    harness.run();
    harness.run();
    assert_eq!(histograms_drawn(&harness, "Curves, Luma"), ['k']);
    harness.state().queue(Event::Readout(ReadoutReading {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        channel: Some("luma".to_owned()),
        through: 2,
        value: None,
    }));
    harness.run();
    harness.run();
    assert!(histograms_drawn(&harness, "Curves, Luma").is_empty());
}
