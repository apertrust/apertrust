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

//! The accent's family (`docs/gui.md`, The accent's family): the colours a theme draws from
//! its accent, a primary button's under the pointer and pressed, accent text, the band behind
//! something selected, the focus ring and the rest, each a colour or a rule that derives it
//! from the accent, and the one label on the button's three fills.
//!
//! A rule is one of three, and names only the accent and the theme's surfaces, so there is
//! one order to follow: `{ lightness = 0.05 }`, the accent lighter or darker in OKLCH;
//! `{ mix = 0.25, from = "panel" }`, a surface a quarter of the way to the accent; and
//! `{ contrast = 4.5, on = ["panel"] }`, the accent made lighter or darker as little as
//! brings it to that contrast on each surface. `[colors]` may give a token a rule, followed
//! whatever the accent; `[accent_rules]` gives the rules a colour follows once Settings
//! chooses another accent ([`Theme::with_accent`]). A band a mix makes is then moved apart
//! from its grounds, and under readable text (`Band`); and `accent_text` is moved
//! apart from the neutral text colours ([`text_apart`]).

use std::sync::LazyLock;

use egui::Color32;

use super::oklch::Oklch;
use super::{BANDS, Builtin, Colors, PEEK, TEXT, TEXT_APART, Theme, ThemeError, contrast};

/// The accents Settings offers in place of a theme's own, after the theme's own as its
/// default, each with the id its name's words follow (`accent-<id>`): blue, teal, green,
/// purple and rose at about the dark theme's amber's lightness in OKLCH. Every built-in
/// theme passes its checks with each of them (the tests).
pub const OFFERED_ACCENTS: [(&str, Color32); 5] = [
    ("blue", Color32::from_rgb(0x4C, 0x94, 0xEC)),
    ("teal", Color32::from_rgb(0x00, 0xA8, 0xA2)),
    ("green", Color32::from_rgb(0x4E, 0xA9, 0x54)),
    ("purple", Color32::from_rgb(0xA1, 0x7A, 0xDF)),
    ("rose", Color32::from_rgb(0xDB, 0x66, 0x86)),
];

impl Theme {
    /// This theme with `accent` as its accent in place of its own, opaque, or as it was
    /// authored for None. The family follows it: a token `[colors]` derives by its rule, a
    /// colour by the theme's `[accent_rules]`, else by the built-in dark or light theme's,
    /// as its panel is dark or light, for the six every theme draws from the accent; a band a
    /// mix makes is moved apart from its grounds and under readable text, `accent_text` apart
    /// from the neutral text colours; the label on a
    /// primary button is whichever of the theme's own, white and black reads on its three
    /// fills with the fills moved least, all three together. [`Theme::check`] checks what
    /// comes out.
    pub fn with_accent(mut self, accent: Option<Color32>) -> Theme {
        let text = self.text_ratio();
        self.family.resolve(&mut self.colors, accent, text);
        self
    }
}

/// How a theme's accent's family is made, kept with the theme so that another accent, or
/// none, makes it again from what the theme file says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Family {
    /// `[colors]`'s rules, followed whatever the accent.
    derived: Vec<(Token, Rule)>,
    /// `[accent_rules]`: the rules a colour in `[colors]` follows once Settings chooses
    /// another accent.
    rules: Vec<(Token, Rule)>,
    /// The family as `[colors]` writes it, a token with a rule black until it is made.
    authored: Authored,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Authored {
    accent: Color32,
    label: Color32,
    tokens: [Color32; Token::ALL.len()],
}

