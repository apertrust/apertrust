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

//! Heights that grow with the type they hold (decision 94; `docs/gui.md`, Touch mode's
//! sizes): each the larger of its token and a line of its type with its padding
//! ([`holding`]), so a larger type size, Android's Font size up to 200%, cuts no text. At
//! the built-in themes' type sizes each is its token, in Standard and in Touch mode, whose
//! larger tokens stay the floor.
//!
//! The theme's own heights grow here, as the theme is made current
//! ([`Theme::holding_its_type`]); the heights of a component's own that are no token, the
//! Tools panel's tab bar's and the labelled Toolbar's, grow by the same [`holding`] where
//! they are laid out.

use super::{Sizes, Spacing, TextSizes, Theme};

/// A line of the UI's typeface, IBM Plex Sans, in each of its weights: 1.3 of its size,
/// its ascender to its descender, as egui sets a row of it.
const LINE: f32 = 1.3;

/// The height of a line of type `size` points high, as egui sets it: 1.3 of its size.
pub fn line_height(size: f32) -> f32 {
    LINE * size
}

/// The height a part `token` points high takes to hold a line of type `size` points with
/// `padding` above and below it, both together: the larger of the two.
pub fn holding(token: f32, size: f32, padding: f32) -> f32 {
    token.max(line_height(size) + padding)
}

impl Theme {
    /// This theme with its heights holding its type ([`Sizes::holding`]).
    pub(super) fn holding_its_type(mut self) -> Theme {
        self.sizes = self.sizes.holding(&self.text, &self.spacing);
        self
    }
}

impl Sizes {
    /// These sizes with each height that holds a line of type grown, where `text`'s sizes
    /// need it, to hold it with its padding ([`holding`]).
    pub(super) fn holding(&self, text: &TextSizes, spacing: &Spacing) -> Sizes {
        // A tool row's parts, the value field and a dropdown's box among them, hold the
        // body's line with no padding: 16.9 points in 18 at 13.
        let field = holding(self.field, text.body, 0.0);
        Sizes {
            field,
            // A slider row's top line is a field high, at least a target; the rest of the
            // row, its track's strip and its padding, stays as it is.
            slider_row: self.slider_row + self.target_of(field) - self.target_of(self.field),
            // Text fields, segments and a section's tabs: 4 points above and below.
            row: holding(self.row, text.body, 2.0 * spacing.xs),
            // A one-line row: 3 points above and below.
            panel_line: holding(self.panel_line, text.body, spacing.s),
            // A section's header, its title Medium: 4 points above and below.
            section_header: holding(self.section_header, text.section_title, spacing.m),
            // A line of a popup's list: 4 points above and below, as a row.
            menu_line: holding(self.menu_line, text.body, 2.0 * spacing.xs),
            // A Settings row's box, a combo, a segmented well, a field: 3 points above and
            // below, as a one-line row; the row 4 more above and below its box, which it
            // centres.
            setting_control: holding(self.setting_control, text.body, spacing.s),
            setting_row: holding(self.setting_row, text.body, spacing.s + 2.0 * spacing.xs),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::epaint::text::{Fonts, TextOptions};
    use egui::{FontFamily, FontId};

    use super::*;
    use crate::{Builtin, FontSizes, Mode, Theme};

    /// Android 14's table for 200%, its largest step (`FontScaleConverterFactory`).
    fn largest() -> FontSizes {
        FontSizes::new([
            (11.0, 22.0),
            (12.0, 24.0),
            (13.0, 25.0),
            (14.0, 26.0),
            (15.0, 27.0),
            (16.0, 28.0),
        ])
    }

    fn themes() -> impl Iterator<Item = Theme> {
        Builtin::ALL.into_iter().flat_map(|which| {
            let theme = Theme::builtin(which);
            [theme.in_mode(Mode::Standard), theme.in_mode(Mode::Touch)]
        })
    }

    /// egui's row of each family, at every size the type can come to, within its rounding
    /// to a sixteenth of a point.
    #[test]
    fn a_line_is_as_high_as_egui_sets_it() {
        let mut fonts = Fonts::new(TextOptions::default(), crate::fonts::definitions());
        let mut view = fonts.with_pixels_per_point(1.0);
        let families = [
            FontFamily::Proportional,
            FontFamily::Name(crate::fonts::MEDIUM.into()),
            FontFamily::Name(crate::fonts::SEMIBOLD.into()),
        ];
        for family in families {
            for size in (16..=64).map(|half| half as f32 / 2.0) {
                let row = view.row_height(&FontId::new(size, family.clone()));
                let line = line_height(size);
                assert!((row - line).abs() <= 1.0 / 16.0, "{family:?} {size}: {row}");
            }
        }
    }

    #[test]
    fn each_height_is_its_token_at_the_themes_own_type_sizes() {
        for theme in themes() {
            assert_eq!(
                theme.sizes.holding(&theme.text, &theme.spacing),
                theme.sizes,
                "{}",
                theme.name
            );
        }
    }

    #[test]
    fn each_height_grows_with_its_type_touch_mode_s_the_floor() {
        let theme = Theme::builtin(Builtin::Dark);
        let larger = theme.clone().following(&largest());
        let grown = |mode: Mode| {
            let theme = larger.in_mode(mode);
            theme.sizes.holding(&theme.text, &theme.spacing)
        };
        // At 200%: the body 25 points, a line 32.5; a section's title 27, a line 35.1.
        let standard = grown(Mode::Standard);
        assert_eq!(standard.field, 32.5);
        assert_eq!(standard.slider_row, 39.0 + 32.5 - 18.0);
        assert_eq!(standard.row, 32.5 + 8.0);
        assert_eq!(standard.panel_line, 32.5 + 6.0);
        assert!((standard.section_header - (35.1 + 8.0)).abs() < 1e-4);
        // The Settings dialog's: a popup's line as a row, a box 3 points round its text and
        // a row 4 more round its box.
        assert_eq!(standard.menu_line, 32.5 + 8.0);
        assert_eq!(standard.setting_control, 32.5 + 6.0);
        assert_eq!(standard.setting_row, 32.5 + 6.0 + 8.0);
        // Touch mode's 44-point top line, box and popup line, 48-point line and header and
        // 52-point Settings row hold them already.
        let touch = grown(Mode::Touch);
        let own = theme.in_mode(Mode::Touch).sizes;
        assert_eq!(touch.field, 32.5);
        assert_eq!(
            (touch.slider_row, touch.panel_line, touch.section_header),
            (own.slider_row, own.panel_line, own.section_header)
        );
        assert_eq!(
            (touch.menu_line, touch.setting_control, touch.setting_row),
            (own.menu_line, own.setting_control, own.setting_row)
        );
        assert_eq!(touch.row, 40.5);
        // Every other size is as it was.
        let kept = Sizes {
            field: own.field,
            slider_row: own.slider_row,
            row: own.row,
            ..touch
        };
        assert_eq!(kept, own);
    }
}
