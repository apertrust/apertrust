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

//! Levels' histogram through the app's frame (decision 120; `docs/tools/levels.md`, The
//! graph): one reading at the tool's input, asked the same on every tab (decision 140),
//! and drawn behind the tab's graph once it comes, the channel its levels act on,
//! luminance in grey on Luma, red, green or blue in its colour on its own tab, on one scale
//! for every tab, linear or logarithmic as the Scopes' histogram is, with its peak.

use apertrust_engine::session::{ReadoutId, ReadoutReading};
use apertrust_plugin::{Histogram, ReadoutValue};
use apertrust_tools::processing::levels;
use apertrust_ui::components::Scale;

use super::graph_histograms::{asked, bars, choose_tab, tool_bench};
use super::*;

const LEVELS: &str = "levels";

/// Where the graph labelled `label` sits, its histograms drawn inside it.
fn area(harness: &Harness<'static, Bench>, label: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::Group, label).rect()
}

/// Levels' histogram.
fn histogram() -> ReadoutId {
    ReadoutId {
        tool: LEVELS.to_owned(),
        readout: levels::HISTOGRAM.to_owned(),
    }
}

/// Bin `k`'s count in histogram `channel` of [`reading`], red 0 to luminance 3: each
/// channel's counts apart, red's the tallest, four times luminance's; and red's last bin,
/// its clipped highlights, far past them all.
fn count(channel: u32, k: u32) -> u32 {
    let count = (10 + (k + 40 * channel) % 64) * (4 - channel);
    if (channel, k) == (0, 255) {
        count + 100 * 73 * 4
    } else {
        count
    }
}

/// The count that reaches the graph's top in [`reading`], the Scopes' peak: the tallest bin
/// but the ends, red's.
const PEAK: f32 = 73.0 * 4.0;

/// A reading of Levels' four histograms, or none, through the frame `through`.
fn reading(through: u64, counted: bool) -> Event {
    let bins = |channel: u32| (0..256).map(|k| count(channel, k)).collect();
    Event::Readout(ReadoutReading {
        tool: LEVELS.to_owned(),
        readout: levels::HISTOGRAM.to_owned(),
        through,
        value: counted.then(|| {
            ReadoutValue::Histogram(Histogram {
                range: [0.0, 1.0],
                channels: (0..4).map(bins).collect(),
                pixels: 4000,
                percentiles: Vec::new(),
            })
        }),
        too_large: false,
    })
}

/// The hues of the histograms drawn in the graph labelled `graph`, in order.
fn hues(harness: &Harness<'static, Bench>, graph: &str) -> Vec<char> {
    (bars(harness, area(harness, graph)).into_iter())
        .map(|(hue, _)| hue)
        .collect()
}

/// The bars' heights of the one histogram drawn in the graph labelled `graph`.
fn heights(harness: &Harness<'static, Bench>, graph: &str) -> Vec<f32> {
    let drawn = bars(harness, area(harness, graph));
    let [(_, bars)] = &drawn[..] else {
        panic!("{:?}", hues(harness, graph));
    };
    bars.iter().map(egui::Rect::height).collect()
}

/// Levels' histogram is asked the same on every tab, and its one reading drawn on each:
/// none before it comes, luminance on Luma, the channel's on Red, Green and Blue.
#[test]
fn the_histogram_is_asked_once_and_drawn_on_every_tab() {
    let mut harness = tool_bench(LEVELS);
    assert_eq!(asked(&harness, LEVELS), [histogram()]);
    assert!(hues(&harness, "Levels, Luma").is_empty(), "no reading yet");
    harness.state().queue(reading(1, true));
    harness.run();
    harness.run();
    assert_eq!(hues(&harness, "Levels, Luma"), ['k']);
    for (tab, hue) in [("Red", 'r'), ("Green", 'g'), ("Blue", 'b')] {
        choose_tab(&mut harness, tab);
        assert_eq!(asked(&harness, LEVELS), [histogram()], "{tab}");
        let label = format!("Levels, {tab}");
        assert_eq!(hues(&harness, &label), [hue], "{tab}");
    }
}

/// A reading of none, as the session sends once Levels is off, takes the histogram away.
#[test]
fn a_reading_of_none_draws_no_histogram() {
    let mut harness = tool_bench(LEVELS);
    harness.state().queue(reading(1, true));
    harness.run();
    harness.run();
    assert_eq!(hues(&harness, "Levels, Luma"), ['k']);
    harness.state().queue(reading(2, false));
    harness.run();
    harness.run();
    assert!(hues(&harness, "Levels, Luma").is_empty());
}

/// Every tab draws on one scale, its peak the tallest bin of all four channels but the
/// ends, the Scopes' rule, linear or logarithmic as the Scopes' histogram is: on Red the
/// peak reaches the top and red's clipped last bin is cut there; on Luma, where red is not
/// drawn, each of luminance's bars is its count over that same peak.
#[test]
fn every_tab_draws_on_one_scale_the_scopes() {
    let mut harness = tool_bench(LEVELS);
    harness.state().queue(reading(1, true));
    harness.run();
    harness.run();
    for scale in [Scale::Linear, Scale::Logarithmic] {
        harness.state_mut().shell.scopes.scale = scale;
        choose_tab(&mut harness, "Red");
        let red = heights(&harness, "Levels, Red");
        let top = red.iter().copied().fold(0.0, f32::max);
        assert!(top > 50.0, "{scale:?}: {top}");
        choose_tab(&mut harness, "Luma");
        let luminance = heights(&harness, "Levels, Luma");
        assert_eq!(luminance.len(), 256, "{scale:?}");
        for (k, height) in (0..).zip(luminance) {
            let share = scale.share(count(3, k) as f32, PEAK);
            assert!(
                (height - share * top).abs() < 1e-3,
                "{scale:?}, bin {k}: {height} of {top}"
            );
        }
    }
}

/// The last bin, what reaches 1, red's clipped highlights here, is as wide as the others and
/// ends at the graph's right edge, as Curves draws its own.
#[test]
fn the_last_bin_is_drawn_at_the_right_edge() {
    let mut harness = tool_bench(LEVELS);
    harness.state().queue(reading(1, true));
    harness.run();
    harness.run();
    choose_tab(&mut harness, "Red");
    let area = area(&harness, "Levels, Red");
    let drawn = bars(&harness, area);
    let [(_, bars)] = &drawn[..] else {
        panic!("{:?}", hues(&harness, "Levels, Red"));
    };
    assert_eq!(bars.len(), 256);
    let (first, last) = (bars[0], bars[255]);
    assert!(
        (last.width() - first.width()).abs() < 0.1,
        "{first:?}, {last:?}"
    );
    assert!(
        (last.right() - area.width()).abs() < 1.0,
        "{last:?} of {area:?}"
    );
}