impl Family {
    /// Takes the family's rules out of a theme's table, merged with the theme it extends:
    /// `[accent_rules]` whole, and each rule in `[colors]`, a placeholder left in its place
    /// until [`Family::resolve`] makes it. An error names the token.
    pub(super) fn take(table: &mut toml::Table) -> Result<Family, ThemeError> {
        let mut family = Family::default();
        if let Some(rules) = table.remove("accent_rules") {
            let toml::Value::Table(rules) = rules else {
                return Err(wrong(
                    "accent_rules",
                    "must be a table of the accent's variants' rules",
                ));
            };
            for (name, value) in rules {
                let path = format!("accent_rules.{name}");
                let token = Token::named(&name).ok_or_else(|| wrong(&path, &not_a_variant()))?;
                family.rules.push((token, Rule::read(&path, &value)?));
            }
        }
        if let Some(toml::Value::Table(colors)) = table.get_mut("colors") {
            for (name, value) in colors.iter_mut() {
                if !value.is_table() {
                    continue;
                }
                let path = format!("colors.{name}");
                let token = Token::named(name).ok_or_else(|| {
                    wrong(
                        &path,
                        "takes a colour, #RRGGBB or #RRGGBBAA: only the accent's variants take a rule",
                    )
                })?;
                family.derived.push((token, Rule::read(&path, value)?));
                *value = toml::Value::String("#000000".to_owned());
            }
        }
        Ok(family)
    }

    /// Keeps the family as `colors`, read from the theme file, writes it.
    pub(super) fn authored(self, colors: &Colors) -> Family {
        Family {
            authored: Authored {
                accent: colors.accent,
                label: colors.text_on_accent,
                tokens: Token::ALL.map(|token| token.of(colors)),
            },
            ..self
        }
    }

    /// Makes the family in `c` from `accent`, or from the theme's own for None: the colours
    /// as written, then each rule `[colors]` gives, and for another accent the rest by
    /// `[accent_rules]` or the fallback's, a band a mix makes kept apart with text at `text`
    /// on it. Then the label and the three fills, where any of them was made.
    fn resolve(&self, c: &mut Colors, accent: Option<Color32>, text: f32) {
        let authored = &self.authored;
        c.accent = authored.accent;
        c.text_on_accent = authored.label;
        for (token, colour) in Token::ALL.into_iter().zip(authored.tokens) {
            *token.slot(c) = colour;
        }
        let chosen = accent.map(|a| Color32::from_rgb(a.r(), a.g(), a.b()));
        // A theme's own rule first, then for another accent its `[accent_rules]`' and the
        // fallback's.
        let others: [&[(Token, Rule)]; 2] = match chosen {
            Some(_) => [self.rules.as_slice(), fallback(c)],
            None => [&[], &[]],
        };
        let rule = |token: Token| {
            [self.derived.as_slice()]
                .into_iter()
                .chain(others)
                .find_map(|rules| find(rules, token))
        };
        let base = chosen.unwrap_or(authored.accent);
        for token in Token::ALL {
            if let Some(rule) = rule(token)
                && !token.is_fill()
            {
                let colour = rule.colour(base, c);
                *token.slot(c) = match (rule, token.band()) {
                    (Rule::Mix { .. }, Some(band)) => band.apart(colour, c, text),
                    _ if token == Token::Text && chosen.is_some() => {
                        text_apart(colour, c, text, Oklch::of(authored.accent).h)
                    }
                    _ => colour,
                };
            }
        }
        let (hover, pressed) = (rule(Token::Hover), rule(Token::Pressed));
        if chosen.is_none() && hover.is_none() && pressed.is_none() {
            return;
        }
        let fill = |rule: Option<&Rule>, colour: Color32| match rule {
            Some(rule) => rule.oklch(base, c),
            None => Oklch::of(colour),
        };
        let fills = [
            Oklch::of(base),
            fill(hover, c.accent_hover),
            fill(pressed, c.accent_pressed),
        ];
        let (label, [accent, hover, pressed]) = readable(authored.label, fills);
        c.text_on_accent = label;
        c.accent = accent;
        c.accent_hover = hover;
        c.accent_pressed = pressed;
    }
}

