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

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast;

use super::*;

fn count(t: &Translator, n: f64) -> String {
    let mut args = Args::new();
    args.set("count", n);
    t.text_with("photo-count", Some(&args))
}

#[test]
fn days_follow_each_language_with_the_year_only_where_it_is_another() {
    use chrono::{Datelike as _, NaiveDate};
    let day = |y, m, d| {
        NaiveDate::from_ymd_opt(y, m, d)
            .expect("a day")
            .num_days_from_ce()
    };
    let today = day(2026, 11, 13);
    let written = |locale, at| Translator::new(locale).format_day(at, today);
    assert_eq!(written(Locale::EnGb, day(2026, 11, 12)), "12 November");
    assert_eq!(written(Locale::EnUs, day(2026, 11, 12)), "November 12");
    assert_eq!(written(Locale::Uk, day(2026, 11, 12)), "12 листопада");
    assert_eq!(written(Locale::Pl, day(2026, 11, 12)), "12 listopada");
    assert_eq!(written(Locale::De, day(2026, 11, 12)), "12. November");
    assert_eq!(written(Locale::EnGb, day(2025, 3, 14)), "14 March 2025");
    // Days count in the local calendar, the day before one less.
    use chrono::TimeZone as _;
    let noon = |d| {
        let local = chrono::Local
            .with_ymd_and_hms(2026, 11, d, 12, 0, 0)
            .single();
        u64::try_from(local.expect("a time").timestamp_millis()).expect("after 1970")
    };
    assert_eq!(local_day(noon(13)), Some(today));
    assert_eq!(local_day(noon(12)), Some(today - 1));
}

#[test]
fn dates_and_times_follow_each_language() {
    use chrono::TimeZone as _;
    // 21 October 2026, 17:52 on the local clock, whatever the machine's zone.
    let local = chrono::Local
        .with_ymd_and_hms(2026, 10, 21, 17, 52, 30)
        .single()
        .expect("a time the local clock has");
    let at = u64::try_from(local.timestamp_millis()).expect("after 1970");
    let written = |locale| Translator::new(locale).format_date_time(at);
    assert_eq!(written(Locale::EnGb), "21/10/2026, 17:52");
    assert_eq!(written(Locale::EnUs), "10/21/2026, 5:52\u{202f}PM");
    assert_eq!(written(Locale::Uk), "21.10.2026, 17:52");
    assert_eq!(written(Locale::Pl), "21.10.2026, 17:52");
    assert_eq!(written(Locale::De), "21.10.2026, 17:52");
    assert_eq!(written(Locale::Pseudo), written(Locale::EnGb));
}

/// A camera's clock, to the second, with its weekday and its offset, and the size of a
/// file, in each language (decision 110).
#[test]
fn a_clock_s_time_and_a_size_follow_each_language() {
    let at = chrono::NaiveDate::from_ymd_opt(2026, 7, 4)
        .and_then(|day| day.and_hms_opt(8, 10, 1))
        .expect("a time");
    let long = |locale, offset| Translator::new(locale).format_long_date_time(at, offset);
    assert_eq!(
        long(Locale::EnGb, Some(60)),
        "Sat, 4 Jul 2026, 08:10:01 (+01:00)"
    );
    assert_eq!(
        long(Locale::EnGb, Some(-330)),
        "Sat, 4 Jul 2026, 08:10:01 (−05:30)"
    );
    assert_eq!(
        long(Locale::EnUs, None),
        "Sat, Jul 4, 2026, 8:10:01\u{202f}AM"
    );
    assert_eq!(
        long(Locale::Uk, None),
        "сб, 4 лип. 2026\u{202f}р., 08:10:01"
    );
    assert_eq!(long(Locale::Pl, None), "sob., 4 lip 2026, 08:10:01");
    let spoken = |locale| Translator::new(locale).format_spoken_date(at.date());
    assert_eq!(spoken(Locale::EnGb), "Saturday, 4 July 2026");
    assert_eq!(spoken(Locale::EnUs), "Saturday, July 4, 2026");
    let short = |locale| Translator::new(locale).format_date_time_to_second(at);
    assert_eq!(short(Locale::EnGb), "4 Jul 2026, 08:10:01");
    let bytes =
        |locale, size, decimals, unit| Translator::new(locale).format_bytes(size, decimals, unit);
    assert_eq!(bytes(Locale::EnGb, 32.0, 0, "mb"), "32 MB");
    assert_eq!(bytes(Locale::EnGb, 1.5, 1, "gb"), "1.5 GB");
    assert_eq!(bytes(Locale::Uk, 1.5, 1, "gb"), "1,5 ГБ");
    assert_eq!(bytes(Locale::Pl, 4.0, 1, "kb"), "4,0 kB");
    assert_eq!(bytes(Locale::De, 4.0, 1, "kb"), "4,0 kB");
}

#[test]
fn every_locale_is_an_option() {
    let options: Vec<Locale> = Locale::OPTIONS.iter().map(|(l, _)| *l).collect();
    assert_eq!(options, Locale::ALL);
}

