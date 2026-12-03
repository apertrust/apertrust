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

//! Android's Font size in the type tokens (decisions 94 and 122): each token is taken as a
//! size in sp and drawn at the size in points Android makes of it, which the app reads on
//! Android, one size at a time, and hands over as a [`FontSizes`] table
//! ([`super::set_font_sizes`]). Only the type tokens follow it; layout sizes stay in dp, a
//! point each. Desktops hand none and keep the tokens' own sizes.

use super::{Builtin, TextSizes, Theme};

/// What Android's Font size makes of the type sizes: each size in sp, a token's, with the
/// size in points it comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontSizes {
    /// Each size in sp with its size in points, smallest first.
    sizes: Vec<(f32, f32)>,
}

impl FontSizes {
    /// The table of `sizes`, each a size in sp with what it comes to in points; a pair
    /// that is not two sizes above zero is left out.
    pub fn new(sizes: impl IntoIterator<Item = (f32, f32)>) -> FontSizes {
        let usable = |size: f32| size.is_finite() && size > 0.0;
        let mut sizes: Vec<_> = (sizes.into_iter())
            .filter(|&(sp, points)| usable(sp) && usable(points))
            .collect();
        sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
        FontSizes { sizes }
    }

    /// The type sizes the app asks Android for: every built-in theme's tokens', each once,
    /// smallest first.
    pub fn asked() -> Vec<f32> {
        let mut sizes: Vec<f32> = (Builtin::ALL.into_iter())
            .flat_map(|which| Theme::builtin(which).text.all())
            .collect();
        sizes.sort_by(f32::total_cmp);
        sizes.dedup();
        sizes
    }

    /// `size`, in sp, in points: the table's own entry for it; a size the table lacks grows
    /// as the nearest one it holds does; as it is with an empty table.
    pub fn points(&self, size: f32) -> f32 {
        let nearest =
            (self.sizes.iter()).min_by(|a, b| (a.0 - size).abs().total_cmp(&(b.0 - size).abs()));
        match nearest {
            Some(&(sp, points)) if sp == size => points,
            Some(&(sp, points)) => size * points / sp,
            None => size,
        }
    }
}

impl TextSizes {
    /// Every token's size.
    fn all(&self) -> [f32; 6] {
        let TextSizes {
            body,
            small,
            caption,
            title,
            section_title,
            heading,
        } = *self;
        [body, small, caption, title, section_title, heading]
    }

    /// These sizes at the Font size `sizes` gives.
    pub fn following(&self, sizes: &FontSizes) -> TextSizes {
        TextSizes {
            body: sizes.points(self.body),
            small: sizes.points(self.small),
            caption: sizes.points(self.caption),
            title: sizes.points(self.title),
            section_title: sizes.points(self.section_title),
            heading: sizes.points(self.heading),
        }
    }
}

impl Theme {
    /// This theme with its type tokens at the Font size `sizes` gives, every other token as
    /// it is.
    pub fn following(mut self, sizes: &FontSizes) -> Theme {
        self.text = self.text.following(sizes);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Android 14's table for 200%, its largest step (`FontScaleConverterFactory`), at the
    /// built-in themes' sizes: large text growing less than small.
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

    #[test]
    fn each_token_takes_its_own_size_from_the_table() {
        let text = Theme::builtin(Builtin::Dark).text;
        let following = text.following(&largest());
        for (token, size) in text.all().into_iter().zip(following.all()) {
            assert_eq!(size, largest().points(token));
        }
        assert_eq!(
            following.all(),
            [25.0, 24.0, 22.0, 26.0, 27.0, 28.0],
            "body, small, caption, title, section title, heading"
        );
    }

    #[test]
    fn a_size_the_table_lacks_grows_as_its_nearest_does() {
        let sizes = largest();
        assert_eq!(sizes.points(32.0), 56.0);
        assert_eq!(sizes.points(10.0), 20.0);
        assert_eq!(sizes.points(13.0), 25.0);
    }

    #[test]
    fn no_table_or_an_unusable_pair_leaves_the_sizes_as_they_are() {
        let text = Theme::builtin(Builtin::Light).text;
        assert_eq!(text.following(&FontSizes::default()), text);
        let unusable = FontSizes::new([(13.0, f32::NAN), (0.0, 1.0), (14.0, -2.0)]);
        assert_eq!(unusable, FontSizes::default());
        assert_eq!(unusable.points(13.0), 13.0);
    }

    #[test]
    fn the_sizes_asked_are_every_built_in_themes_each_once() {
        let asked = FontSizes::asked();
        for which in Builtin::ALL {
            for size in Theme::builtin(which).text.all() {
                assert!(asked.contains(&size), "{which:?}'s {size}");
            }
        }
        assert!(asked.windows(2).all(|w| w[0] < w[1]), "{asked:?}");
    }

    /// The Font size given to a context follows the theme set before it and after it, egui's
    /// own text styles with it, until none is given.
    #[test]
    fn a_context_s_theme_follows_the_font_size_given_until_none_is() {
        use super::super::{set_font_sizes, set_theme, theme};
        let body = |ctx: &egui::Context| {
            let styles = ctx.global_style().text_styles.clone();
            (theme(ctx).text.body, styles[&egui::TextStyle::Body].size)
        };
        let ctx = egui::Context::default();
        set_theme(&ctx, Theme::builtin(Builtin::Dark));
        assert_eq!(body(&ctx), (13.0, 13.0));
        set_font_sizes(&ctx, Some(largest()));
        assert_eq!(body(&ctx), (25.0, 25.0));
        set_theme(&ctx, Theme::builtin(Builtin::Light));
        assert_eq!(body(&ctx), (25.0, 25.0));
        assert_eq!(theme(&ctx).name, Theme::builtin(Builtin::Light).name);
        set_font_sizes(&ctx, None);
        assert_eq!(body(&ctx), (13.0, 13.0));
        assert_eq!(*theme(&ctx), Theme::builtin(Builtin::Light));
    }

    #[test]
    fn following_changes_the_type_tokens_alone() {
        let theme = Theme::builtin(Builtin::Grey);
        let followed = theme.clone().following(&largest());
        assert_ne!(followed.text, theme.text);
        assert_eq!(
            Theme {
                text: theme.text.clone(),
                ..followed
            },
            theme
        );
    }
}
