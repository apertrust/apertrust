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

use super::super::{Issue, TEXT_AAA, hex, write_rgb};
use super::*;

/// The accents Settings offers besides the theme's own ([`OFFERED_ACCENTS`]), then the colours a person may type at the ends: black and white, nearly
/// either, greys, sRGB's primaries and secondaries, and a dark blue.
fn accents() -> Vec<Color32> {
    let mut accents: Vec<Color32> = OFFERED_ACCENTS.iter().map(|(_, c)| *c).collect();
    accents.extend(
        [
            0x000000, 0x0A0A0A, 0x404040, 0x808080, 0xC0C0C0, 0xD9D9D9, 0xF5F5F5, 0xFFFFFF,
            0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x00FFFF, 0xFF00FF, 0x101A40,
        ]
        .map(|rgb: u32| {
            let [_, r, g, b] = rgb.to_be_bytes();
            Color32::from_rgb(r, g, b)
        }),
    );
    accents
}

/// With no accent chosen, every colour is the one the theme file writes, byte for byte.
#[test]
fn with_no_accent_chosen_a_built_in_theme_is_as_its_file_writes_it() {
    for which in Builtin::ALL {
        let table: toml::Table = which.source().parse().unwrap();
        let written = table["colors"].as_table().unwrap();
        let theme = Theme::builtin(which);
        for (name, colour) in theme.named_colors() {
            let written = written[name].as_str().unwrap();
            assert_eq!(hex::parse(written), Some(colour), "{}: {name}", which.id());
        }
        // Another accent, then none again, puts it back.
        let back = theme
            .clone()
            .with_accent(Some(Color32::from_rgb(0x4C, 0x94, 0xEC)))
            .with_accent(None);
        assert_eq!(back, theme, "{}", which.id());
    }
}

/// Every built-in theme passes its checks with each swatch and with colours at the ends,
/// greys and its own neutral text colours among them, its label one across the three fills.
#[test]
fn every_built_in_theme_passes_its_checks_with_any_accent() {
    for which in Builtin::ALL {
        let own = Theme::builtin(which).colors;
        let neutrals = [own.text_secondary, own.text, own.text_strong];
        for accent in accents().into_iter().chain(neutrals) {
            let theme = Theme::builtin(which).with_accent(Some(accent));
            assert_eq!(
                theme.check(),
                vec![],
                "{} with {}",
                which.id(),
                write_rgb(accent)
            );
        }
    }
}

/// A primary button's three fills stay apart, by the theme's steps in OKLCH lightness,
/// whichever accent, even where the fills had to move for their label or stop at white or
/// black.
#[test]
fn the_three_fills_keep_their_steps_apart() {
    let steps = |which: Builtin| {
        let family = Theme::builtin(which).family;
        [Token::Hover, Token::Pressed].map(|token| match find(&family.rules, token) {
            Some(Rule::Lightness(by)) => *by,
            other => panic!("{}: {other:?}", which.id()),
        })
    };
    for which in Builtin::ALL {
        let [hover_by, pressed_by] = steps(which);
        for accent in accents() {
            let c = Theme::builtin(which).with_accent(Some(accent)).colors;
            let l = |colour| Oklch::of(colour).l;
            let at = format!("{} with {}", which.id(), write_rgb(accent));
            for (fill, by) in [(c.accent_hover, hover_by), (c.accent_pressed, pressed_by)] {
                let apart = l(fill) - l(c.accent);
                assert!((apart - by).abs() < 0.015, "{at}: {apart:.3} for {by}");
            }
        }
    }
}

/// An accent the theme's label reads on keeps it, and the chosen colour is the button's
/// fill as it was chosen.
#[test]
fn a_readable_accent_is_kept_as_chosen() {
    for which in Builtin::ALL {
        let own = Theme::builtin(which).colors;
        let c = Theme::builtin(which).with_accent(Some(own.accent)).colors;
        assert_eq!(c.accent, own.accent, "{}", which.id());
        assert_eq!(c.text_on_accent, own.text_on_accent, "{}", which.id());
    }
    // Pure blue has no dark label that reads on it: white instead, the fill kept.
    let c = Theme::builtin(Builtin::Dark)
        .with_accent(Some(Color32::from_rgb(0, 0, 255)))
        .colors;
    assert_eq!(c.text_on_accent, Color32::WHITE);
    assert_eq!(c.accent, Color32::from_rgb(0, 0, 255));
}

