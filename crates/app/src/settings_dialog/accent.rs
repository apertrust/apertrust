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

//! The accent's row on General's Interface group, under Theme (`accent`; `docs/gui.md`,
//! The accent's family): the design system's [`Swatches`] in place of a text's field, on one
//! line, two in Touch mode, the hex field first, showing the accent the theme's family is
//! made from, the one chosen or the theme's own. Its first swatch is the theme's own, Theme
//! default, checked while none is chosen and choosing it resets the accent; the five of
//! [`OFFERED_ACCENTS`] follow, each checked only while it is the accent chosen. A swatch, or
//! a hex typed that reads as a colour, the theme's own too, sets the accent at once as
//! `#RRGGBB`; the row's changed mark, there whenever an accent is chosen, resets it as Theme
//! default does.

use apertrust_ui::components::settings::{Picked, Swatch, Swatches};
use apertrust_ui::theme::{OFFERED_ACCENTS, write_rgb};
use apertrust_ui::tr;
use eframe::egui::Ui;
use toml::Value;

use super::{Change, Row};
use crate::palette::Palette;

/// The accent's control in `row`, `label` its full name, showing the accent `palette`
/// chooses, in the dialog opened as `opened` ([`super::Settings`]'s), so what was typed in
/// its hex field and left goes with the dialog; returns the accent chosen, its digits upper
/// case, or its reset for Theme default.
pub(super) fn control(
    ui: &mut Ui,
    row: &Row,
    label: &str,
    palette: Palette,
    opened: u64,
) -> Option<Change> {
    let names = OFFERED_ACCENTS.map(|(id, _)| tr(ui.ctx(), &format!("accent-{id}")));
    let swatches: Vec<Swatch> = (OFFERED_ACCENTS.iter().zip(&names))
        .map(|((_, colour), name)| Swatch {
            colour: *colour,
            name,
        })
        .collect();
    let own = tr(ui.ctx(), "accent-theme-default");
    let default = Swatch {
        colour: palette.theme_accent(),
        name: &own,
    };
    let picked = Swatches::new((row.id, opened), label, palette.accent(), &swatches)
        .with_default(default, palette.accent.is_none())
        .show(ui)?;
    Some(match picked {
        Picked::Colour(colour) => Change::Set(row.id, Value::String(write_rgb(colour))),
        Picked::Default => Change::Reset(row.id),
    })
}
