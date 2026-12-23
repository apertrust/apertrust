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

//! The Temperature Scale (`docs/tools/white-balance.md`, Deviations from darktable): where a
//! temperature in kelvin sits along its slider's track, a preference of the person's and no
//! part of the edit. darktable's track is even in kelvin, which presses everyday light into
//! its left edge; the other two spread it. The range, the values stored and the keys' steps
//! stay as they are: only the place of a value along the track moves.
//!
//! A scale is a function of the kelvin over darktable's range, 1901 to 25000 K. A slider whose
//! track shows part of that range, as Colour Calibration's 3000 to 7000 K at rest, shows the
//! part of the scale over it, stretched to the track.

use apertrust_base::settings::Choice;
use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::Curve;
use super::{MenuEntry, MenuItem, Place, Section};

/// darktable's range of a temperature (`scale_k`), 1901 to 25000 K, which the scales are
/// written over.
pub const RANGE: (f64, f64) = (1901.0, 25000.0);

/// Where Two-part's even half ends and its logarithmic half begins, in kelvin: daylight.
const JOIN: f64 = 7000.0;

/// How a temperature sits along the track, `edit.temperature_scale`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TemperatureScale {
    /// Even in kelvin from 1901 to 7000 K over the left half of the track, logarithmic from
    /// 7000 to 25000 K over the right: everyday light has room, and the warm and cool ends
    /// are still reached.
    #[default]
    TwoPart,
    /// Each 1 % of the track multiplies the temperature by the same factor.
    Logarithmic,
    /// The same kelvin for each 1 % of the track, darktable's.
    Even,
}

impl Choice for TemperatureScale {
    const OPTIONS: &'static [(Self, &'static str)] = &[
        (Self::TwoPart, "two_part"),
        (Self::Logarithmic, "logarithmic"),
        (Self::Even, "even"),
    ];
}

/// A place along the track, 0 to 1, from a position in the span it shows or back, with the
/// span as its kelvin.
pub type Placing = fn(f32, (f64, f64)) -> f32;

impl TemperatureScale {
    /// Each scale, in the order the menu lists them.
    pub const ALL: [TemperatureScale; 3] = [Self::TwoPart, Self::Logarithmic, Self::Even];

    /// Their ids, as the menu's actions and the setting name them.
    pub const IDS: [&'static str; 3] = ["two_part", "logarithmic", "even"];

    /// The message of the menu item's title, Temperature Scale ▸ (`crates/ui/locales`).
    pub const MENU_TITLE: &'static str = "menu-temperature-scale";

    /// ⋯'s Temperature Scale ▸, which a tool with a temperature slider
    /// ([`Curve::Temperature`]) declares in its menus: the three scales, the one in use
    /// checked, after Reset and the settings' copy and paste, where Show as Sliders stands.
    pub const MENU: MenuItem = MenuItem {
        place: Place::Options,
        section: Section::EDIT,
        order: 200,
        entry: MenuEntry::Submenu {
            title: Self::MENU_TITLE,
            actions: &Self::IDS,
        },
    };

    /// The place of `kelvin` over the whole range, 0 at 1901 K and 1 at 25000 K, unclamped
    /// beyond it: the scale itself.
    fn along(self, kelvin: f64) -> f64 {
        let (low, high) = RANGE;
        let even = |k: f64, from: f64, to: f64| (k - from) / (to - from);
        let log = |k: f64, from: f64, to: f64| (k / from).ln() / (to / from).ln();
        match self {
            Self::Even => even(kelvin, low, high),
            Self::Logarithmic => log(kelvin, low, high),
            Self::TwoPart if kelvin <= JOIN => 0.5 * even(kelvin, low, JOIN),
            Self::TwoPart => 0.5 + 0.5 * log(kelvin, JOIN, high),
        }
    }

    /// The kelvin at `along` the whole range, [`Self::along`]'s inverse.
    fn kelvin_at(self, along: f64) -> f64 {
        let (low, high) = RANGE;
        let even = |a: f64, from: f64, to: f64| from + a * (to - from);
        let log = |a: f64, from: f64, to: f64| from * (to / from).powf(a);
        match self {
            Self::Even => even(along, low, high),
            Self::Logarithmic => log(along, low, high),
            Self::TwoPart if along <= 0.5 => even(along * 2.0, low, JOIN),
            Self::TwoPart => log((along - 0.5) * 2.0, JOIN, high),
        }
    }

    /// The place of `kelvin` along a track that shows `span`, kelvin to kelvin, 0 at its
    /// start and 1 at its end.
    pub fn place(self, kelvin: f64, span: (f64, f64)) -> f64 {
        let (from, to) = (self.along(span.0), self.along(span.1));
        (self.along(kelvin) - from) / (to - from)
    }

    /// The kelvin at `place` along a track that shows `span`: [`Self::place`]'s inverse.
    pub fn kelvin(self, place: f64, span: (f64, f64)) -> f64 {
        let (from, to) = (self.along(span.0), self.along(span.1));
        self.kelvin_at(from + place * (to - from))
    }

    /// The place along the track of the value at `position` in the span, 0 to 1, as a
    /// slider's curve gives it (`Curve::set`).
    pub fn set(self, position: f32, span: (f64, f64)) -> f32 {
        let kelvin = span.0 + f64::from(position) * (span.1 - span.0);
        self.place(kelvin, span) as f32
    }

    /// The position in the span of the value at `place` along the track: [`Self::set`]'s
    /// inverse (`Curve::get`).
    pub fn get(self, place: f32, span: (f64, f64)) -> f32 {
        let kelvin = self.kelvin(f64::from(place), span);
        ((kelvin - span.0) / (span.1 - span.0)) as f32
    }

    /// [`Self::set`] and [`Self::get`] as the plain functions the design system's curve
    /// takes.
    pub fn curve(self) -> (Placing, Placing) {
        match self {
            Self::TwoPart => (
                |p, span| Self::TwoPart.set(p, span),
                |p, span| Self::TwoPart.get(p, span),
            ),
            Self::Logarithmic => (
                |p, span| Self::Logarithmic.set(p, span),
                |p, span| Self::Logarithmic.get(p, span),
            ),
            Self::Even => (
                |p, span| Self::Even.set(p, span),
                |p, span| Self::Even.get(p, span),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
