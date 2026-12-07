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

//! The interface's palette as settings choose it: the theme, the background behind the
//! photo and the accent in place of the theme's (`docs/gui.md`, The accent's family), made
//! into the theme every window shows by one path, [`Palette::theme`], at the start and at
//! each change of any of them. Each change makes it again from the theme as written, so
//! one accent chosen gives the same family whatever the theme was before.
//!
//! The accent is kept in `settings.toml` as `#RRGGBB` (`accent`, read and written by
//! [`apertrust_ui::theme::read_rgb`] and [`apertrust_ui::theme::write_rgb`]), none for the
//! theme's own.

use apertrust_ui::{Background, Builtin, Theme};
use eframe::egui::Color32;

use crate::settings::Settings;

/// What chooses the palette, each kept by settings on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub theme: Builtin,
    /// The grey behind the photo, `viewer.background`; None for the theme's own.
    pub background: Option<Background>,
    /// The accent chosen in place of the theme's, `accent`; None for the theme's own.
    pub accent: Option<Color32>,
}

impl Palette {
    /// The palette `settings` choose.
    pub fn of(settings: &Settings) -> Palette {
        Palette {
            theme: settings.theme,
            background: settings.viewer.background,
            accent: settings.accent,
        }
    }

    /// The accent the theme's family is made from: the one chosen, else the theme's own.
    pub fn accent(self) -> Color32 {
        (self.accent).unwrap_or_else(|| self.theme_accent())
    }

    /// The theme's own accent, as written, whatever accent is chosen.
    pub fn theme_accent(self) -> Color32 {
        Theme::builtin(self.theme).colors.accent
    }

    /// The theme the windows show: the built-in theme as written, with the background
    /// behind the photo, then the accent's family made from the accent chosen, or the
    /// theme's own for none.
    pub fn theme(self) -> Theme {
        Theme::builtin(self.theme)
            .with_background(self.background)
            .with_accent(self.accent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The theme as written for none; the accent chosen is the accent of the theme shown,
    /// its family made from it, and a background chosen leaves that family as it is.
    #[test]
    fn the_palette_is_made_from_the_theme_as_written() {
        const BLUE: Color32 = Color32::from_rgb(0x2F, 0x80, 0xED);
        let blue = Some(BLUE);
        let dark = Palette {
            theme: Builtin::Dark,
            background: None,
            accent: None,
        };
        assert_eq!(dark.theme(), Theme::builtin(Builtin::Dark));
        let light = Palette {
            theme: Builtin::Light,
            accent: blue,
            ..dark
        };
        let expected = Theme::builtin(Builtin::Light).with_accent(blue);
        assert_eq!(light.theme().colors, expected.colors);
        assert_eq!(light.theme().colors.accent, BLUE);
        assert_eq!(light.accent(), BLUE);
        assert_eq!(dark.accent(), Theme::builtin(Builtin::Dark).colors.accent);
        assert_eq!(
            light.theme_accent(),
            Theme::builtin(Builtin::Light).colors.accent
        );
        let white = Palette {
            background: Some(Background::White),
            ..light
        };
        assert_eq!(white.theme().colors.photo_surround, Color32::WHITE);
        assert_eq!(
            white.theme().colors.accent_hover,
            expected.colors.accent_hover
        );
    }
}