/// A theme that extends a built-in one inherits its rules, and may change one.
#[test]
fn a_theme_file_inherits_its_base_s_rules() {
    let blue = Color32::from_rgb(0x4C, 0x94, 0xEC);
    let theme = Theme::from_toml(
        "extends = 'dark'\n[accent_rules]\naccent_subtle = { mix = 0.5, from = 'sunken' }",
    )
    .unwrap();
    let dark = Theme::builtin(Builtin::Dark);
    assert_eq!(theme.colors, dark.colors);
    let (c, d) = (
        theme.with_accent(Some(blue)).colors,
        dark.with_accent(Some(blue)).colors,
    );
    assert_eq!(c.accent_hover, d.accent_hover);
    assert_eq!(c.accent_text, d.accent_text);
    let half = |f: u8, a: u8| ((f32::from(f) + f32::from(a)) / 2.0).round() as u8;
    let sunken = c.sunken;
    assert_eq!(
        c.accent_subtle,
        Color32::from_rgb(
            half(sunken.r(), blue.r()),
            half(sunken.g(), blue.g()),
            half(sunken.b(), blue.b())
        )
    );
}

/// A theme file's rule replaces its base's whole, never merged with it key by key: one of
/// another kind reads, and one missing a key is refused rather than taking the base's.
#[test]
fn a_theme_file_s_rule_replaces_its_base_s_whole() {
    let blue = Color32::from_rgb(0x4C, 0x94, 0xEC);
    let theme = Theme::from_toml(
        "extends = 'dark'\n[accent_rules]\naccent_text = { mix = 0.6, from = 'panel' }\n\
         accent_hover = { contrast = 3.0, on = ['panel'] }\n\
         [colors]\naccent_subtle = { lightness = -0.3 }",
    )
    .unwrap();
    let family = &theme.family;
    assert_eq!(
        find(&family.rules, Token::Text),
        Some(&Rule::Mix {
            amount: 0.6,
            from: Ground::Panel
        })
    );
    assert_eq!(
        find(&family.rules, Token::Hover),
        Some(&Rule::Contrast {
            ratio: 3.0,
            on: vec![Ground::Panel]
        })
    );
    assert_eq!(
        find(&family.derived, Token::Subtle),
        Some(&Rule::Lightness(-0.3))
    );
    let c = theme.with_accent(Some(blue)).colors;
    let mix = |f: u8, a: u8| (f32::from(f) + (f32::from(a) - f32::from(f)) * 0.6).round() as u8;
    assert_eq!(
        c.accent_text,
        Color32::from_rgb(
            mix(c.panel.r(), blue.r()),
            mix(c.panel.g(), blue.g()),
            mix(c.panel.b(), blue.b())
        )
    );
    let error = Theme::from_toml("extends = 'dark'\n[accent_rules]\naccent_subtle = { mix = 0.5 }")
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with("accent_rules.accent_subtle: not a rule"),
        "{error}"
    );
}

/// A rule in `[colors]` follows the theme's own accent with none chosen, and the label and
/// fills follow it with it.
#[test]
fn a_rule_in_colors_follows_the_theme_s_own_accent() {
    let theme = Theme::from_toml(
        "extends = 'dark'\n[colors]\naccent = '#2A5DB0'\naccent_hover = { lightness = 0.06 }\n\
         accent_text = { contrast = 4.5, on = ['panel', 'sunken', 'raised'] }",
    )
    .unwrap();
    let c = &theme.colors;
    let base = Oklch::of(c.accent);
    assert!((Oklch::of(c.accent_hover).l - base.l - 0.06).abs() < 0.01);
    assert!((Oklch::of(c.accent_hover).h - base.h).abs() < 0.05);
    assert!(contrast(c.accent_text, c.panel) >= TEXT);
    // The dark theme's dark label reads on none of the blue fills, so white does.
    assert_eq!(c.text_on_accent, Color32::WHITE);
    assert_eq!(theme.check(), vec![]);
}