/// The fallback's rules for a theme with none of its own: the built-in dark theme's on a dark
/// panel, the light theme's on a light one, for the six every theme draws from the accent.
fn fallback(c: &Colors) -> &'static [(Token, Rule)] {
    static RULES: LazyLock<[Vec<(Token, Rule)>; 2]> = LazyLock::new(|| {
        [Builtin::Dark, Builtin::Light].map(|which| {
            let mut table = which
                .source()
                .parse()
                .expect("the built-in themes parse; tested");
            let family = Family::take(&mut table).expect("their rules read; tested");
            family
                .rules
                .into_iter()
                .filter(|(token, _)| token.always_follows())
                .collect()
        })
    });
    let dark = contrast(c.panel, Color32::WHITE) > contrast(c.panel, Color32::BLACK);
    &RULES[usize::from(!dark)]
}

fn find(rules: &[(Token, Rule)], token: Token) -> Option<&Rule> {
    rules
        .iter()
        .find(|(t, _)| *t == token)
        .map(|(_, rule)| rule)
}

/// The steps the fills and a contrast rule move the lightness in, as fine as a step of an
/// 8-bit channel, at most from one end of lightness to the other.
const STEP: f32 = 0.0025;
const STEPS: u16 = 400;

/// The darkest a primary button's fill goes: under it every lightness shows as black or as
/// one of the first three 8-bit greys, at 0.07 to 0.1, so fills a step of 0.05 apart there
/// would run together.
const DARKEST: f32 = 0.1;

/// One label for a primary button's three fills, at rest, under the pointer and pressed: the
/// theme's own where it reads 4.5:1 on all three, else whichever of it, white and black reads
/// on them with the fills moved least, all three by the same lightness, so they keep their
/// steps apart. The fills first come within [`DARKEST`] and white together, so a step past
/// white or into black is not lost.
fn readable(own: Color32, fills: [Oklch; 3]) -> (Color32, [Color32; 3]) {
    let low = fills.iter().map(|f| f.l).fold(f32::INFINITY, f32::min);
    let high = fills.iter().map(|f| f.l).fold(f32::NEG_INFINITY, f32::max);
    let into = if high > 1.0 {
        1.0 - high
    } else if low < DARKEST {
        DARKEST - low
    } else {
        0.0
    };
    let room = DARKEST - (low + into)..=1.0 - (high + into);
    let shown = |by: f32| fills.map(|f| f.lighter(into + by).to_srgb());
    let least_move = |label: Color32| {
        (0..=STEPS).find_map(|k| {
            let by = f32::from(k) * STEP;
            [by, -by].into_iter().find(|by| {
                room.contains(by)
                    && shown(*by)
                        .iter()
                        .all(|&fill| contrast(fill.blend(label), fill) >= TEXT)
            })
        })
    };
    let best = [own, Color32::WHITE, Color32::BLACK]
        .into_iter()
        .filter_map(|label| Some((label, least_move(label)?)))
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    let (label, by) = best.unwrap_or((own, 0.0));
    (label, shown(by))
}

/// A band of the family drawn behind something, which [`Theme::check`] holds [`BANDS`] apart
/// from the grounds it is drawn on: `selection` behind selected text and a list's chosen
/// fact, with `text` on it, on the panel and `sunken`; `accent_subtle` behind something
/// chosen, a Toolbar tile and the path-variables list's row on `raised`, a header's peek band
/// on the panel, drawn there at [`PEEK`].
struct Band {
    /// The grounds it is drawn on, each with the opacity it is drawn at there.
    on: [(Ground, f32); 2],
    text: bool,
}

impl Band {
    /// `mixed` as it is where it meets the band's checks, else moved lighter or darker as
    /// little as does, the way with more to spare where both do at once, `text` the ratio
    /// text holds on it; as mixed where no lightness does.
    fn apart(&self, mixed: Color32, c: &Colors, text: f32) -> Color32 {
        let grounds = self.on.map(|(ground, opacity)| (ground.of(c), opacity));
        let apart = |band: Color32| {
            grounds.map(|(g, opacity)| contrast(g.blend(band.gamma_multiply(opacity)), g))
        };
        let reads = |band: Color32| contrast(band.blend(c.text), band);
        let meets = |band: Color32| {
            apart(band).iter().all(|&r| r >= BANDS) && (!self.text || reads(band) >= text)
        };
        if meets(mixed) {
            return mixed;
        }
        // How near the nearest check is to failing, 1 where it just passes.
        let spare = |band: Color32| {
            let text = self.text.then(|| reads(band) / text);
            apart(band)
                .map(|r| r / BANDS)
                .into_iter()
                .chain(text)
                .fold(f32::INFINITY, f32::min)
        };
        nearest(Oklch::of(mixed), meets, spare).unwrap_or(mixed)
    }
}