#[test]
fn plurals_follow_each_language() {
    let en = Translator::new(Locale::EnGb);
    assert_eq!(count(&en, 1.0), "1 photo");
    assert_eq!(count(&en, 2.0), "2 photos");
    assert_eq!(count(&en, 1.5), "1.5 photos");
    let us = Translator::new(Locale::EnUs);
    assert_eq!(count(&us, 1.0), "1 photo");
    assert_eq!(count(&us, 1.5), "1.5 photos");
    let uk = Translator::new(Locale::Uk);
    assert_eq!(count(&uk, 1.0), "1 знімок");
    assert_eq!(count(&uk, 3.0), "3 знімки");
    assert_eq!(count(&uk, 5.0), "5 знімків");
    assert_eq!(count(&uk, 21.0), "21 знімок");
    assert_eq!(count(&uk, 1.5), "1,5 знімка");
    let pl = Translator::new(Locale::Pl);
    assert_eq!(count(&pl, 1.0), "1 zdjęcie");
    assert_eq!(count(&pl, 2.0), "2 zdjęcia");
    assert_eq!(count(&pl, 5.0), "5 zdjęć");
    assert_eq!(count(&pl, 22.0), "22 zdjęcia");
    assert_eq!(count(&pl, 1.5), "1,5 zdjęcia");
    let de = Translator::new(Locale::De);
    assert_eq!(count(&de, 1.0), "1 Foto");
    assert_eq!(count(&de, 2.0), "2 Fotos");
    assert_eq!(count(&de, 21.0), "21 Fotos");
    assert_eq!(count(&de, 1.5), "1,5 Fotos");
}

/// A number given with at least a decimal keeps it, in each language's numbers.
#[test]
fn a_number_with_its_decimals_keeps_them() {
    let size = |locale, value| {
        let mut args = Args::new();
        args.set("size", decimals(value, 1));
        args.set("unit", "mb");
        Translator::new(locale).text_with("job-cache-size", Some(&args))
    };
    assert_eq!(size(Locale::EnGb, 1.0), "1.0 MB");
    assert_eq!(size(Locale::EnGb, 5.0), "5.0 MB");
    assert_eq!(size(Locale::EnGb, 1.25), "1.25 MB");
    assert_eq!(size(Locale::Uk, 1.5), "1,5 МБ");
    assert_eq!(size(Locale::Pl, 1.5), "1,5 MB");
    assert_eq!(size(Locale::De, 1.5), "1,5 MB");
}

/// Crop's Custom names its terms ungrouped, as a ratio is typed, in each language, with
/// no ratio as a decimal after them.
#[test]
fn crop_s_custom_terms_are_never_grouped() {
    let custom = |locale| {
        let mut args = Args::new();
        args.set("d", 7071.0);
        args.set("n", 5000.0);
        Translator::new(locale).text_with("tool-crop-preset-aspect_ratio-custom", Some(&args))
    };
    for locale in [Locale::EnGb, Locale::Uk, Locale::Pl, Locale::De] {
        assert_eq!(custom(locale), "7071:5000", "{locale:?}");
    }
}

/// `SIGNED` writes a number as `NUMBER` does with a `+` on a positive value, zero included
/// as `format_number`'s `signed` does, a negative one with U+2212, in each language's
/// decimal separator; the Tone Equalizer's marks and readouts take it.
#[test]
fn signed_numbers_in_messages_take_a_plus_in_each_language_s_numbers() {
    let mark = |locale, zone: f32| {
        let mut args = Args::new();
        args.set("zone", zone);
        Translator::new(locale).text_with("tool-tone_equalizer-mark-zone", Some(&args))
    };
    let change = |locale, value: f32| {
        let mut args = Args::new();
        args.set("number", value);
        Translator::new(locale).text_with("tool-tone_equalizer-readout-change-ev", Some(&args))
    };
    assert_eq!(mark(Locale::EnGb, 0.5), "+0.5 EV");
    assert_eq!(mark(Locale::EnUs, 0.5), "+0.5 EV");
    assert_eq!(mark(Locale::Uk, 0.5), "+0,5 EV");
    assert_eq!(mark(Locale::Pl, 1.5), "+1,5 EV");
    assert_eq!(mark(Locale::De, 1.5), "+1,5 EV");
    assert_eq!(mark(Locale::EnGb, -6.3), "−6.3 EV");
    assert_eq!(mark(Locale::Uk, -6.3), "−6,3 EV");
    assert_eq!(mark(Locale::EnGb, 0.0), "+0.0 EV");
    assert_eq!(change(Locale::EnGb, 0.4), "Change +0.40 EV");
    assert_eq!(change(Locale::Pl, 0.4), "Zmiana +0,40 EV");
    assert_eq!(change(Locale::De, 0.4), "Änderung +0,40 EV");
    assert_eq!(change(Locale::Uk, -1.25), "Зміна −1,25 EV");
}

#[test]
fn numbers_in_messages_are_grouped_in_each_language_s_way() {
    assert_eq!(
        count(&Translator::new(Locale::EnGb), 12345.0),
        "12,345 photos"
    );
    assert_eq!(
        count(&Translator::new(Locale::EnUs), 12345.0),
        "12,345 photos"
    );
    assert_eq!(
        count(&Translator::new(Locale::Uk), 12345.0),
        "12\u{a0}345 знімків"
    );
    assert_eq!(
        count(&Translator::new(Locale::Pl), 12345.0),
        "12\u{a0}345 zdjęć"
    );
    assert_eq!(count(&Translator::new(Locale::De), 12345.0), "12.345 Fotos");
}