/// A theme file's colours for the family, as files wrote them before rules, stand while no
/// accent is chosen, and follow its base's rules once one is.
#[test]
fn a_theme_file_s_colours_stand_until_another_accent_is_chosen() {
    let theme = Theme::from_toml("extends = 'light'\n[colors]\naccent_hover = '#FF0000'").unwrap();
    assert_eq!(theme.colors.accent_hover, Color32::from_rgb(255, 0, 0));
    let green = Color32::from_rgb(0x4E, 0xA9, 0x54);
    let c = theme.with_accent(Some(green)).colors;
    let light = Theme::builtin(Builtin::Light)
        .with_accent(Some(green))
        .colors;
    assert_eq!(c, light);
    // The light theme's pressed fill is lighter than its accent, the dark theme's darker.
    assert!(Oklch::of(c.accent_pressed).l > Oklch::of(c.accent).l);
    let dark = Theme::builtin(Builtin::Dark)
        .with_accent(Some(green))
        .colors;
    assert!(Oklch::of(dark.accent_pressed).l < Oklch::of(dark.accent).l);
}

/// A full theme that extends none and has no rules takes the dark theme's on a dark panel and
/// the light theme's on a light one, for the six every theme draws from the accent; the
/// slider's handle keeps its colour.
#[test]
fn a_theme_with_no_rules_takes_the_fallback_s() {
    let rose = Color32::from_rgb(0xDB, 0x66, 0x86);
    for which in [Builtin::Dark, Builtin::Light] {
        let mut table: toml::Table = which.source().parse().unwrap();
        table.remove("accent_rules");
        let alone = Theme::from_toml(&table.to_string()).unwrap();
        assert_eq!(alone.colors, Theme::builtin(which).colors);
        let c = alone.with_accent(Some(rose)).colors;
        let built_in = Theme::builtin(which).with_accent(Some(rose)).colors;
        for token in Token::ALL {
            let (got, built_in) = (token.of(&c), token.of(&built_in));
            if token.always_follows() {
                assert_eq!(got, built_in, "{}: {}", which.id(), token.name());
            } else {
                assert_eq!(
                    got,
                    token.of(&Theme::builtin(which).colors),
                    "{}: {}",
                    which.id(),
                    token.name()
                );
            }
        }
    }
    // A light theme of its own, grey over the light theme's panel: the light theme's rules.
    let mut table: toml::Table = Builtin::Grey.source().parse().unwrap();
    table.remove("accent_rules");
    table["colors"]["panel"] = toml::Value::String("#E0E0E0".to_owned());
    let c = Theme::from_toml(&table.to_string())
        .unwrap()
        .with_accent(Some(rose))
        .colors;
    assert!(Oklch::of(c.accent_pressed).l > Oklch::of(c.accent).l);
}

/// A rule that cannot be read is refused, the error naming the token and what is wrong.
#[test]
fn a_rule_that_cannot_be_read_names_its_token() {
    for (file, token, says) in [
        (
            "[colors]\naccent_hover = { lighter = 0.1 }",
            "colors.accent_hover",
            "not a rule: write",
        ),
        (
            "[colors]\naccent_hover = { lightness = 2.0 }",
            "colors.accent_hover",
            "`lightness` must be a number from -1 to 1",
        ),
        (
            "[colors]\naccent_hover = { lightness = 'up' }",
            "colors.accent_hover",
            "`lightness` must be",
        ),
        (
            "[colors]\naccent_subtle = { mix = 1.5, from = 'panel' }",
            "colors.accent_subtle",
            "`mix` must be a number from 0 to 1",
        ),
        (
            "[colors]\naccent_subtle = { mix = 0.2, from = 'accent' }",
            "colors.accent_subtle",
            "`from` must name a surface",
        ),
        (
            "[colors]\naccent_subtle = { mix = 0.2 }",
            "colors.accent_subtle",
            "not a rule: write",
        ),
        (
            "[colors]\naccent_text = { contrast = 4.5, on = [] }",
            "colors.accent_text",
            "`on` must list each surface",
        ),
        (
            "[colors]\naccent_text = { contrast = 4.5, on = ['panel', 'accent_hover'] }",
            "colors.accent_text",
            "`on` must list each surface",
        ),
        (
            "[colors]\nfocus_ring = { contrast = 30, on = ['panel'] }",
            "colors.focus_ring",
            "`contrast` must be a ratio from 1 to 21",
        ),
        (
            "[colors]\npanel = { lightness = 0.1 }",
            "colors.panel",
            "only the accent's variants take a rule",
        ),
        (
            "[colors]\ntext_on_accent = { contrast = 4.5, on = ['panel'] }",
            "colors.text_on_accent",
            "only the accent's variants take a rule",
        ),
        (
            "[accent_rules]\npanel = { lightness = 0.1 }",
            "accent_rules.panel",
            "not one of the accent's variants",
        ),
        (
            "[accent_rules]\naccent_hover = '#FF0000'",
            "accent_rules.accent_hover",
            "a rule is a table",
        ),
        ("accent_rules = 'none'", "accent_rules", "must be a table"),
    ] {
        let error = Theme::from_toml(&format!("extends = 'dark'\n{file}"))
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with(&format!("{token}: ")) && error.contains(says),
            "{file}: {error}"
        );
    }
}