/// The grounds `accent_text` is drawn on, which [`Theme::check`] holds to the text ratio: the
/// Tools panel's chosen tab on `panel`, a toggle that is on on `surface` and `sunken`, and
/// Settings' page shown on `raised`.
const TEXT_GROUNDS: [Ground; 4] = [
    Ground::Panel,
    Ground::Surface,
    Ground::Sunken,
    Ground::Raised,
];

/// The neutral text colours `accent_text` is told apart from: what the marks it draws, a
/// chosen tab and a toggle that is on, stand beside at rest and under the pointer.
fn neutral_text(c: &Colors) -> [(&'static str, Color32); 3] {
    [
        ("text_secondary", c.text_secondary),
        ("text", c.text),
        ("text_strong", c.text_strong),
    ]
}

/// `accent_text` as it is where it is [`TEXT_APART`] from each neutral text colour, else
/// moved lighter or darker as little as is, the way with more to spare where both do at once.
/// It keeps on each of [`TEXT_GROUNDS`] the contrast it had, up to `text`, so that the move
/// never costs it its readability. Where no lightness does, as for a grey among the neutral
/// text colours, which no lightness tells apart where they stand close and the text ratio
/// leaves little room, it gains chroma, [`CHROMA_STEP`] at a time, in its own hue or, a grey
/// having none, in `grey_hue`, the theme's accent's; as it is where nothing does.
fn text_apart(colour: Color32, c: &Colors, text: f32, grey_hue: f32) -> Color32 {
    let neutrals = neutral_text(c);
    let apart = |colour: Color32| {
        neutrals.map(|(_, neutral)| Oklch::of(colour).distance(Oklch::of(neutral)))
    };
    let grounds = TEXT_GROUNDS.map(|ground| ground.of(c));
    let reads = |colour: Color32| grounds.map(|g| contrast(g, colour));
    let needs = reads(colour).map(|r| r.min(text));
    let meets = |colour: Color32| {
        apart(colour).iter().all(|&d| d >= TEXT_APART)
            && reads(colour).iter().zip(needs).all(|(&r, need)| r >= need)
    };
    if meets(colour) {
        return colour;
    }
    let spare = |colour: Color32| {
        let reads = reads(colour)
            .into_iter()
            .zip(needs)
            .map(|(r, need)| r / need);
        apart(colour)
            .map(|d| d / TEXT_APART)
            .into_iter()
            .chain(reads)
            .fold(f32::INFINITY, f32::min)
    };
    let start = Oklch::of(colour);
    let hue = if start.c < GREY { grey_hue } else { start.h };
    (0..=MAX_CHROMA_STEPS)
        .find_map(|k| {
            let c = start.c + f32::from(k) * CHROMA_STEP;
            nearest(Oklch { c, h: hue, ..start }, meets, spare)
        })
        .unwrap_or(colour)
}

/// The chroma below which a colour counts as a grey, with no hue of its own to keep.
const GREY: f32 = 0.01;
/// The chroma [`text_apart`] adds at a time, and how many times at most: up to 0.2, more than
/// any colour in sRGB's gamut but a few saturated primaries has.
const CHROMA_STEP: f32 = 0.01;
const MAX_CHROMA_STEPS: u8 = 20;

/// The pairs [`Theme::check`] holds `accent_text` to apart from the neutral text colours, as
/// `(token, against, distance)` with [`TEXT_APART`] their minimum.
pub(super) fn text_distances(c: &Colors) -> [(&'static str, &'static str, f32); 3] {
    let accent = Oklch::of(c.accent_text);
    neutral_text(c)
        .map(|(name, neutral)| ("accent_text", name, accent.distance(Oklch::of(neutral))))
}

/// The pairs [`Theme::check`] holds the accent's bands to, as `(token, colour, against,
/// ground, minimum)`: each band as it is drawn on each of its grounds, [`BANDS`] apart, and
/// `text` on a band that holds text, at [`TEXT`], which the check raises to the theme's ratio.
pub(super) fn band_checks(
    c: &Colors,
) -> impl Iterator<Item = (&'static str, Color32, &'static str, Color32, f32)> + '_ {
    Token::ALL.into_iter().flat_map(move |token| {
        let colour = token.of(c);
        token.band().into_iter().flat_map(move |band| {
            let text = band
                .text
                .then_some(("text", c.text, token.name(), colour, TEXT));
            text.into_iter().chain(band.on.map(|(ground, opacity)| {
                (
                    token.name(),
                    colour.gamma_multiply(opacity),
                    ground.name(),
                    ground.of(c),
                    BANDS,
                )
            }))
        })
    })
}