#[test]
fn value_fields_format_numbers_for_the_locale() {
    let en = Translator::new(Locale::EnGb);
    let uk = Translator::new(Locale::Uk);
    let pl = Translator::new(Locale::Pl);
    assert_eq!(en.format_number(-1.25, 2, true), "−1.25");
    assert_eq!(uk.format_number(-1.25, 2, true), "−1,25");
    assert_eq!(pl.format_number(0.5, 2, true), "+0,50");
    // Signed, zero is "+0.00", as C's `%+` writes it, and so is a value that rounds to
    // it, where darktable prints "−0.00" (decision 42).
    assert_eq!(en.format_number(0.0, 2, true), "+0.00");
    assert_eq!(en.format_number(-0.0004, 2, true), "+0.00");
    assert_eq!(uk.format_number(-0.0, 1, true), "+0,0");
    assert_eq!(en.format_number(0.0, 2, false), "0.00");
    assert_eq!(en.format_number(-0.001, 2, false), "0.00");
    assert_eq!(en.format_number(-0.006, 2, true), "−0.01");
    // No grouping in a value field: a temperature stays compact.
    assert_eq!(uk.format_number(5600.0, 0, false), "5600");
    assert_eq!(en.format_number(12345.0, 0, false), "12345");
    // American English writes numbers as British English does.
    let us = Translator::new(Locale::EnUs);
    assert_eq!(us.format_number(-1.25, 2, true), "−1.25");
    assert_eq!(us.format_number(12345.0, 0, false), "12345");
    assert_eq!(us.decimal_separator(), '.');
    assert_eq!(us.parse_number("1,234.5"), Some(1234.5));
}

#[test]
fn typed_numbers_are_read_in_the_locale_and_with_the_point() {
    let en = Translator::new(Locale::EnGb);
    let uk = Translator::new(Locale::Uk);
    assert_eq!(en.parse_number("1.5"), Some(1.5));
    assert_eq!(en.parse_number("−1.25 EV"), Some(-1.25));
    assert_eq!(en.parse_number("1,234.5"), Some(1234.5));
    assert_eq!(en.parse_number("+12%"), Some(12.0));
    assert_eq!(uk.parse_number("1,5"), Some(1.5));
    assert_eq!(uk.parse_number("1.5"), Some(1.5));
    assert_eq!(uk.parse_number("-0,7 EV"), Some(-0.7));
    assert_eq!(uk.parse_number("1\u{a0}234,5"), Some(1234.5));
    // German groups with a point where it writes a comma, and reads a lone one as decimal.
    let de = Translator::new(Locale::De);
    assert_eq!(de.parse_number("1,5"), Some(1.5));
    assert_eq!(de.parse_number("1.5"), Some(1.5));
    assert_eq!(en.parse_number("abc"), None);
    assert_eq!(en.parse_number(""), None);
}

#[test]
fn the_locale_follows_the_user_s_languages() {
    assert_eq!(Locale::negotiate(["uk-UA"]), Locale::Uk);
    assert_eq!(Locale::negotiate(["pl-PL", "en"]), Locale::Pl);
    assert_eq!(Locale::negotiate(["de-DE", "uk"]), Locale::De);
    assert_eq!(Locale::negotiate(["de_AT.UTF-8"]), Locale::De);
    assert_eq!(Locale::negotiate(["fr-FR", "uk"]), Locale::Uk);
    assert_eq!(Locale::negotiate(["en-US"]), Locale::EnUs);
    assert_eq!(Locale::negotiate(["EN-us"]), Locale::EnUs);
    // As the app passes Unix's LANG, without its encoding.
    assert_eq!(Locale::negotiate(["en_US"]), Locale::EnUs);
    assert_eq!(Locale::negotiate(["fr-FR", "en-US"]), Locale::EnUs);
    // Every other English is British English.
    assert_eq!(Locale::negotiate(["en-GB"]), Locale::EnGb);
    assert_eq!(Locale::negotiate(["en-AU"]), Locale::EnGb);
    assert_eq!(Locale::negotiate(["en_CA"]), Locale::EnGb);
    assert_eq!(Locale::negotiate(["en"]), Locale::EnGb);
    assert_eq!(Locale::negotiate(["fr"]), Locale::EnGb);
    assert_eq!(Locale::negotiate([]), Locale::EnGb);
    assert_eq!(Locale::negotiate(["en-XA"]), Locale::Pseudo);
    for locale in Locale::ALL {
        assert_eq!(Locale::from_id(locale.id()), Some(locale));
    }
}

#[test]
fn the_pseudo_locale_is_longer_accented_and_bracketed() {
    let english = Translator::new(Locale::EnGb).text("action-copy-edit");
    let pseudo = Translator::new(Locale::Pseudo).text("action-copy-edit");
    assert_eq!(english, "Copy edit");
    assert!(pseudo.starts_with('[') && pseudo.ends_with(']'), "{pseudo}");
    assert!(pseudo.contains("Çöpý éďíť"), "{pseudo}");
    assert!(pseudo.chars().count() as f32 >= english.chars().count() as f32 * 1.4);
    // Numbers among the variables keep their digits.
    let mut args = Args::new();
    args.set("count", 12);
    let photos = Translator::new(Locale::Pseudo).text_with("photo-count", Some(&args));
    assert!(photos.starts_with("[12 "), "{photos}");
}