/// Every surface a rule may name is read from its own token.
#[test]
fn every_surface_is_read_from_its_token() {
    let theme = Theme::builtin(Builtin::Light);
    for surface in Ground::ALL {
        let (_, colour) = theme
            .named_colors()
            .into_iter()
            .find(|(name, _)| *name == surface.name())
            .unwrap();
        assert_eq!(surface.of(&theme.colors), colour, "{}", surface.name());
    }
    for token in Token::ALL {
        let (_, colour) = theme
            .named_colors()
            .into_iter()
            .find(|(name, _)| *name == token.name())
            .unwrap();
        assert_eq!(token.of(&theme.colors), colour, "{}", token.name());
    }
}

/// What `token`'s rule mixes in `which` from `accent`, before it is moved apart.
fn mixed(which: Builtin, token: Token, accent: Color32) -> Color32 {
    let theme = Theme::builtin(which);
    let rule = find(&theme.family.rules, token).expect("a rule");
    assert!(matches!(rule, Rule::Mix { .. }), "{rule:?}");
    rule.colour(accent, &theme.colors)
}

/// Text reads on `selection` whatever the accent: a white one mixed over the dark theme's
/// panel would leave it under 4.5:1, so the band is darkened, towards the panel.
#[test]
fn text_reads_on_the_selection() {
    let mixed = mixed(Builtin::Dark, Token::Selection, Color32::WHITE);
    let c = Theme::builtin(Builtin::Dark)
        .with_accent(Some(Color32::WHITE))
        .colors;
    assert!(contrast(c.text, mixed) < TEXT, "{}", write_rgb(mixed));
    assert!(
        contrast(c.text, c.selection) >= TEXT,
        "{}",
        write_rgb(c.selection)
    );
    assert!(Oklch::of(c.selection).l < Oklch::of(mixed).l);
    for ground in [c.panel, c.sunken] {
        assert!(contrast(c.selection, ground) >= BANDS);
    }
}

/// `selection` shows on the panel and `sunken`: a black accent mixed over the high-contrast
/// theme's black panel is black, so the band is lightened, its text still at 7:1.
#[test]
fn the_selection_shows_on_its_grounds() {
    let black = Color32::BLACK;
    let mixed = mixed(Builtin::HighContrast, Token::Selection, black);
    let c = Theme::builtin(Builtin::HighContrast)
        .with_accent(Some(black))
        .colors;
    assert!(contrast(mixed, c.panel) < BANDS, "{}", write_rgb(mixed));
    for ground in [c.panel, c.sunken] {
        assert!(
            contrast(c.selection, ground) >= BANDS,
            "{}",
            write_rgb(c.selection)
        );
    }
    assert!(contrast(c.text, c.selection) >= TEXT_AAA);
}