/// The accent's variants: the tokens a theme may derive from its accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Hover,
    Pressed,
    Text,
    Subtle,
    FocusRing,
    Selection,
    HandleActive,
    KeptMarker,
}

impl Token {
    const ALL: [Token; 8] = [
        Token::Hover,
        Token::Pressed,
        Token::Text,
        Token::Subtle,
        Token::FocusRing,
        Token::Selection,
        Token::HandleActive,
        Token::KeptMarker,
    ];

    fn name(self) -> &'static str {
        match self {
            Token::Hover => "accent_hover",
            Token::Pressed => "accent_pressed",
            Token::Text => "accent_text",
            Token::Subtle => "accent_subtle",
            Token::FocusRing => "focus_ring",
            Token::Selection => "selection",
            Token::HandleActive => "slider_handle_active",
            Token::KeptMarker => "kept_marker",
        }
    }

    fn named(name: &str) -> Option<Token> {
        Token::ALL.into_iter().find(|t| t.name() == name)
    }

    /// Whether every theme draws it from the accent, so the fallback's rule takes the place
    /// of a colour with none of the theme's own: all but the slider's handle while dragged and
    /// the kept marker, which only some themes draw in the accent.
    fn always_follows(self) -> bool {
        !matches!(self, Token::HandleActive | Token::KeptMarker)
    }

    /// A primary button's fill under the pointer or pressed, made with the label.
    fn is_fill(self) -> bool {
        matches!(self, Token::Hover | Token::Pressed)
    }

    /// The band it is, if it is one.
    fn band(self) -> Option<Band> {
        match self {
            Token::Selection => Some(Band {
                on: [(Ground::Panel, 1.0), (Ground::Sunken, 1.0)],
                text: true,
            }),
            Token::Subtle => Some(Band {
                on: [(Ground::Raised, 1.0), (Ground::Panel, PEEK)],
                text: false,
            }),
            Token::Hover
            | Token::Pressed
            | Token::Text
            | Token::FocusRing
            | Token::HandleActive
            | Token::KeptMarker => None,
        }
    }

    fn of(self, c: &Colors) -> Color32 {
        match self {
            Token::Hover => c.accent_hover,
            Token::Pressed => c.accent_pressed,
            Token::Text => c.accent_text,
            Token::Subtle => c.accent_subtle,
            Token::FocusRing => c.focus_ring,
            Token::Selection => c.selection,
            Token::HandleActive => c.slider_handle_active,
            Token::KeptMarker => c.kept_marker,
        }
    }

    fn slot(self, c: &mut Colors) -> &mut Color32 {
        match self {
            Token::Hover => &mut c.accent_hover,
            Token::Pressed => &mut c.accent_pressed,
            Token::Text => &mut c.accent_text,
            Token::Subtle => &mut c.accent_subtle,
            Token::FocusRing => &mut c.focus_ring,
            Token::Selection => &mut c.selection,
            Token::HandleActive => &mut c.slider_handle_active,
            Token::KeptMarker => &mut c.kept_marker,
        }
    }
}