/// A search compares text in lower case with its accents off, in every language of
/// the interface (decision 96).
#[test]
fn a_search_folds_case_and_accents() {
    assert_eq!(fold("Zmiękczenie ŁÓDŹ"), "zmiekczenie lodz");
    // Cyrillic's й, ї and ё are letters of their own, kept.
    assert_eq!(fold("Їжак Й Ёлка"), "їжак й ёлка");
    assert_ne!(fold("й"), fold("и"));
    assert_ne!(fold("ї"), fold("і"));
    assert_eq!(fold("\u{438}\u{306}"), "й");
    // An apostrophe however it is typed.
    assert_eq!(fold("Пом’якшення"), fold("Пом'якшення"));
    assert_eq!(fold("Помʼякшення"), "пом'якшення");
    assert_eq!(fold("Éclairé"), "eclaire");
    assert_eq!(fold("RGB curve"), "rgb curve");
}

/// A message's attribute, translated, a utility's section's too; one no language has
/// is none.
#[test]
fn an_attribute_is_translated() {
    let search = |locale| Translator::new(locale).attribute("tool-exposure-title", "search");
    assert_eq!(search(Locale::EnGb).as_deref(), Some("exposure"));
    assert_eq!(search(Locale::Uk).as_deref(), Some("Експозиція"));
    let utility = Translator::new(Locale::Uk).attribute("section-scopes", "search");
    assert_eq!(utility.as_deref(), Some("Гістограми"));
    let none = Translator::new(Locale::Pl).attribute("tool-exposure-title", "nothing");
    assert_eq!(none, None);
}

#[test]
fn a_missing_message_falls_back_to_english_then_its_id() {
    let uk = Translator::new(Locale::Uk);
    assert_eq!(uk.text("no-such-message"), "no-such-message");
    let us = Translator::new(Locale::EnUs);
    assert_eq!(us.text("no-such-message"), "no-such-message");
}

/// The ids of the messages that have the attribute `name` in `locale`'s own files.
fn with_attribute(locale: Locale, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    for source in locale.sources() {
        let resource = FluentResource::try_new((*source).to_owned())
            .unwrap_or_else(|(_, errors)| panic!("{}: {errors:?}", locale.id()));
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry
                && message.attributes.iter().any(|a| a.id.name == name)
            {
                found.push(message.id.name.to_owned());
            }
        }
    }
    found
}

/// A menu's item is its message's `.menu` where the locale's own message has one, else
/// the message; the Toolbar's and the keys' list's words stay the message's.
#[test]
fn a_menu_item_reads_its_menu_attribute_first() {
    let gb = Translator::new(Locale::EnGb);
    assert_eq!(gb.text("action-copy-edit"), "Copy edit");
    assert_eq!(gb.menu_text("action-copy-edit"), "Copy Edit");
    // None written: the message itself.
    assert_eq!(gb.menu_text("action-undo"), "Undo");
    assert_eq!(gb.menu_text("no-such-message"), "no-such-message");
    // American English writes `.menu` again with each message it overrides, since its
    // message hides British English's attributes.
    let us = Translator::new(Locale::EnUs);
    assert_eq!(us.text("action-customise-toolbar"), "Customize toolbar…");
    assert_eq!(
        us.menu_text("action-customise-toolbar"),
        "Customize Toolbar…"
    );
    assert_eq!(us.menu_text("action-copy-edit"), "Copy Edit");
}

/// Ukrainian and Polish write no `.menu`: their menus show their own message, in the
/// sentence case their menus are written in, never British English's title-case attribute,
/// which [`Translator::attribute`] would fall back to for a word a translation lacks.
#[test]
fn a_translation_without_menu_words_shows_its_own_message_never_english_s() {
    for locale in translations() {
        let tr = Translator::new(locale);
        let english = with_attribute(Locale::EnGb, "menu");
        assert!(english.len() > 50, "British English has few `.menu`s");
        let own = with_attribute(locale, "menu");
        for id in &english {
            if own.contains(id) {
                continue;
            }
            assert_eq!(tr.menu_text(id), tr.text(id), "{} {id}", locale.id());
        }
        assert_eq!(
            tr.menu_text("action-copy-edit"),
            tr.text("action-copy-edit")
        );
        // The attribute's own lookup does fall back; menus must not use it.
        assert_eq!(
            tr.attribute("action-copy-edit", "menu").as_deref(),
            Some("Copy Edit")
        );
    }
}

/// A `.menu` in one language is the menu's words there: a locale that writes one has it
/// read, and the pseudo-locale lengthens it as it does a message.
#[test]
fn a_locale_s_own_menu_words_are_read() {
    let ftl = "item = Copy edit\n    .menu = Copy Edit\nother = Kopiuj\n";
    let uk = Translator::with_messages(Locale::Uk, ftl);
    assert_eq!(uk.menu_text("item"), "Copy Edit");
    assert_eq!(uk.menu_text("other"), "Kopiuj");
    let pseudo = Translator::with_messages(Locale::Pseudo, ftl);
    let shown = pseudo.menu_text("item");
    assert!(
        shown.starts_with("[Çöpý Éďíť~") && shown.ends_with("~]"),
        "{shown}"
    );
}