/// `accent_subtle` shows where it is drawn, on `raised` and, at the peek band's strength, on
/// the panel: a black accent mixed over the high-contrast theme's black panel is black, so the
/// band is lightened.
#[test]
fn the_subtle_band_shows_on_its_grounds() {
    let black = Color32::BLACK;
    let mixed = mixed(Builtin::HighContrast, Token::Subtle, black);
    let c = Theme::builtin(Builtin::HighContrast)
        .with_accent(Some(black))
        .colors;
    assert!(contrast(mixed, c.panel) < BANDS, "{}", write_rgb(mixed));
    for (ground, opacity) in [(c.raised, 1.0), (c.panel, PEEK)] {
        let drawn = ground.blend(c.accent_subtle.gamma_multiply(opacity));
        assert!(
            contrast(drawn, ground) >= BANDS,
            "{}",
            write_rgb(c.accent_subtle)
        );
    }
}

/// A band whose mix already passes the theme's checks is the mix, whichever accent: every
/// swatch's, but where it fails.
#[test]
fn a_band_that_passes_is_kept_as_mixed() {
    for which in Builtin::ALL {
        for accent in accents() {
            let theme = Theme::builtin(which).with_accent(Some(accent));
            for token in [Token::Selection, Token::Subtle] {
                let mixed = mixed(which, token, accent);
                let mut plain = theme.clone();
                *token.slot(&mut plain.colors) = mixed;
                let fails = plain.check().iter().any(|issue| {
                    matches!(issue, Issue::Contrast { token: t, against, .. }
                        if *t == token.name() || *against == token.name())
                });
                if !fails {
                    assert_eq!(
                        token.of(&theme.colors),
                        mixed,
                        "{} with {}: {}",
                        which.id(),
                        write_rgb(accent),
                        token.name()
                    );
                }
            }
        }
    }
}

/// Text on `selection` is held to the ratio the theme's check holds it to: 7:1 in a theme
/// extending the high-contrast one, 4.5:1 in one extending the dark theme.
#[test]
fn the_selection_s_text_follows_the_theme_s_ratio() {
    let rule = "[accent_rules]\nselection = { mix = 0.6, from = 'panel' }";
    for (base, ratio) in [("high-contrast", TEXT_AAA), ("dark", TEXT)] {
        let theme = Theme::from_toml(&format!("extends = '{base}'\n{rule}"))
            .unwrap()
            .with_accent(Some(Color32::WHITE));
        let c = &theme.colors;
        let reads = contrast(c.text, c.selection);
        assert!(reads >= ratio, "{base}: {reads:.2}");
        assert!(
            reads < ratio + 0.5,
            "{base}: moved further than it needs, {reads:.2}"
        );
        assert_eq!(theme.check(), vec![], "{base}");
    }
}

/// An accent as grey as a neutral text colour still gives an `accent_text` apart from them,
/// in High contrast, where the chosen tab's panel and `sunken` are both black; and no
/// built-in theme's own accent_text moves for the rule.
#[test]
fn accent_text_keeps_apart_from_the_neutral_text_colours() {
    let theme = Theme::builtin(Builtin::HighContrast).with_accent(Some(Color32::from_gray(0xD9)));
    let c = &theme.colors;
    assert_ne!(c.accent_text, c.text_secondary);
    for (token, against, distance) in text_distances(c) {
        assert!(distance >= TEXT_APART, "{token} {against}: {distance:.3}");
    }
    assert!(contrast(c.accent_text, c.panel) >= TEXT_AAA);
    for which in Builtin::ALL {
        let own = Theme::builtin(which);
        assert_eq!(own.clone().with_accent(None), own, "{}", which.id());
        let rule_free = text_distances(&own.colors);
        assert!(
            rule_free.iter().all(|d| d.2 >= TEXT_APART),
            "{}",
            which.id()
        );
    }
}

/// A theme whose `accent_text` is a neutral text colour is told so by its check.
#[test]
fn a_theme_with_accent_text_as_its_neutral_text_fails_its_check() {
    let mut theme = Theme::builtin(Builtin::Dark);
    theme.colors.accent_text = theme.colors.text_secondary;
    assert!(theme.check().iter().any(|issue| matches!(
        issue,
        Issue::Alike {
            token: "accent_text",
            against: "text_secondary",
            ..
        }
    )));
}