/// The surfaces a rule may name, the grounds and plates the family is drawn on, none of
/// them derived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    Surface,
    Panel,
    Raised,
    Sunken,
    SunkenHover,
    Hover,
    MenuHover,
    ListChosen,
    Button,
    ButtonHover,
    ButtonPressed,
}

impl Ground {
    const ALL: [Ground; 11] = [
        Ground::Surface,
        Ground::Panel,
        Ground::Raised,
        Ground::Sunken,
        Ground::SunkenHover,
        Ground::Hover,
        Ground::MenuHover,
        Ground::ListChosen,
        Ground::Button,
        Ground::ButtonHover,
        Ground::ButtonPressed,
    ];

    fn name(self) -> &'static str {
        match self {
            Ground::Surface => "surface",
            Ground::Panel => "panel",
            Ground::Raised => "raised",
            Ground::Sunken => "sunken",
            Ground::SunkenHover => "sunken_hover",
            Ground::Hover => "hover",
            Ground::MenuHover => "menu_hover",
            Ground::ListChosen => "list_chosen",
            Ground::Button => "button",
            Ground::ButtonHover => "button_hover",
            Ground::ButtonPressed => "button_pressed",
        }
    }

    fn of(self, c: &Colors) -> Color32 {
        match self {
            Ground::Surface => c.surface,
            Ground::Panel => c.panel,
            Ground::Raised => c.raised,
            Ground::Sunken => c.sunken,
            Ground::SunkenHover => c.sunken_hover,
            Ground::Hover => c.hover,
            Ground::MenuHover => c.menu_hover,
            Ground::ListChosen => c.list_chosen,
            Ground::Button => c.button,
            Ground::ButtonHover => c.button_hover,
            Ground::ButtonPressed => c.button_pressed,
        }
    }

    fn named(name: &str) -> Option<Ground> {
        Ground::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// How a variant is derived from the accent.
#[derive(Clone, Debug, PartialEq)]
enum Rule {
    /// `{ lightness = 0.05 }`: the accent with its OKLCH lightness moved by so much, -1 to 1.
    Lightness(f32),
    /// `{ mix = 0.25, from = "panel" }`: a surface so far towards the accent, 0 to 1, in sRGB.
    Mix { amount: f32, from: Ground },
    /// `{ contrast = 4.5, on = ["panel"] }`: the accent made lighter or darker as little as
    /// brings it to that contrast, 1 to 21, on each surface; as near as it comes where none does.
    Contrast { ratio: f32, on: Vec<Ground> },
}

impl Rule {
    fn read(path: &str, value: &toml::Value) -> Result<Rule, ThemeError> {
        let toml::Value::Table(table) = value else {
            return Err(wrong(path, &format!("a rule is a table: {FORMS}")));
        };
        let number = |key: &str, range: std::ops::RangeInclusive<f32>, what: &str| {
            let n = match table.get(key) {
                Some(toml::Value::Float(n)) => *n as f32,
                Some(toml::Value::Integer(n)) => *n as f32,
                _ => f32::NAN,
            };
            if range.contains(&n) {
                Ok(n)
            } else {
                Err(wrong(path, &format!("`{key}` must be {what}")))
            }
        };
        let surface = |value: &toml::Value| value.as_str().and_then(Ground::named);
        let mut keys: Vec<&str> = table.keys().map(String::as_str).collect();
        keys.sort_unstable();
        match keys.as_slice() {
            ["lightness"] => Ok(Rule::Lightness(number(
                "lightness",
                -1.0..=1.0,
                "a number from -1 to 1",
            )?)),
            ["from", "mix"] => Ok(Rule::Mix {
                amount: number("mix", 0.0..=1.0, "a number from 0 to 1")?,
                from: surface(&table["from"])
                    .ok_or_else(|| wrong(path, &format!("`from` must name a {}", surfaces())))?,
            }),
            ["contrast", "on"] => Ok(Rule::Contrast {
                ratio: number("contrast", 1.0..=21.0, "a ratio from 1 to 21")?,
                on: table["on"]
                    .as_array()
                    .filter(|on| !on.is_empty())
                    .and_then(|on| on.iter().map(surface).collect::<Option<_>>())
                    .ok_or_else(|| wrong(path, &format!("`on` must list each {}", surfaces())))?,
            }),
            _ => Err(wrong(path, &format!("not a rule: write {FORMS}"))),
        }
    }

    /// The colour it makes from `accent`, on the surfaces of `c`.
    fn colour(&self, accent: Color32, c: &Colors) -> Color32 {
        match self {
            Rule::Lightness(by) => Oklch::of(accent).lighter(*by).to_srgb(),
            Rule::Mix { amount, from } => {
                let from = from.of(c);
                let mix = |f: u8, a: u8| {
                    (f32::from(f) + (f32::from(a) - f32::from(f)) * amount).round() as u8
                };
                Color32::from_rgb(
                    mix(from.r(), accent.r()),
                    mix(from.g(), accent.g()),
                    mix(from.b(), accent.b()),
                )
            }
            Rule::Contrast { ratio, on } => {
                let on: Vec<Color32> = on.iter().map(|s| s.of(c)).collect();
                reach(Oklch::of(accent), *ratio, &on)
            }
        }
    }

    /// The same as OKLCH, a lightness rule's past white or black kept, so that a primary
    /// button's fills keep their steps apart ([`readable`]).
    fn oklch(&self, accent: Color32, c: &Colors) -> Oklch {
        match self {
            Rule::Lightness(by) => Oklch::of(accent).lighter(*by),
            Rule::Mix { .. } | Rule::Contrast { .. } => Oklch::of(self.colour(accent, c)),
        }
    }
}

/// `accent` made lighter or darker as little as brings it to `ratio` on each of `on`, the way
/// that reads better where both do at once; where none does, white's or black's lightness,
/// whichever reads better.
fn reach(accent: Oklch, ratio: f32, on: &[Color32]) -> Color32 {
    let least = |colour: Color32| {
        on.iter()
            .map(|&s| contrast(s.blend(colour), s))
            .fold(f32::INFINITY, f32::min)
    };
    nearest(accent, |colour| least(colour) >= ratio, least).unwrap_or_else(|| {
        let (black, white) = (
            accent.lighter(-accent.l).to_srgb(),
            accent.lighter(1.0 - accent.l).to_srgb(),
        );
        if least(white) > least(black) {
            white
        } else {
            black
        }
    })
}

/// `start` made lighter or darker, in [`STEP`]s within black and white, as little as `meets`
/// it, the way `score` puts higher where both do at once; None where no lightness does.
fn nearest(
    start: Oklch,
    meets: impl Fn(Color32) -> bool,
    score: impl Fn(Color32) -> f32,
) -> Option<Color32> {
    (0..=STEPS).find_map(|k| {
        let by = f32::from(k) * STEP;
        [by, -by]
            .into_iter()
            .filter(|by| (0.0..=1.0).contains(&(start.l + by)))
            .map(|by| start.lighter(by).to_srgb())
            .filter(|&colour| meets(colour))
            .reduce(|a, b| if score(b) > score(a) { b } else { a })
    })
}

const FORMS: &str = "{ lightness = 0.05 }, { mix = 0.25, from = \"panel\" } or { contrast = 4.5, on = [\"panel\"] }";

fn surfaces() -> String {
    let names: Vec<&str> = Ground::ALL.into_iter().map(Ground::name).collect();
    format!("surface: {}", names.join(", "))
}

fn not_a_variant() -> String {
    let names: Vec<&str> = Token::ALL.into_iter().map(Token::name).collect();
    format!("not one of the accent's variants: {}", names.join(", "))
}

fn wrong(token: &str, reason: &str) -> ThemeError {
    ThemeError::Accent {
        token: token.to_owned(),
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests;
