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

//! Colour balance's colour wheels (`Widget::ColourWheels`, decision 138): the row drawn
//! from the values shown, a change pending included, each wheel's chroma and luminance
//! placed over its slider's span and painted as its slider's track; a drag sent as
//! `SetControl` gestures whose release is one history step; a double-click's reset of a
//! wheel's three controls, one history step too; and the wheel selected, the
//! app's view state for the run ([`super::Panels::wheel`]), whose plain group the page
//! shows under the wheels.

use apertrust_color::colour_balance::{TRACK_STOPS, chroma_track};
use apertrust_engine::session::ControlValue;
use apertrust_tools::{Group, GroupKind, ProcessingDefinition, Row, Slider, Widget, messages};
use apertrust_ui::components::{
    ColourWheel, ColourWheels, ColourWheelsAction, SecondView, control_span_id, keep_span,
    kept_span, rest_span, widened_span,
};
use apertrust_ui::i18n::Args;
use eframe::egui;

use crate::mirror::pending::control;

use super::curves::{Band, one_step};
use super::processing::Page;
use super::{Change, track, widen};

/// The wheel selected at first, as the board draws it: Shadows.
pub(super) const FIRST: usize = 1;

/// How many pieces of hue the ring's colours are given at.
const RING_HUES: usize = 36;

/// The controls of wheel `wheel` among the colour wheels' `controls`: its Luminance, Hue and
/// Chroma, none past the last wheel.
pub(super) fn selected(controls: &'static [&'static str], wheel: usize) -> &'static [&'static str] {
    controls.chunks(3).nth(wheel).unwrap_or(&[])
}

/// Takes the spans back to the soft range for each control a wheel's reset asked for in the
/// last frame ([`ColourWheelsAction::Reset`]'s arm of [`row`]). Run at the start of every
/// frame the tool is drawn, before any of its rows, whichever view and tab are shown: a
/// reset left to the wheel's own drawing would wait for the wheels to draw again.
pub(super) fn settle_resets(ui: &egui::Ui, definition: &ProcessingDefinition) {
    let wheels = (definition.tool.tabs.iter())
        .flat_map(|tab| tab.rows)
        .filter_map(|row| match row {
            Row::Custom {
                widget: Widget::ColourWheels,
                controls,
            } => Some(*controls),
            _ => None,
        });
    for control in wheels.flatten() {
        let id = control_span_id(definition.tool.id, control);
        if ui
            .data_mut(|d| d.remove_temp::<bool>(id.with("reset")))
            .is_some()
        {
            keep_span(ui, id, (0.0, 0.0), (0.0, 0.0), true);
        }
    }
}

/// The second view the tool's Show as switch shows: the colour wheels where a tab it lists
/// holds them, else a graph.
pub(super) fn second_view(definition: &ProcessingDefinition) -> SecondView {
    let wheels = (definition.tool.tabs.iter())
        .filter(|tab| tab.id.is_some_and(|id| definition.shows_as(id)))
        .flat_map(|tab| tab.rows)
        .any(|row| {
            matches!(
                row,
                Row::Custom {
                    widget: Widget::ColourWheels,
                    ..
                }
            )
        });
    if wheels {
        SecondView::Wheels
    } else {
        SecondView::Graph
    }
}

/// One wheel as the mirror shows it: its three controls, each with its own row's rounding,
/// and the span and track of its Luminance's and Chroma's rows.
struct Shown {
    luminance: Band,
    hue: Band,
    chroma: Band,
    luminance_row: &'static Slider,
    chroma_row: &'static Slider,
    /// What each row's track spans: its soft range widened to the value, as its slider
    /// widens it, so a value past the soft range lies on the wheel and a drag keeps it.
    luminance_span: (f32, f32),
    chroma_span: (f32, f32),
}

