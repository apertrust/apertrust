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
//! The accent is kept in `settings.toml` as `#RRGGBB` (`accent`, [`read_accent`] and
//! [`write_accent`]), none for the theme's own.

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

    /// The theme the windows show: the built-in theme as written, with the background
    /// behind the photo, then the accent's family made from the accent chosen, or the
    /// theme's own for none.
    pub fn theme(self) -> Theme {
        Theme::builtin(self.theme)
            .with_background(self.background)
            .with_accent(self.accent)
    }
}

/// The accent `text` keeps, `#RRGGBB` in either case, opaque; None for any other text,
/// as `#RRGGBBAA`.
pub fn read_accent(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// `accent` as `settings.toml` keeps it: `#RRGGBB`, its digits upper case, as the theme
/// files write theirs; its alpha left out, since the accent is opaque.
pub fn write_accent(accent: Color32) -> String {
    let [r, g, b, _] = accent.to_array();
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accent_is_read_as_rrggbb_in_either_case_and_written_upper_case() {
        let blue = Color32::from_rgb(0x2F, 0x80, 0xED);
        assert_eq!(read_accent("#2F80ED"), Some(blue));
        assert_eq!(read_accent("#2f80ed"), Some(blue));
        assert_eq!(write_accent(blue), "#2F80ED");
        assert_eq!(
            read_accent(&write_accent(Color32::BLACK)),
            Some(Color32::BLACK)
        );
        for text in [
            "2F80ED",
            "#2F80E",
            "#2F80ED80",
            "#GGGGGG",
            "#+F80ED",
            "teal",
            "",
        ] {
            assert_eq!(read_accent(text), None, "{text}");
        }
    }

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