#[test]
fn american_english_spells_its_own_words_and_takes_british_english_s_others() {
    let us = Translator::new(Locale::EnUs);
    assert_eq!(us.text("tab-color"), "Color");
    assert_eq!(us.text("tool-colour_balance-title"), "Color Balance");
    assert_eq!(
        us.text("tool-colour_balance-tab-colour_grading"),
        "Color grading"
    );
    assert_eq!(
        us.text("tool-colour_balance-control-mid_tones_centre-label"),
        "Mid-tones center"
    );
    assert_eq!(us.text("action-copy-edit"), "Copy edit");
    // Its own messages are British English's too, as code that asks whether a message
    // exists sees them.
    assert!(us.has("action-copy-edit") && us.has("tab-color"));
    // A message that names a term or another message resolves in it.
    assert_eq!(us.text("menu-file"), "&File");
    assert_eq!(us.text("action-about"), "About Apertrust");
}

/// The languages translated in full: every locale but the two Englishes and the
/// pseudo-locale, so a new language is checked as soon as it is one.
fn translations() -> impl Iterator<Item = Locale> {
    Locale::ALL
        .into_iter()
        .filter(|locale| !matches!(locale, Locale::EnGb | Locale::EnUs | Locale::Pseudo))
}

/// Each message's variables, by id, from a locale's files.
fn variables(locale: Locale) -> BTreeMap<String, BTreeSet<String>> {
    let mut found = BTreeMap::new();
    for source in locale.sources() {
        let resource = FluentResource::try_new((*source).to_owned())
            .unwrap_or_else(|(_, errors)| panic!("{}: {errors:?}", locale.id()));
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry {
                let mut names = BTreeSet::new();
                if let Some(pattern) = &message.value {
                    pattern_variables(pattern, &mut names);
                }
                let id = message.id.name.to_owned();
                assert!(
                    found.insert(id.clone(), names).is_none(),
                    "{} defines {id} twice",
                    locale.id()
                );
            }
        }
    }
    found
}

/// Each attribute's variables, by `id.attribute`, from a locale's files. `.menu` is left out:
/// a translation writes one only where it wants other words in its menus.
fn attribute_variables(locale: Locale) -> BTreeMap<String, BTreeSet<String>> {
    let mut found = BTreeMap::new();
    for source in locale.sources() {
        let resource = FluentResource::try_new((*source).to_owned())
            .unwrap_or_else(|(_, errors)| panic!("{}: {errors:?}", locale.id()));
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry {
                for attribute in &message.attributes {
                    if attribute.id.name == "menu" {
                        continue;
                    }
                    let mut names = BTreeSet::new();
                    pattern_variables(&attribute.value, &mut names);
                    let id = format!("{}.{}", message.id.name, attribute.id.name);
                    assert!(
                        found.insert(id.clone(), names).is_none(),
                        "{} defines {id} twice",
                        locale.id()
                    );
                }
            }
        }
    }
    found
}

fn pattern_variables(pattern: &ast::Pattern<&str>, names: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            expression_variables(expression, names);
        }
    }
}

fn expression_variables(expression: &ast::Expression<&str>, names: &mut BTreeSet<String>) {
    match expression {
        ast::Expression::Select { selector, variants } => {
            inline_variables(selector, names);
            for variant in variants {
                pattern_variables(&variant.value, names);
            }
        }
        ast::Expression::Inline(inline) => inline_variables(inline, names),
    }
}

fn inline_variables(inline: &ast::InlineExpression<&str>, names: &mut BTreeSet<String>) {
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            names.insert(id.name.to_owned());
        }
        ast::InlineExpression::Placeable { expression } => expression_variables(expression, names),
        // `NUMBER($value, …)`: a named argument is always a literal, never a variable.
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                inline_variables(argument, names);
            }
        }
        _ => {}
    }
}

/// What `translated` lacks, has beyond `english`, or gives other variables, a line each.
fn differences(
    english: &BTreeMap<String, BTreeSet<String>>,
    translated: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut found = Vec::new();
    for (id, names) in english {
        match translated.get(id) {
            None => found.push(format!("lacks {id}")),
            Some(own) if own != names => {
                found.push(format!("uses {own:?} in {id}, English {names:?}"));
            }
            Some(_) => {}
        }
    }
    for id in translated.keys().filter(|id| !english.contains_key(*id)) {
        found.push(format!("has {id}, which English lacks"));
    }
    found
}

