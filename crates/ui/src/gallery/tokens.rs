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

//! The tokens: the theme's checks, its colours, the type, the icons, the spacing, and the
//! translation table.

use egui::{Color32, FontFamily, FontId, RichText, Sense, Stroke, Ui, vec2};

use crate::Icon;
use crate::fonts::{MEDIUM, SEMIBOLD};
use crate::i18n::{Args, Locale, Translator};
use crate::theme::{Theme, contrast};

use super::{EV, PERCENT};

/// Text that exercises the typeface: English, Ukrainian and Polish, a signed number with
/// the minus sign (U+2212) and one with the decimal comma.
const SAMPLE: &str = "Exposure · Експозиція · Ekspozycja  −1.25 EV  +0,50";

pub(super) fn checks(ui: &mut Ui, t: &Theme) {
    let issues = t.check();
    if issues.is_empty() {
        ui.label(
            RichText::new("Checks pass: contrast, the menu band (AAA in high contrast) and a neutral surround.").color(t.colors.success),
        );
    }
    for issue in issues {
        ui.label(RichText::new(issue.to_string()).color(t.colors.error));
    }
}

pub(super) fn colours(ui: &mut Ui, t: &Theme) {
    egui::Grid::new("gallery colours")
        .num_columns(4)
        .spacing(vec2(t.spacing.l, t.spacing.xs))
        .show(ui, |ui| {
            for (name, colour) in t.named_colors() {
                let (rect, _) = ui.allocate_exact_size(vec2(36.0, 18.0), Sense::hover());
                ui.painter().rect(
                    rect,
                    t.shape.radius_small,
                    colour,
                    Stroke::new(t.shape.hairline, t.colors.border),
                    egui::StrokeKind::Inside,
                );
                ui.label(name);
                let [r, g, b, a] = colour.to_srgba_unmultiplied();
                let hex = if a == 255 {
                    format!("#{r:02X}{g:02X}{b:02X}")
                } else {
                    format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
                };
                ui.label(RichText::new(hex).color(t.colors.text_secondary));
                let ratio = if a == 255 {
                    format!("{:.1}:1 on panel", contrast(colour, t.colors.panel))
                } else {
                    String::new()
                };
                ui.label(RichText::new(ratio).color(t.colors.text_secondary));
                ui.end_row();
            }
        });
}

pub(super) fn typography(ui: &mut Ui, t: &Theme) {
    let families = [
        ("Regular", FontFamily::Proportional),
        ("Medium", FontFamily::Name(MEDIUM.into())),
        ("SemiBold", FontFamily::Name(SEMIBOLD.into())),
    ];
    for (name, size) in [
        ("heading", t.text.heading),
        ("title", t.text.title),
        ("section title", t.text.section_title),
        ("body", t.text.body),
        ("small", t.text.small),
        ("caption", t.text.caption),
    ] {
        for (weight, family) in &families {
            ui.horizontal(|ui| {
                ui.add_sized(
                    vec2(150.0, t.sizes.row),
                    egui::Label::new(
                        RichText::new(format!("{name} {size} {weight}"))
                            .color(t.colors.text_secondary),
                    ),
                );
                ui.label(RichText::new(SAMPLE).font(FontId::new(size, family.clone())));
            });
        }
    }
}

pub(super) fn icons(ui: &mut Ui, t: &Theme) {
    egui::Grid::new("gallery icons")
        .num_columns(6)
        .spacing(vec2(t.spacing.l, t.spacing.s))
        .show(ui, |ui| {
            for (i, icon) in Icon::ALL.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    for (scale, colour) in [(1.0, t.colors.text), (2.0, t.colors.accent_text)] {
                        let side = icon.size() * scale;
                        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                        icon.paint(ui.painter(), rect, colour);
                    }
                    ui.label(RichText::new(icon.name()).color(t.colors.text_secondary));
                });
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
}

