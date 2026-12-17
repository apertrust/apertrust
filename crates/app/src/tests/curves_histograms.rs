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

//! Curves' histograms through the app's frame (decision 120; `docs/tools/curves.md`): one
//! reading at the tool's input, asked the same on every tab (decision 140), and drawn
//! behind the tab's curve once it comes, one grey on Luma, four on RGB, the channel's on
//! Red, Green and Blue, each on its curve's axis, on one scale on every tab, linear or
//! logarithmic as the Scopes' histogram is, with its peak.

use apertrust_engine::session::{ReadoutId, ReadoutReading};
use apertrust_plugin::{Histogram, ReadoutValue};
use apertrust_tools::processing::curves;
use apertrust_ui::components::Scale;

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

/// Curves' histogram.
fn histogram() -> ReadoutId {
    ReadoutId {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
    }
}

/// The channels of [`reading`] on each axis, linear first, then middle grey compensated.
const CHANNELS: u32 = curves::HISTOGRAM_CHANNELS as u32;

/// Bin `k`'s count in histogram `channel` of [`reading`]: each channel's counts apart, on
/// each axis, red's the tallest, four times luminance's, which reaches a quarter of it; and
/// linear red's last bin, its clipped highlights, far past them all.
fn count(channel: u32, k: u32) -> u32 {
    let (axis, channel_of_axis) = (channel / CHANNELS, channel % CHANNELS);
    let count = (10 + (k + 40 * channel_of_axis + 32 * axis) % 64) * (4 - channel_of_axis);
    if (channel, k) == (0, 255) {
        count + 100 * 73 * 4
    } else {
        count
    }
}

/// The count that reaches the plots' top in [`reading`], the Scopes' peak: the tallest bin
/// but the ends, red's.
const PEAK: f32 = 73.0 * 4.0;

/// A reading of Curves' eight histograms, four channels on each axis, each channel's counts
/// apart ([`count`]).
fn reading() -> Event {
    let bins = |channel: u32| (0..256).map(|k| count(channel, k)).collect();
    Event::Readout(ReadoutReading {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [0.5 / 256.0, 255.5 / 256.0],
            channels: (0..2 * CHANNELS).map(bins).collect(),
            pixels: 4000,
            percentiles: Vec::new(),
        })),
    })
}

/// The hue of each histogram the frame drawn last fills inside `curve`'s plot, in order:
/// one mesh in one colour each, its dominant channel, `'r'`, `'g'` or `'b'`, or `'k'` for
/// a grey.
fn histograms_drawn(harness: &Harness<'static, Bench>, curve: &str) -> Vec<char> {
    (bars(harness, curve).into_iter())
        .map(|(hue, _)| hue)
        .collect()
}