/// Every language's differences are reported at once, so one run shows all there is to fix.
#[test]
fn every_translation_is_complete_and_uses_english_s_variables() {
    let messages = variables(Locale::EnGb);
    let attributes = attribute_variables(Locale::EnGb);
    let mut found = Vec::new();
    for locale in translations() {
        let mut own = differences(&messages, &variables(locale));
        own.extend(differences(&attributes, &attribute_variables(locale)));
        found.extend(own.iter().map(|line| format!("{} {line}", locale.id())));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The check above sees a variable wherever Fluent takes one, a function's argument included.
#[test]
fn a_function_s_variables_are_found() {
    let resource = FluentResource::try_new(
        "a = { $n ->\n    [one] { NUMBER($x, useGrouping: \"false\") }\n   *[other] { $y }\n}\n"
            .to_owned(),
    )
    .expect("the message parses");
    let Some(ast::Entry::Message(message)) = resource.entries().next() else {
        panic!("no message");
    };
    let mut names = BTreeSet::new();
    pattern_variables(message.value.as_ref().expect("a value"), &mut names);
    assert_eq!(names, ["n", "x", "y"].map(str::to_owned).into());
}

/// Each message's text between its placeables, its variants' included, from a locale's
/// files: what a reader sees, without its variables' names.
fn words(locale: Locale) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for source in locale.sources() {
        let resource = FluentResource::try_new((*source).to_owned())
            .unwrap_or_else(|(_, errors)| panic!("{}: {errors:?}", locale.id()));
        for entry in resource.entries() {
            if let ast::Entry::Message(message) = entry {
                let mut text = String::new();
                if let Some(pattern) = &message.value {
                    pattern_words(pattern, &mut text);
                }
                found.insert(message.id.name.to_owned(), text);
            }
        }
    }
    found
}

fn pattern_words(pattern: &ast::Pattern<&str>, text: &mut String) {
    for element in &pattern.elements {
        match element {
            ast::PatternElement::TextElement { value } => text.push_str(value),
            ast::PatternElement::Placeable {
                expression: ast::Expression::Select { variants, .. },
            } => {
                for variant in variants {
                    text.push(' ');
                    pattern_words(&variant.value, text);
                }
            }
            ast::PatternElement::Placeable { .. } => text.push(' '),
        }
    }
}

#[test]
fn american_english_is_an_overlay_of_british_english() {
    let english = variables(Locale::EnGb);
    let american = variables(Locale::EnUs);
    assert!(!american.is_empty());
    for (id, names) in &american {
        // An overlay never adds a message, and keeps the variables.
        let Some(british) = english.get(id) else {
            panic!("en-US has {id}, which en-GB lacks");
        };
        assert_eq!(names, british, "en-US uses other variables in {id}");
    }
    let english = words(Locale::EnGb);
    for (id, text) in words(Locale::EnUs) {
        assert_ne!(text, english[&id], "en-US copies en-GB's {id}");
    }
}

#[test]
fn american_english_spells_every_colour_grey_and_centre_its_way() {
    let english = words(Locale::EnGb);
    let american = words(Locale::EnUs);
    for (id, british) in &english {
        let british = british.to_lowercase();
        for word in ["colour", "grey", "centre"] {
            if !british.contains(word) {
                continue;
            }
            let Some(text) = american.get(id) else {
                panic!("en-US lacks {id}, whose en-GB says {word}");
            };
            assert!(!text.to_lowercase().contains(word), "en-US {id}: {text}");
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a table: every message, every locale, with a value for each argument"
)]
fn every_message_formats_without_errors() {
    for locale in Locale::ALL {
        let bundle = bundle(locale);
        for id in variables(locale).keys() {
            let pattern = bundle.get_message(id).and_then(|m| m.value()).unwrap();
            let mut args = Args::new();
            args.set("count", 3);
            args.set("changed", 2);
            args.set("route", "more");
            args.set("section", "Exposure");
            args.set("tool", "Tone Equalizer");
            args.set("group", "Margins");
            args.set("control", "Contrast");
            args.set("value", "+0.42");
            args.set("view", "Print");
            args.set("layer", "Sky");
            args.set("name", "IMG_2041.ARW");
            args.set("keys", "Ctrl+O");
            args.set("error", "No space left on device (os error 28)");
            args.set("index", 3);
            args.set("input", 42.5);
            args.set("output", 51);
            args.set("shadows", 0.12);
            args.set("highlights", 0.4);
            args.set("scope", "Histogram");
            args.set("clipping", "No clipping");
            args.set("version", "0.1.0+197~g9201df0");
            args.set("flag", "--conf");
            args.set("tab", "Photos");
            args.set("unit", "EV");
            args.set("done", 3);
            args.set("total", 12);
            args.set("failed", 1);
            args.set("photo", "IMG_2047.ARW");
            args.set("file", "IMG_2047.jpg");
            args.set("folder", "~/Pictures/apertrust_exported");
            args.set("cause", "the disk is full");
            args.set("running", 2);
            args.set("stoppable", 1);
            args.set("waiting", 1);
            args.set("value", "2 running");
            args.set("message", "Exporting 3 / 12 to file on disk");
            // A job's end on the local clock, after its destination.
            args.set("time", "14:02");
            // The export job's own.
            args.set("number", 3);
            args.set("storage", "disk");
            args.set("written", 10);
            args.set("skipped", 1);
            // The cache's Clear: what it clears, how many and in what unit.
            args.set("kind", "thumbnails");
            args.set("entries", 2104);
            args.set("unit", "mb");
            // Settings › Storage's: the cache's limit, and Show's words.
            args.set("limit", 4);
            args.set("show", "Show in Finder");
            // The Export dialog's.
            args.set("source", "IMG_2041.ARW");
            args.set("names", "$(OPENCL.ACTIVATED)");
            args.set("problem", "Enter where to put the exported photos.");
            args.set("suggestion", "FILE.NAME");
            args.set("expected", ")");
            args.set("variable", "$(FILE.NAME");
            args.set("found", "x");
            args.set("depth", 64);
            args.set("format", "JPEG");
            args.set("largest", 65535);
            args.set("why", "permission denied");
            // The folders': a library reason in plain words.
            args.set("reason", "the folder is missing");
            args.set("width", 2048);
            args.set("height", 1365);
            args.set("exist", 1);
            // The browser bar's: the sort's key and direction, the thumbnails' size.
            args.set("key", "file-name");
            args.set("descending", "yes");
            args.set("size", "large");
            // The grid cell's: its colour labels.
            args.set("labels", "Red, Blue");
            // The log window's counts of lines.
            args.set("kept", 1284);
            args.set("shown", 1107);
            // The zoom's tooltip: the pointer's modifier.
            args.set("command", "Ctrl");
            // A picker button's tooltip: the picker's own words.
            args.set("tip", "Pick colour from the photo");
            // An options group's title, named to screen readers with its kind.
            args.set("title", "Details");
            // The active picker: its tool and name, its own sentence, where it is on
            // the photo in percent, and what a pick changed.
            args.set("tool", "Exposure");
            args.set("picker", "Exposure");
            args.set("what", "Click or drag the point on a neutral grey.");
            for share in ["x", "y", "left", "top", "right", "bottom"] {
                args.set(share, 50);
            }
            args.set("control", "Exposure");
            // Open Recent's item for a name two recents share: the folder it is in.
            args.set("parent", "Lisbon");
            // Edit › Undo and Redo: the step they would take back or put back.
            args.set("step", "Exposure");
            // History's tooltips: a control's value before and after.
            args.set("before", "+0.70 EV");
            args.set("after", "+1.20 EV");
            // History's lines: what changed, as screen readers hear it.
            args.set("change", "+0.70 EV to +1.20 EV");
            // History's groups: their steps' numbers and their tools; a day's date.
            args.set("first", 12);
            args.set("last", 16);
            args.set("tools", "Exposure, Grain");
            args.set("date", "12 November");
            // Collections' missing recent: its label, its open kind and its name.
            args.set("label", "Folder: 2026-10 Lisbon");
            // The start window's recent, to screen readers: its path.
            args.set("path", "~/Pictures/2026-10 Lisbon");
            // Settings' Hardware acceleration: a graphics API and an adapter's names.
            args.set("api", "Vulkan");
            args.set("card", "AMD Radeon 780M Graphics");
            // The start notice's: the graphics API it started on in place of another.
            args.set("other", "Direct3D 12");
            // A picker's words by a setting: the tool's number settings, as Exposure's
            // Lightness (decision 88).
            args.set("lightness", 92.0);
            args.set("reference_lightness", 62.0);
            args.set("reference_photo", "IMG_2041");
            // Colour Calibration's: its Picker group's target and reference.
            args.set("target_lightness", 60.0);
            args.set("target_hue", 40.0);
            args.set("target_chroma", 20.0);
            args.set("reference_hue", 40.0);
            args.set("reference_chroma", 20.0);
            // A reference row's photo.
            args.set("photo", "IMG_2041");
            // A reference row's colour: its hue and chroma.
            args.set("hue", 40.0);
            args.set("chroma", 20.0);
            // A short pick's warning: the L it reached and the L it was to reach.
            args.set("reached", 12);
            args.set("target", 50);
            for channel in ["red", "green", "blue", "grey"] {
                args.set(channel, 128);
            }
            // The Export tool's end: the summary's line and list, its warnings and the
            // line under its button.
            args.set("pattern", "$(FILE.FOLDER)/$(FILE.NAME)");
            args.set("pixels_width", "6000");
            args.set("pixels_height", "4000");
            args.set("preset", "Default settings");
            args.set("format", "JPEG");
            args.set("size", "2048 px");
            args.set("limit", "2048 px");
            args.set("left", 1);
            args.set("quality", 95);
            args.set("bits", 16);
            args.set("percent", "50");
            args.set("unit", "cm");
            args.set("dpi", 300);
            args.set("option", "Create unique filename");
            // Where a moved tool went: its place among its tab's tools (decision 96).
            args.set("at", 3);
            args.set("of", 12);
            // Which of its tab's lists a tool is in, as Move Tool Up's tip says.
            args.set("list", "pinned");
            args.set("text", "colour");
            // A second start's flags for one run, which the app running refuses.
            args.set("flags", "--safe-mode");
            // The browser bar's count: the photos selected of its total, and a number
            // in thousands.
            args.set("selected", 3);
            args.set("thousands", "123");
            // The zoomed photo's scale, as its button shows it.
            args.set("scale", "100%");
            // A settings number's range, as the box says it when what is typed is out.
            args.set("min", "256");
            args.set("max", "2048");
            // The switch a dimmed settings row needs on.
            args.set("setting", "Limit the cache's size");
            // What a group's list in the cursors' well holds.
            args.set("has", "both");
            args.set("how", "Click a neutral area, or drag one");
            // The toolbar menu's Hide, naming its item, and the customise mode's lines.
            args.set("item", "Undo");
            args.set("workspace", "Complete");
            // A style's history steps (decision 106).
            args.set("style", "Warm film");
            // A style on several photos: the photos it changed, and its notice's skipped
            // photo, why, and how many more (decision 109).
            args.set("changed", 11);
            args.set("said", "Warm film applied to 11 of 12 photos");
            args.set("why", "view-only");
            args.set("more", 0);
            args.set("from", "AgX");
            args.set("to", "Sigmoid");
            // The caption's tooltips: what a control does, with its key.
            args.set("action", "Rate 3 stars");
            // The Metadata tool's values and tooltips (decision 110).
            args.set("code", "7");
            args.set("megapixels", "24.0");
            args.set("when", "8 Nov 2026, 10:42");
            args.set("steps", 14);
            args.set("x", "300");
            args.set("y", "300");
            args.set("time", "08:10:01");
            args.set("type", "ISO speed");
            args.set("source", "D65");
            args.set("range", "Macro");
            args.set("focal", "24–70 mm");
            args.set("aperture", "f/2.8");
            args.set("degrees", "38");
            args.set("minutes", "42.6");
            args.set("mode", "auto");
            args.set("fired", "yes");
            args.set("red_eye", "no");
            // Several photos: a range's ends, how many are read and how many have none.
            args.set("low", "1/2000");
            args.set("high", "1/60");
            args.set("read", "2,140");
            args.set("none", 3);
            // A rating's or a label's words and the person's note for it.
            args.set("words", "3 stars");
            args.set("note", "Print candidates");
            // A field's label, and a date as the language writes one.
            args.set("field", "Title");
            args.set("example", "04/07/2026");
            // How many different values several photos hold of a field.
            args.set("values", 3);
            // An import's photos copied (decision 85).
            args.set("copied", 120);
            // The Import sheet's: its checks and the photos new among them.
            args.set("checked", 209);
            args.set("new", 209);
            args.set("before", 198);
            args.set("of", 5000);
            args.set("folder", "~/Pictures/Apertrust");
            args.set("size", "6.2 GB");
            args.set("free", "412 GB");
            args.set("volume", "Macintosh HD");
            args.set("needed", "6.2 GB");
            args.set("available", "4.1 GB");
            args.set("row", "Subfolder");
            args.set("problem", "unknown variable $(MONT).");
            args.set("expected", ")");
            args.set("variable", "$(YEAR");
            args.set("found", "x");
            args.set("depth", "10");
            args.set("why", "permission denied");
            args.set("subfolder", "../outside");
            // An end item drawn disabled until what it runs is built: its promise.
            args.set("promise", "Drag along a line.");
            // Where Help opens the Apertrust Guide (decision 97).
            args.set("address", "https://guide.apertrust.org");
            // The sample photos' release and the server's answer (decision 129).
            args.set("release", 2);
            args.set("status", 503);
            // Check for Updates…'s answer (decision 149).
            args.set("app", "Apertrust Nightly");
            args.set("current", "0.0.0+392");
            args.set("page", "https://apertrust.org/download/");
            // The viewer bar's Overlays: the names a hide or a bring-back lists.
            args.set("overlays", "Guides and highlights");
            args.set("type", "Rules of thirds");
            args.set("flip", "None");
            args.set("second", "highlights");
            args.set("third", "shadows");
            args.set("fourth", "out of gamut");
            // Crop's Custom aspect: its terms and their ratio.
            args.set("d", 7071);
            args.set("n", 5000);
            args.set("ratio", 1.41);
            // Customise Workspace's tool row: the other tabs holding it, a hidden tool's
            // name and the tab a hidden tool shows in.
            args.set("tabs", "Photos, History");
            args.set("tool", "Grain");
            args.set("tab", "Adjust");
            // Its warning button naming the tools an imported file has that this build lacks.
            args.set("workspace", "Street");
            args.set("tools", "Retouch and Lens correction");
            args.set("others", "Retouch, Grain");
            args.set("last", "Lens correction");
            // Import Workspace…'s alert: the file and why it is refused.
            args.set("file", "street.toml");
            args.set("why", "invalid key");
            // A reading photo mode's marks: a place's zone, an area's darkest to brightest.
            args.set("zone", -6.3);
            args.set("darkest", -1.8);
            args.set("average", -1.1);
            args.set("brightest", -0.4);
            // The Import sheet's counts before the tree the check could not walk.
            args.set("counts", "412 photos");
            let mut errors = Vec::new();
            bundle.format_pattern(pattern, Some(&args), &mut errors);
            assert!(errors.is_empty(), "{} {id}: {errors:?}", locale.id());
        }
    }
}

#[test]
fn this_module_does_not_use_egui() {
    // So it can become the `apertrust-i18n` crate unchanged (docs/gui.md, Layers).
    let source = include_str!("../i18n.rs");
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    assert!(!code.contains("use egui") && !code.contains("egui::"));
}

/// A number's maximum decimals hold: Crop's frame label shows a ratio held as an `f32` and
/// widened, 16.37 as 16.370001, at two decimals, in each language.
#[test]
fn a_number_s_maximum_decimals_hold() {
    let wide = |locale| {
        let mut args = Args::new();
        args.set("ratio", f64::from(16.37_f32));
        Translator::new(locale).text_with("tool-crop-frame-wide", Some(&args))
    };
    assert_eq!(wide(Locale::EnGb), "16.37:1");
    assert_eq!(wide(Locale::Uk), "16,37:1");
    assert_eq!(wide(Locale::Pl), "16,37:1");
    assert_eq!(wide(Locale::De), "16,37:1");
}