pub(super) fn spacing(ui: &mut Ui, t: &Theme) {
    let s = &t.spacing;
    for (name, value) in [
        ("xxs", s.xxs),
        ("xs", s.xs),
        ("s", s.s),
        ("m", s.m),
        ("l", s.l),
        ("xl", s.xl),
        ("xxl", s.xxl),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(60.0, t.sizes.control),
                egui::Label::new(
                    RichText::new(format!("{name} {value}")).color(t.colors.text_secondary),
                ),
            );
            let (rect, _) = ui.allocate_exact_size(vec2(value, 12.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, t.colors.accent_text);
        });
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("photo surround").color(t.colors.text_secondary));
        let (rect, _) = ui.allocate_exact_size(vec2(120.0, 40.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, t.shape.radius, t.colors.photo_surround);
        ui.painter().rect_filled(
            rect.shrink2(vec2(30.0, 8.0)),
            0.0,
            Color32::from_rgb(0x9A, 0x84, 0x6B),
        );
    });
}

/// A row of the translation table: its name, and how to make its text in a locale.
type Sample<'a> = (&'a str, &'a dyn Fn(&Translator) -> String);

/// Sample messages and numbers in every locale, side by side.
pub(super) fn translation(ui: &mut Ui, t: &Theme, translators: &[Translator]) {
    let count = |translator: &Translator, n: f64| {
        let mut args = Args::new();
        args.set("count", n);
        translator.text_with("photo-count", Some(&args))
    };
    // A value with its unit, as a slider writes it at rest.
    let with_unit = |tr: &Translator, unit: &str, value: f64, decimals: usize, signed: bool| {
        let mut args = Args::new();
        args.set("value", tr.format_number(value, decimals, signed));
        tr.text_with(unit, Some(&args))
    };
    let samples: [Sample; 12] = [
        ("tab-base", &|tr| tr.text("tab-base")),
        ("action-copy-edit", &|tr| tr.text("action-copy-edit")),
        ("theme-high-contrast", &|tr| tr.text("theme-high-contrast")),
        ("photo-count 1", &|tr| count(tr, 1.0)),
        ("photo-count 3", &|tr| count(tr, 3.0)),
        ("photo-count 5", &|tr| count(tr, 5.0)),
        ("photo-count 1.5", &|tr| count(tr, 1.5)),
        ("photo-count 12345", &|tr| count(tr, 12345.0)),
        ("value −1.25", &|tr| tr.format_number(-1.25, 2, true)),
        ("value 5600 K", &|tr| tr.format_number(5600.0, 0, false)),
        ("unit-ev-value 0, signed", &|tr| {
            with_unit(tr, EV, 0.0, 2, true)
        }),
        ("unit-percent-value 25", &|tr| {
            with_unit(tr, PERCENT, 25.0, 2, false)
        }),
    ];
    let shown: Vec<&Translator> = translators
        .iter()
        .filter(|tr| tr.locale() != Locale::Pseudo)
        .collect();
    egui::Grid::new("gallery translation")
        .num_columns(1 + shown.len())
        .spacing(vec2(t.spacing.l, t.spacing.xs))
        .show(ui, |ui| {
            ui.label("");
            for tr in &shown {
                ui.label(RichText::new(tr.locale().id()).color(t.colors.text_secondary));
            }
            ui.end_row();
            for (name, sample) in samples {
                ui.label(RichText::new(name).color(t.colors.text_secondary));
                for tr in &shown {
                    ui.label(sample(tr));
                }
                ui.end_row();
            }
        });
    if let Some(pseudo) = translators.iter().find(|tr| tr.locale() == Locale::Pseudo) {
        ui.add_space(t.spacing.s);
        ui.label(RichText::new("Pseudo-locale").color(t.colors.text_secondary));
        for text in [
            pseudo.text("action-copy-edit"),
            pseudo.text("slider-keep"),
            count(pseudo, 12.0),
        ] {
            ui.label(text);
        }
    }
}