/// Each histogram the frame drawn last fills inside `curve`'s plot, in order, by its hue
/// ([`histograms_drawn`]), with its bars, one a bin, each as a rectangle from the plot's
/// top left.
fn bars(harness: &Harness<'static, Bench>, curve: &str) -> Vec<(char, Vec<egui::Rect>)> {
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
                let bar = |corners: &[egui::epaint::Vertex]| {
                    let rect =
                        egui::Rect::from_points(&corners.iter().map(|v| v.pos).collect::<Vec<_>>());
                    rect.translate(-plot.min.to_vec2())
                };
                Some((
                    hue(mesh.vertices[0].color),
                    mesh.vertices.chunks(4).map(bar).collect(),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The bars of the histogram of hue `hue` in `curve`'s plot.
fn bars_of(harness: &Harness<'static, Bench>, curve: &str, hue: char) -> Vec<egui::Rect> {
    let found = bars(harness, curve)
        .into_iter()
        .find(|(drawn, _)| *drawn == hue);
    found.map(|(_, bars)| bars).unwrap_or_default()
}

/// Curves' histogram is asked the same on every tab, and its one reading drawn on each: none
/// before it comes, luminance on Luma, luminance then the three channels on RGB, the
/// channel's on Red, Green and Blue.
#[test]
fn the_histogram_is_asked_once_and_drawn_on_every_tab() {
    let mut harness = curves_bench();
    assert_eq!(asked(&harness), [histogram()]);
    assert!(
        histograms_drawn(&harness, "Curves, Luma").is_empty(),
        "no reading yet"
    );
    harness.state().queue(reading());
    harness.run();
    harness.run();
    assert_eq!(histograms_drawn(&harness, "Curves, Luma"), ['k']);
    for (tab, hues) in [
        ("RGB", &['k', 'r', 'g', 'b'][..]),
        ("Red", &['r']),
        ("Green", &['g']),
        ("Blue", &['b']),
    ] {
        choose_tab(&mut harness, tab);
        assert_eq!(asked(&harness), [histogram()], "{tab}");
        let label = format!("Curves, {tab}");
        assert_eq!(histograms_drawn(&harness, &label), hues, "{tab}");
    }
}

/// With Curves' section closed, its histogram is not asked for.
#[test]
fn a_closed_section_asks_for_no_histogram() {
    let mut harness = curves_bench();
    assert_eq!(asked(&harness), [histogram()]);
    harness.state_mut().shell.set_section_open(CURVES, false);
    harness.run();
    harness.run();
    assert!(asked(&harness).is_empty());
}

/// A reading of none, as the session sends once Curves is off and no
/// instance runs, takes the histograms away.
#[test]
fn a_reading_of_none_draws_no_histogram() {
    let mut harness = curves_bench();
    harness.state().queue(reading());
    harness.run();
    harness.run();
    assert_eq!(histograms_drawn(&harness, "Curves, Luma"), ['k']);
    harness.state().queue(Event::Readout(ReadoutReading {
        tool: CURVES.to_owned(),
        readout: curves::HISTOGRAM.to_owned(),
        through: 2,
        value: None,
    }));
    harness.run();
    harness.run();
    assert!(histograms_drawn(&harness, "Curves, Luma").is_empty());
}

/// Luminance is drawn exactly in place from Luma to RGB, on one scale for every tab whose
/// peak is the tallest bin of all four channels: on Luma too, where red is not drawn,
/// luminance's tallest bar is a quarter of red's, which reaches the top.
#[test]
fn luminance_stays_in_place_from_luma_to_rgb() {
    let mut harness = curves_bench();
    harness.state().queue(reading());
    harness.run();
    harness.run();
    let luma = bars_of(&harness, "Curves, Luma", 'k');
    assert_eq!(luma.len(), 256);
    choose_tab(&mut harness, "RGB");
    assert_eq!(bars_of(&harness, "Curves, RGB", 'k'), luma);
    let tallest = |bars: &[egui::Rect]| bars.iter().map(egui::Rect::height).fold(0.0, f32::max);
    let red = tallest(&bars_of(&harness, "Curves, RGB", 'r'));
    assert!(
        (tallest(&luma) * 4.0 - red).abs() < 1e-3,
        "{} of {red}",
        tallest(&luma)
    );
}

/// The histograms follow the Scopes' scale at once: each bar `count / peak` of the plot on
/// the linear scale, `ln(1 + count) / ln(1 + peak)` on the logarithmic one, as the Scopes'
/// histogram draws its bins, its peak leaving out red's clipped end bin.
#[test]
fn the_histograms_follow_the_scopes_scale() {
    let mut harness = curves_bench();
    harness.state().queue(reading());
    harness.run();
    harness.run();
    choose_tab(&mut harness, "RGB");
    for scale in [Scale::Logarithmic, Scale::Linear] {
        harness.state_mut().shell.scopes.scale = scale;
        harness.run();
        // Red's tallest bin, the peak, reaches the top.
        let red = bars_of(&harness, "Curves, RGB", 'r');
        let top = red.iter().map(egui::Rect::height).fold(0.0, f32::max);
        let luminance = bars_of(&harness, "Curves, RGB", 'k');
        assert_eq!(luminance.len(), 256, "{scale:?}");
        for (k, bar) in (0..).zip(&luminance) {
            let share = scale.share(count(3, k) as f32, PEAK);
            assert!(
                (bar.height() - share * top).abs() < 1e-3,
                "{scale:?}, bin {k}: {} of {top}",
                bar.height()
            );
        }
    }
}

/// Each tab draws the histograms on its own curve's axis: with Red, Green and Blue's Middle
/// grey in the centre on and Luma's and RGB's off, Red's draws the compensated red, RGB's
/// the linear, each bar its count over the one peak.
#[test]
fn a_tab_draws_the_histograms_on_its_own_curve_s_axis() {
    let mut harness = revealed(CURVES, |values| {
        set_in(
            values,
            CURVES,
            curves::CHANNELS_MIDDLE_GREY,
            ControlValue::Bool(true),
        );
    });
    harness.state().queue(reading());
    harness.run();
    harness.run();
    for (tab, channel) in [("Red", CHANNELS), ("RGB", 0)] {
        choose_tab(&mut harness, tab);
        let label = format!("Curves, {tab}");
        let red = bars_of(&harness, &label, 'r');
        assert_eq!(red.len(), 256, "{tab}");
        let top = red.iter().map(egui::Rect::height).fold(0.0, f32::max);
        // The last bin, linear red's clipped one, is cut at the top.
        for (k, bar) in (0..255).zip(&red) {
            let share = Scale::Linear.share(count(channel, k) as f32, PEAK);
            assert!(
                (bar.height() - share * top).abs() < 1e-3,
                "{tab}, bin {k}: {} of {top}",
                bar.height()
            );
        }
    }
}