/// The span a row's track shows, by the slider's own rule ([`kept_span`] and
/// [`widened_span`]): the soft range at rest, widened to each value shown since the control
/// was last reset, never beyond the range. Kept while it is widened under the control's own
/// id ([`control_span_id`]), the one its slider row keeps, so a drag back inside the soft
/// range holds the span it started on and the wheel and the slider show one value at one
/// place, a reset of either taking both back.
fn span(ui: &egui::Ui, id: egui::Id, band: &Band, slider: &Slider) -> (f32, f32) {
    let range = (widen(band.min), widen(band.max));
    let soft = (slider.soft).map(|(low, high)| widen(low)..=widen(high));
    let rest = rest_span(soft.as_ref(), range);
    let (low, high) = widened_span(kept_span(ui, id, rest, range), range, widen(band.value));
    keep_span(ui, id, rest, (low, high), false);
    (low as f32, high as f32)
}

impl Shown {
    fn of(ui: &egui::Ui, page: &Page, wheel: &[&'static str]) -> Option<Self> {
        let definition = page.tool.definition();
        let &[luminance, hue, chroma] = wheel else {
            return None;
        };
        let row = |id: &str| {
            definition.rows().find_map(|row| match row {
                Row::Slider(slider) if slider.control == id => Some(slider),
                _ => None,
            })
        };
        let tool = definition.tool.id;
        let (luminance_band, chroma_band) = (
            Band::of(definition, page.state, luminance)?,
            Band::of(definition, page.state, chroma)?,
        );
        let (luminance_row, chroma_row) = (row(luminance)?, row(chroma)?);
        Some(Shown {
            luminance_span: span(
                ui,
                control_span_id(tool, luminance),
                &luminance_band,
                luminance_row,
            ),
            chroma_span: span(ui, control_span_id(tool, chroma), &chroma_band, chroma_row),
            luminance: luminance_band,
            hue: Band::of(definition, page.state, hue)?,
            chroma: chroma_band,
            luminance_row,
            chroma_row,
        })
    }

    /// Where a row's value lies over the span its track shows, 0 at its start and 1 at its
    /// end.
    fn along(band: &Band, (low, high): (f32, f32)) -> f32 {
        (band.value - low) / (high - low)
    }

    /// A place along a row's span as its value.
    fn value(band: &Band, (low, high): (f32, f32), along: f32) -> f32 {
        band.rounded(low + along * (high - low))
    }

    /// The colours of a row's track along its span, as its slider paints them.
    fn stops(
        page: &Page,
        band: &Band,
        slider: &Slider,
        span: (f32, f32),
    ) -> Vec<(f32, egui::Color32)> {
        let value_of = |id: &str| match control(page.state, id)?.value {
            ControlValue::Number(value) => Some(value),
            _ => None,
        };
        let rest = slider.soft.unwrap_or((band.min, band.max));
        let painted = track(slider.track, (band.min, band.max), rest, value_of);
        painted.stops(
            (f64::from(rest.0), f64::from(rest.1)),
            (f64::from(span.0), f64::from(span.1)),
        )
    }
}

/// The colour wheels over `controls`, four wheels' Luminance, Hue and Chroma, each named by
/// its plain group's title. A point's drag sets the wheel's Hue and Chroma, an arc's its
/// Chroma or Luminance, each rounded to its own row's decimals, the release ending the
/// gesture as one history step; a press selects the wheel, and a double-click resets its
/// three controls as one history step.
pub(super) fn row(
    ui: &mut egui::Ui,
    page: &Page,
    controls: &'static [&'static str],
    changes: &mut Vec<Change>,
) {
    let (words, definition) = (page.words, page.tool.definition());
    let tool = definition.tool.id;
    let Some(shown) = (controls.chunks(3))
        .map(|wheel| Shown::of(ui, page, wheel))
        .collect::<Option<Vec<Shown>>>()
    else {
        return;
    };
    let Ok(shown) = <[Shown; 4]>::try_from(shown) else {
        return;
    };
    let names: Vec<String> = (controls.chunks(3))
        .map(|wheel| {
            (definition.tool.tabs.iter())
                .find_map(|tab| Group::wheel(tab.rows, wheel))
                .map_or_else(String::new, |group| {
                    words.text(&messages::group_title(tool, group.id, GroupKind::Plain))
                })
        })
        .collect();
    let arcs: Vec<[Vec<(f32, egui::Color32)>; 2]> = (shown.iter())
        .map(|wheel| {
            [
                Shown::stops(page, &wheel.chroma, wheel.chroma_row, wheel.chroma_span),
                Shown::stops(
                    page,
                    &wheel.luminance,
                    wheel.luminance_row,
                    wheel.luminance_span,
                ),
            ]
        })
        .collect();
    let wheels: [ColourWheel; 4] = std::array::from_fn(|k| {
        let wheel = &shown[k];
        ColourWheel {
            name: &names[k],
            hue: wheel.hue.value,
            chroma: Shown::along(&wheel.chroma, wheel.chroma_span),
            luminance: 2.0 * Shown::along(&wheel.luminance, wheel.luminance_span) - 1.0,
            chroma_arc: &arcs[k][0],
            luminance_arc: &arcs[k][1],
        }
    });
    let ring = ring();
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(tool)));
    let name = words.text_with("colour-wheels-name", Some(&args));
    let available = (shown.iter())
        .any(|wheel| wheel.hue.available || wheel.chroma.available || wheel.luminance.available);
    let actions = ColourWheels::new(&name, &wheels, page.panels.wheel(tool))
        .ring(&ring)
        .enabled(available)
        .show(ui);
    let set = |control: &'static str, value: f32, done: bool| Change::Set {
        tool,
        control,
        value: ControlValue::Number(value),
        done,
    };
    for action in actions {
        match action {
            ColourWheelsAction::Select(wheel) => changes.push(Change::Wheel { tool, wheel }),
            ColourWheelsAction::Point {
                wheel,
                hue,
                chroma,
                done,
            } => {
                let (Some(shown), &[_, hue_id, chroma_id]) =
                    (shown.get(wheel), selected(controls, wheel))
                else {
                    continue;
                };
                let hue = shown.hue.rounded(hue);
                let chroma = Shown::value(&shown.chroma, shown.chroma_span, chroma);
                // While dragged, what moves; on release, both, as one history step.
                if done {
                    let both = vec![set(hue_id, hue, true), set(chroma_id, chroma, true)];
                    changes.extend(one_step(both));
                } else {
                    if hue != shown.hue.value {
                        changes.push(set(hue_id, hue, false));
                    }
                    if chroma != shown.chroma.value {
                        changes.push(set(chroma_id, chroma, false));
                    }
                }
            }
            ColourWheelsAction::Chroma {
                wheel,
                chroma,
                done,
            } => {
                let (Some(shown), &[_, _, id]) = (shown.get(wheel), selected(controls, wheel))
                else {
                    continue;
                };
                let value = Shown::value(&shown.chroma, shown.chroma_span, chroma);
                if done || value != shown.chroma.value {
                    changes.push(set(id, value, done));
                }
            }
            ColourWheelsAction::Luminance {
                wheel,
                luminance,
                done,
            } => {
                let (Some(shown), &[id, ..]) = (shown.get(wheel), selected(controls, wheel)) else {
                    continue;
                };
                let along = (luminance + 1.0) / 2.0;
                let value = Shown::value(&shown.luminance, shown.luminance_span, along);
                if done || value != shown.luminance.value {
                    changes.push(set(id, value, done));
                }
            }
            ColourWheelsAction::Reset(wheel) => {
                // The reset takes the spans back to the soft range, as a row's reset does, at
                // the next frame's start ([`settle_resets`]): the rows under the wheels draw
                // after this one in this frame, still showing the value, and would widen them
                // again. Hue keeps no span.
                if let &[luminance, _, chroma] = selected(controls, wheel) {
                    for control in [luminance, chroma] {
                        let id = control_span_id(tool, control).with("reset");
                        ui.data_mut(|d| d.insert_temp(id, true));
                    }
                }
                let resets = (selected(controls, wheel).iter())
                    .map(|&control| Change::Reset { tool, control });
                changes.extend(one_step(resets.collect()));
            }
        }
    }
}

/// The hue ring's colours from 0°: each hue at its most chroma, as a wheel's Chroma track
/// ends ([`chroma_track`]).
fn ring() -> Vec<egui::Color32> {
    (0..RING_HUES)
        .map(|k| {
            let [r, g, b] = chroma_track(360.0 * k as f32 / RING_HUES as f32)[TRACK_STOPS - 1];
            let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            egui::Color32::from_rgb(byte(r), byte(g), byte(b))
        })
        .collect()
}

#[cfg(test)]
mod tests;
