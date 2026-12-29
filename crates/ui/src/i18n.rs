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

//! Translation: the interface's words in British and American English, Ukrainian,
//! Polish and German, with their plurals, and numbers in each language's format (`docs/gui.md`,
//! Translation; decision 36).
//!
//! Messages are Fluent, in `locales/<locale>/*.ftl`, compiled in. A message missing from
//! a translation falls back to British English, and one missing from British English
//! shows its id. American English is an overlay: its files hold only the messages whose
//! words it spells differently, over British English's.
//!
//! This module has no egui in it, so it can move unchanged into a crate of its own,
//! `apertrust-i18n`, once the CLI or the server needs translated text. Its egui side is
//! [`crate::set_locale`] and [`crate::tr`].

use std::borrow::Cow;
use std::sync::OnceLock;

use apertrust_base::settings::Choice;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentResource, FluentValue};
use icu_calendar::Gregorian;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets;
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::YearStyle;
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};
use unic_langid::LanguageIdentifier;

pub use fluent_bundle::FluentArgs as Args;

/// `value` for a message's variable, written in the language's numbers with at least
/// `at_least` decimals, as a size's "1.0 MB" and "1,5 МБ".
pub fn decimals(value: f64, at_least: usize) -> FluentValue<'static> {
    let options = fluent_bundle::types::FluentNumberOptions {
        minimum_fraction_digits: Some(at_least),
        ..Default::default()
    };
    FluentValue::Number(fluent_bundle::types::FluentNumber::new(value, options))
}

/// The languages of the interface, and the pseudo-locale that tests layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Locale {
    /// British English, the source.
    #[default]
    EnGb,
    /// American English: British English's messages with American spelling, its files an
    /// overlay of the messages whose words differ.
    EnUs,
    Uk,
    Pl,
    De,
    /// English made longer and accented, in brackets: `[Çöpý éďíť~~~~]`. It shows clipped
    /// text and strings that escaped translation.
    Pseudo,
}

impl Locale {
    pub const ALL: [Locale; 6] = [
        Locale::EnGb,
        Locale::EnUs,
        Locale::Uk,
        Locale::Pl,
        Locale::De,
        Locale::Pseudo,
    ];

    /// The locale's identifier, as settings store it ([`Choice`]).
    pub const fn id(self) -> &'static str {
        match self {
            Locale::EnGb => "en-GB",
            Locale::EnUs => "en-US",
            Locale::Uk => "uk",
            Locale::Pl => "pl",
            Locale::De => "de",
            Locale::Pseudo => "en-XA",
        }
    }

    /// The language's name in itself, for a language menu; never translated.
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::EnGb => "English (UK)",
            Locale::EnUs => "English (US)",
            Locale::Uk => "Українська",
            Locale::Pl => "Polski",
            Locale::De => "Deutsch",
            Locale::Pseudo => "Pseudo-locale",
        }
    }

    pub fn from_id(id: &str) -> Option<Locale> {
        Locale::ALL
            .into_iter()
            .find(|l| l.id().eq_ignore_ascii_case(id))
    }

    /// The best locale for the user's languages, most wanted first (`["uk-UA", "en-US"]`):
    /// the first whose language Apertrust has, or British English. English in the United
    /// States (`en-US`, `en_US`) becomes American English, every other English British
    /// English. The pseudo-locale is chosen only by its own id.
    pub fn negotiate<'a>(wanted: impl IntoIterator<Item = &'a str>) -> Locale {
        for tag in wanted {
            if let Some(exact) = Locale::from_id(tag) {
                return exact;
            }
            let mut subtags = tag.split(['-', '_']);
            let language = subtags.next().unwrap_or_default();
            let american = subtags.any(|subtag| subtag.eq_ignore_ascii_case("us"));
            match language.to_ascii_lowercase().as_str() {
                "en" if american => return Locale::EnUs,
                "en" => return Locale::EnGb,
                "uk" => return Locale::Uk,
                "pl" => return Locale::Pl,
                "de" => return Locale::De,
                _ => {}
            }
        }
        Locale::EnGb
    }

    /// The language whose messages, plurals and numbers this locale uses.
    fn language(self) -> &'static str {
        match self {
            Locale::Pseudo => "en-GB",
            other => other.id(),
        }
    }

    fn sources(self) -> &'static [&'static str] {
        match self {
            // The interface's own words, then the tools' (decision 28).
            Locale::EnGb | Locale::Pseudo => &[
                include_str!("../locales/en-GB/ui.ftl"),
                include_str!("../locales/en-GB/tools.ftl"),
            ],
            // Only the messages American English spells differently; `bundle` adds British
            // English's for the rest.
            Locale::EnUs => &[
                include_str!("../locales/en-US/ui.ftl"),
                include_str!("../locales/en-US/tools.ftl"),
            ],
            Locale::Uk => &[
                include_str!("../locales/uk/ui.ftl"),
                include_str!("../locales/uk/tools.ftl"),
            ],
            Locale::Pl => &[
                include_str!("../locales/pl/ui.ftl"),
                include_str!("../locales/pl/tools.ftl"),
            ],
            Locale::De => &[
                include_str!("../locales/de/ui.ftl"),
                include_str!("../locales/de/tools.ftl"),
            ],
        }
    }

    /// The position of the locale's number formatters in [`FORMATTERS`].
    fn numbers(self) -> usize {
        match self {
            Locale::EnGb | Locale::Pseudo => 0,
            Locale::Uk => 1,
            Locale::Pl => 2,
            Locale::EnUs => 3,
            Locale::De => 4,
        }
    }
}

/// The language setting's options (decision 43), by their BCP 47 tags.
impl Choice for Locale {
    const OPTIONS: &'static [(Locale, &'static str)] = &[
        (Locale::EnGb, Locale::EnGb.id()),
        (Locale::EnUs, Locale::EnUs.id()),
        (Locale::Uk, Locale::Uk.id()),
        (Locale::Pl, Locale::Pl.id()),
        (Locale::De, Locale::De.id()),
        (Locale::Pseudo, Locale::Pseudo.id()),
    ];

    /// A tag in any case, as BCP 47 has them: `UK` is `uk`.
    fn from_id(id: &str) -> Option<Locale> {
        Locale::from_id(id)
    }
}

/// Messages and numbers in one locale.
pub struct Translator {
    locale: Locale,
    bundle: FluentBundle<FluentResource>,
    /// British English, for messages a translation lacks. American English has none: its
    /// bundle holds British English's messages under its own.
    english: Option<FluentBundle<FluentResource>>,
}

impl Translator {
    pub fn new(locale: Locale) -> Translator {
        Translator {
            locale,
            bundle: bundle(locale),
            english: matches!(locale, Locale::Uk | Locale::Pl | Locale::De)
                .then(|| bundle(Locale::EnGb)),
        }
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// `locale`'s translator with `ftl`'s messages over its own, for a test of words no
    /// locale file holds ([`crate::testing::set_messages`]).
    #[cfg(feature = "testing")]
    pub(crate) fn with_messages(locale: Locale, ftl: &str) -> Translator {
        let mut translator = Translator::new(locale);
        let resource = FluentResource::try_new(ftl.to_owned()).expect("the test's messages parse");
        translator.bundle.add_resource_overriding(resource);
        translator
    }

    /// Whether this locale's own messages have `id`, without falling back to English.
    /// American English's own are British English's with its overlay.
    pub fn has(&self, id: &str) -> bool {
        self.bundle.has_message(id)
    }

    /// Whether this locale's own message `id` has the attribute `name`, without falling
    /// back to English, as [`has`](Self::has) does for messages.
    pub fn has_attribute(&self, id: &str, name: &str) -> bool {
        (self.bundle.get_message(id)).is_some_and(|message| message.get_attribute(name).is_some())
    }

    /// The message `id`, translated.
    pub fn text(&self, id: &str) -> String {
        self.text_with(id, None)
    }

    /// The message `id`, translated, as [`text`](Self::text) gives it but for the
    /// pseudo-locale's brackets and length, which a message that takes it as a variable gets
    /// from its own text, so they are not applied twice.
    pub fn text_plain(&self, id: &str) -> String {
        let english = self.english.as_ref();
        format(&self.bundle, id, None)
            .or_else(|| english.and_then(|b| format(b, id, None)))
            .unwrap_or_else(|| id.to_owned())
    }

    /// The message `id`, translated, with its variables. Numbers among them are written
    /// in the locale's format and choose its plural form.
    pub fn text_with(&self, id: &str, args: Option<&Args>) -> String {
        let text = format(&self.bundle, id, args)
            .or_else(|| self.english.as_ref().and_then(|b| format(b, id, args)))
            .unwrap_or_else(|| id.to_owned());
        if self.locale == Locale::Pseudo {
            lengthen(&text)
        } else {
            text
        }
    }

    /// The attribute `name` of the message `id`, translated, as `tool-exposure-title`'s
    /// `.search`; a translation lacking it falls back to British English. None where
    /// neither has it. American English's overlay keeps an attribute only where it writes
    /// it again with the message.
    pub fn attribute(&self, id: &str, name: &str) -> Option<String> {
        let text = format_attribute(&self.bundle, id, name)
            .or_else(|| (self.english.as_ref()).and_then(|b| format_attribute(b, id, name)))?;
        Some(if self.locale == Locale::Pseudo {
            lengthen(&text)
        } else {
            text
        })
    }

    /// The message `id` as a menu's item says it (`docs/gui.md`, The menu bar,
    /// Translation): this locale's own `.menu` attribute where its message has one, else the
    /// message. A locale never takes British English's `.menu`, since English's menus are in
    /// title case and the other languages' are in sentence case: Ukrainian and Polish without
    /// one show their own message. American English's overlay writes `.menu` again with each
    /// message it overrides, since an overriding message hides British English's attributes.
    pub fn menu_text(&self, id: &str) -> String {
        match format_attribute(&self.bundle, id, "menu") {
            Some(text) if self.locale == Locale::Pseudo => lengthen(&text),
            Some(text) => text,
            None => self.text(id),
        }
    }

    /// `value` with `decimals` decimal places in the locale's format, with no digit
    /// grouping, as value fields show it: `−1.25` in English, `−1,25` in Ukrainian and
    /// Polish. A negative value takes the minus sign (U+2212), which has the digits'
    /// width. With `signed`, as C's `%+` writes a slider whose range spans zero in
    /// darktable, a positive one takes `+`, and so does zero, a value that rounds to it
    /// included: `+0.00`, where darktable prints a tiny negative as `−0.00` (decision 42,
    /// its deviation 13). Without it, zero takes no sign.
    pub fn format_number(&self, value: f64, decimals: usize, signed: bool) -> String {
        signed_number(self.locale, value, decimals, signed, false)
    }

    /// `at`, milliseconds since 1970 in UTC, on the local clock as the locale writes a
    /// date and a time to the minute, through CLDR's short date with its year whole:
    /// "21/10/2026, 17:52" in British English, "10/21/2026, 5:52 PM" in American,
    /// "21.10.2026, 17:52" in Ukrainian and Polish. Empty for a time the local clock
    /// cannot place.
    pub fn format_date_time(&self, at: u64) -> String {
        date_time(self.locale, at).unwrap_or_default()
    }

    /// `at`, a date and a time as a clock showed it, the camera's, in the locale's medium
    /// date with its weekday and the time to the second, 24- or 12-hour as the language has
    /// it, through CLDR as [`Self::format_date_time`] is, then the clock's `offset` from UTC
    /// in minutes where it is known: "Sat, 4 Jul 2026, 08:10:01 (+01:00)" in British English.
    /// Empty for a time the calendar cannot place.
    pub fn format_long_date_time(&self, at: chrono::NaiveDateTime, offset: Option<i16>) -> String {
        let Some(text) = to_second(self.locale, at, true) else {
            return String::new();
        };
        match offset {
            Some(minutes) => {
                let sign = if minutes < 0 { '−' } else { '+' };
                let minutes = minutes.unsigned_abs();
                format!("{text} ({sign}{:02}:{:02})", minutes / 60, minutes % 60)
            }
            None => text,
        }
    }

    /// `at` as [`Self::format_long_date_time`] writes it, without its weekday or an offset:
    /// "4 Jul 2026, 08:10:01".
    pub fn format_date_time_to_second(&self, at: chrono::NaiveDateTime) -> String {
        to_second(self.locale, at, false).unwrap_or_default()
    }

    /// `date` in the locale's medium date, with its year or without: "4 Jul 2026", "4 Jul"
    /// in British English. Empty for a date the calendar cannot place.
    pub fn format_date(&self, date: chrono::NaiveDate, year: bool) -> String {
        medium_date(self.locale, date, year).unwrap_or_default()
    }

    /// `date` in the locale's long date with its weekday, as screen readers say it:
    /// "Saturday, 4 July 2026" in British English. Empty for a date the calendar cannot place.
    pub fn format_spoken_date(&self, date: chrono::NaiveDate) -> String {
        long_date(self.locale, date).unwrap_or_default()
    }

    /// `at`'s time to the minute, as the locale writes it after a medium date: "08:10" in
    /// British English, "8:10 AM" in American. Empty for a time the calendar cannot place.
    pub fn format_time(&self, at: chrono::NaiveDateTime) -> String {
        to_minute(self.locale, at).unwrap_or_default()
    }

    /// A size on disk, `size` with `decimals` decimals in `unit`, `kb`, `mb` or `gb` of 10³,
    /// 10⁶ and 10⁹ bytes, as the engine's `size_in_unit` gives it: "32 MB", "4.5 MB", in the
    /// language's numbers, the words Settings › Storage and a cache's Clear write a size in.
    pub fn format_bytes(&self, size: f64, decimals: usize, unit: &str) -> String {
        let mut args = Args::new();
        args.set("size", self::decimals(size, decimals));
        args.set("unit", unit);
        self.text_with("job-cache-size", Some(&args))
    }

    /// The local calendar day `day` ([`local_day`]) as the locale writes a date with no
    /// time, CLDR's long month and day: "12 November" in English, "12 листопада" in
    /// Ukrainian, "12 listopada" in Polish; with its year where it is not `today`'s year's:
    /// "12 November 2025". Empty for a day the calendar cannot place.
    pub fn format_day(&self, day: i32, today: i32) -> String {
        calendar_day(self.locale, day, today).unwrap_or_default()
    }

    /// The locale's decimal separator: `.` in English, `,` in Ukrainian and Polish.
    pub fn decimal_separator(&self) -> char {
        decimal_separator(self.locale)
    }

    /// A number typed in a value field. It accepts the locale's decimal separator and the
    /// point, ignores digit grouping, takes `−` or `-` for minus, and stops at the first
    /// character that belongs to no number, so a unit may follow (`1,5 EV`).
    pub fn parse_number(&self, text: &str) -> Option<f64> {
        let separator = decimal_separator(self.locale);
        let mut number = String::new();
        for c in text.trim().chars() {
            match c {
                '0'..='9' | '.' => number.push(c),
                '−' | '-' => number.push('-'),
                '+' | ' ' | '\u{a0}' | '\u{202f}' | '\'' => {}
                c if c == separator => number.push('.'),
                // A comma that is not the decimal separator groups digits.
                ',' => {}
                _ => break,
            }
        }
        number.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

fn bundle(locale: Locale) -> FluentBundle<FluentResource> {
    let language: LanguageIdentifier = locale
        .language()
        .parse()
        .expect("the locales' ids are valid; tested");
    let mut bundle = FluentBundle::new_concurrent(vec![language]);
    // egui lays text out left to right only, and would draw the invisible marks Fluent
    // puts around variables for right-to-left text.
    bundle.set_use_isolating(false);
    // Fluent's NUMBER, so a message sets a number's least decimals itself, as Crop's
    // Custom writes its ratio, "7:5  1.40".
    bundle
        .add_builtins()
        .expect("a new bundle has no functions yet");
    bundle
        .add_function("SIGNED", move |positional, named| {
            signed_function(locale, positional, named)
        })
        .expect("SIGNED is not a builtin");
    bundle.set_formatter(Some(match locale.numbers() {
        1 => number_in::<1, _>,
        2 => number_in::<2, _>,
        3 => number_in::<3, _>,
        4 => number_in::<4, _>,
        _ => number_in::<0, _>,
    }));
    if locale == Locale::Pseudo {
        bundle.set_transform(Some(accent));
    }
    // American English's overlay comes first, then British English's messages for the words
    // it spells alike: a duplicate keeps the first.
    let under: &[&str] = match locale {
        Locale::EnUs => Locale::EnGb.sources(),
        _ => &[],
    };
    for source in locale.sources().iter().chain(under) {
        let resource =
            FluentResource::try_new((*source).to_owned()).unwrap_or_else(|(resource, _)| resource);
        // A duplicate id keeps the first message; the tests reject duplicates.
        let _ = bundle.add_resource(resource);
    }
    bundle
}

fn format(bundle: &FluentBundle<FluentResource>, id: &str, args: Option<&Args>) -> Option<String> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned(),
    )
}

fn format_attribute(bundle: &FluentBundle<FluentResource>, id: &str, name: &str) -> Option<String> {
    let pattern = bundle.get_message(id)?.get_attribute(name)?.value();
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, None, &mut errors)
            .into_owned(),
    )
}

/// `text` as a search compares it, in any of the interface's languages: lower case, the
/// accents taken off Latin letters, `ł` read as `l`, so "Ł", "ł" and "l", "É" and "e" are
/// one, and an apostrophe however it is typed, `ʼ` and `’` read as `'`. Cyrillic letters
/// are kept whole: `й`, `ї` and `ё` are letters of their own, not `и`, `і` and `е` with a
/// mark, however they were typed. Unicode's canonical decomposition splits a Latin letter
/// from its marks, which are then dropped.
pub fn fold(text: &str) -> String {
    let nfd = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd();
    // Composed first, so an и typed with its breve apart is й.
    let text = icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(text);
    let mut folded = String::with_capacity(text.len());
    let mut one = [0; 4];
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ł' => folded.push('l'),
            '\u{2bc}' | '\u{2019}' => folded.push('\''),
            '\u{400}'..='\u{4ff}' => folded.push(c),
            _ => folded.extend(
                nfd.normalize(c.encode_utf8(&mut one))
                    .chars()
                    // The combining marks Latin letters carry: accents, diaeresis,
                    // cedillas and ogoneks.
                    .filter(|c| !('\u{0300}'..='\u{036f}').contains(c)),
            ),
        }
    }
    folded
}

/// Fluent's formatter for numbers in messages, for the locale whose formatters sit at
/// `L` in [`FORMATTERS`]. Messages group digits unless the number asks otherwise.
fn number_in<const L: usize, M>(value: &FluentValue, _: &M) -> Option<String> {
    let FluentValue::Number(number) = value else {
        return None;
    };
    let locale = [
        Locale::EnGb,
        Locale::Uk,
        Locale::Pl,
        Locale::EnUs,
        Locale::De,
    ][L];
    Some(signed_number(
        locale,
        number.value,
        fraction_digits(number),
        false,
        number.options.use_grouping,
    ))
}

/// Fluent's `SIGNED(number, options)`: `NUMBER` with the same options, writing a positive
/// value with a `+`, as C's `%+.1f` does in darktable's "+0.5 EV". Zero takes the `+` too,
/// as `format_number` with `signed` does ("+0.0", a value that rounds to zero included);
/// a negative value takes the minus sign, U+2212. The language's decimal separator is
/// kept. Anything but a number is left as it is.
fn signed_function<'a>(
    locale: Locale,
    positional: &[FluentValue<'a>],
    named: &fluent_bundle::FluentArgs,
) -> FluentValue<'a> {
    match positional.first() {
        Some(FluentValue::Number(number)) => {
            let mut number = number.clone();
            number.options.merge(named);
            FluentValue::String(Cow::Owned(signed_number(
                locale,
                number.value,
                fraction_digits(&number),
                true,
                number.options.use_grouping,
            )))
        }
        Some(other) => other.clone(),
        None => FluentValue::None,
    }
}

/// The decimals a number is written with: as many as the value needs, at least its minimum
/// and at most its maximum.
fn fraction_digits(number: &fluent_bundle::types::FluentNumber) -> usize {
    let options = &number.options;
    (options.minimum_fraction_digits.unwrap_or(0))
        .max(natural_decimals(number.value))
        .min(options.maximum_fraction_digits.unwrap_or(usize::MAX))
}

/// The decimal places a value needs, up to six: 1.5 needs one, 2 none.
fn natural_decimals(value: f64) -> usize {
    let text = format!("{:.6}", value.abs());
    let trimmed = text.trim_end_matches('0');
    trimmed.split('.').nth(1).map_or(0, str::len)
}

fn signed_number(
    locale: Locale,
    value: f64,
    decimals: usize,
    signed: bool,
    grouping: bool,
) -> String {
    let digits = format!("{:.*}", decimals, value.abs());
    let zero = !digits.bytes().any(|b| matches!(b, b'1'..=b'9'));
    let body = Decimal::try_from_str(&digits)
        .map(|d| formatter(locale, grouping).format_to_string(&d))
        .unwrap_or(digits);
    let sign = if signed && (zero || value > 0.0) {
        "+"
    } else if !zero && value < 0.0 {
        "−"
    } else {
        ""
    };
    format!("{sign}{body}")
}

/// The CLDR number formatters for British English, Ukrainian, Polish, American English and
/// German, without and with digit grouping, made when first used.
static FORMATTERS: [[OnceLock<DecimalFormatter>; 2]; 5] = [
    [OnceLock::new(), OnceLock::new()],
    [OnceLock::new(), OnceLock::new()],
    [OnceLock::new(), OnceLock::new()],
    [OnceLock::new(), OnceLock::new()],
    [OnceLock::new(), OnceLock::new()],
];

fn formatter(locale: Locale, grouping: bool) -> &'static DecimalFormatter {
    FORMATTERS[locale.numbers()][usize::from(grouping)].get_or_init(|| {
        let language: icu_locale_core::Locale = locale
            .language()
            .parse()
            .expect("the locales' ids are valid; tested");
        let mut options = DecimalFormatterOptions::default();
        options.grouping_strategy = Some(if grouping {
            GroupingStrategy::Auto
        } else {
            GroupingStrategy::Never
        });
        DecimalFormatter::try_new((&language).into(), options)
            .expect("CLDR data for every locale's language is compiled in")
    })
}

/// The CLDR date and time formatters for British English, Ukrainian, Polish, American
/// English and German, made when first used.
static DATE_TIMES: [OnceLock<DateTimes>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

type DateTimes = FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMDT>;

/// `at`, milliseconds since 1970 in UTC, on the local clock in `locale`'s short date, its
/// year whole, and its time to the minute; `None` where the local clock cannot place it.
fn date_time(locale: Locale, at: u64) -> Option<String> {
    use chrono::{Datelike as _, TimeZone as _, Timelike as _};
    let local = chrono::Local
        .timestamp_millis_opt(i64::try_from(at).ok()?)
        .single()?;
    let date = Date::try_new_gregorian(local.year(), local.month() as u8, local.day() as u8);
    let time = Time::try_new(local.hour() as u8, local.minute() as u8, 0, 0);
    let at = DateTime {
        date: date.ok()?,
        time: time.ok()?,
    };
    let formatter = DATE_TIMES[locale.numbers()].get_or_init(|| {
        let language: icu_locale_core::Locale = locale
            .language()
            .parse()
            .expect("the locales' ids are valid; tested");
        let fields = fieldsets::YMD::short()
            .with_year_style(YearStyle::Full)
            .with_time_hm();
        FixedCalendarDateTimeFormatter::try_new((&language).into(), fields)
            .expect("CLDR data for every locale's language is compiled in")
    });
    Some(formatter.format(&at).to_string())
}

/// The CLDR formatters of a medium date with its weekday and a time to the second, and of
/// one without its weekday, for British English, Ukrainian, Polish, American English and German,
/// made when first used.
static WEEKDAYS_TO_SECOND: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMDET>>;
    5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];
static DAYS_TO_SECOND: [OnceLock<DateTimes>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

/// `at` in `locale`'s medium date, with its weekday where `weekday`, and its time to the
/// second; `None` where the calendar cannot place it.
fn to_second(locale: Locale, at: chrono::NaiveDateTime, weekday: bool) -> Option<String> {
    use chrono::{Datelike as _, Timelike as _};
    let date = Date::try_new_gregorian(at.year(), at.month() as u8, at.day() as u8).ok()?;
    let time = Time::try_new(at.hour() as u8, at.minute() as u8, at.second() as u8, 0).ok()?;
    let at = DateTime { date, time };
    let language = || -> icu_locale_core::Locale {
        (locale.language().parse()).expect("the locales' ids are valid; tested")
    };
    let words = if weekday {
        let formatter = WEEKDAYS_TO_SECOND[locale.numbers()].get_or_init(|| {
            let fields = fieldsets::YMDE::medium().with_time_hms();
            FixedCalendarDateTimeFormatter::try_new((&language()).into(), fields)
                .expect("CLDR data for every locale's language is compiled in")
        });
        formatter.format(&at).to_string()
    } else {
        let formatter = DAYS_TO_SECOND[locale.numbers()].get_or_init(|| {
            let fields = fieldsets::YMD::medium().with_time_hms();
            FixedCalendarDateTimeFormatter::try_new((&language()).into(), fields)
                .expect("CLDR data for every locale's language is compiled in")
        });
        formatter.format(&at).to_string()
    };
    Some(words)
}

/// The CLDR formatters of a medium date, with its year and without, and of one with its
/// time to the minute, for British English, Ukrainian, Polish, American English and German, made
/// when first used.
static MEDIUM_DAYS: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMD>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];
static MEDIUM_MONTH_DAYS: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::MD>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];
static DAYS_TO_MINUTE: [OnceLock<DateTimes>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

/// The CLDR formatters of a long date with its weekday, made when first used.
static LONG_DAYS: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMDE>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

/// `date` in `locale`'s long date with its weekday.
fn long_date(locale: Locale, date: chrono::NaiveDate) -> Option<String> {
    use chrono::Datelike as _;
    let at = Date::try_new_gregorian(date.year(), date.month() as u8, date.day() as u8).ok()?;
    let formatter = LONG_DAYS[locale.numbers()].get_or_init(|| {
        FixedCalendarDateTimeFormatter::try_new(
            (&language_of(locale)).into(),
            fieldsets::YMDE::long(),
        )
        .expect("CLDR data for every locale's language is compiled in")
    });
    Some(formatter.format(&at).to_string())
}

fn language_of(locale: Locale) -> icu_locale_core::Locale {
    (locale.language().parse()).expect("the locales' ids are valid; tested")
}

/// `date` in `locale`'s medium date, its year where `year`.
fn medium_date(locale: Locale, date: chrono::NaiveDate, year: bool) -> Option<String> {
    use chrono::Datelike as _;
    let at = Date::try_new_gregorian(date.year(), date.month() as u8, date.day() as u8).ok()?;
    // The formatter in `slot` for `fields`, made once a locale, writing `at`: one per field
    // set, each its own type.
    macro_rules! written {
        ($slot:expr, $fields:expr) => {{
            let formatter = $slot[locale.numbers()].get_or_init(|| {
                FixedCalendarDateTimeFormatter::try_new((&language_of(locale)).into(), $fields)
                    .expect("CLDR data for every locale's language is compiled in")
            });
            formatter.format(&at).to_string()
        }};
    }
    Some(if year {
        written!(MEDIUM_DAYS, fieldsets::YMD::medium())
    } else {
        written!(MEDIUM_MONTH_DAYS, fieldsets::MD::medium())
    })
}

/// `at`'s time to the minute as `locale` writes it after its medium date: the medium date
/// and time's words with the date's and the separator after it taken off.
fn to_minute(locale: Locale, at: chrono::NaiveDateTime) -> Option<String> {
    use chrono::Timelike as _;
    let day = medium_date(locale, at.date(), true)?;
    let date = {
        use chrono::Datelike as _;
        Date::try_new_gregorian(at.year(), at.month() as u8, at.day() as u8).ok()?
    };
    let time = Time::try_new(at.hour() as u8, at.minute() as u8, 0, 0).ok()?;
    let formatter = DAYS_TO_MINUTE[locale.numbers()].get_or_init(|| {
        let language = language_of(locale);
        let fields = fieldsets::YMD::medium().with_time_hm();
        FixedCalendarDateTimeFormatter::try_new((&language).into(), fields)
            .expect("CLDR data for every locale's language is compiled in")
    });
    let whole = formatter.format(&DateTime { date, time }).to_string();
    let time = match whole.strip_prefix(&day) {
        Some(rest) => rest.trim_start_matches(|c: char| c == ',' || c.is_whitespace()),
        None => whole.as_str(),
    };
    Some(time.to_owned())
}

/// The local calendar day `at` falls on, milliseconds since 1970 in UTC on the local
/// clock, counted in days from 1 January of the year 1: a day's number, the one before it
/// one less; none where the local clock cannot place it.
pub fn local_day(at: u64) -> Option<i32> {
    use chrono::{Datelike as _, TimeZone as _};
    let local = chrono::Local
        .timestamp_millis_opt(i64::try_from(at).ok()?)
        .single()?;
    Some(local.date_naive().num_days_from_ce())
}

/// The CLDR month-and-day formatters, and the year-month-and-day ones, for British
/// English, Ukrainian, Polish, American English and German, made when first used.
static MONTH_DAYS: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::MD>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];
static YEAR_DAYS: [OnceLock<FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMD>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

/// `day` in `locale`'s long date, its year left out where it is `today`'s.
fn calendar_day(locale: Locale, day: i32, today: i32) -> Option<String> {
    use chrono::{Datelike as _, NaiveDate};
    let date = NaiveDate::from_num_days_from_ce_opt(day)?;
    let this_year = NaiveDate::from_num_days_from_ce_opt(today)?.year() == date.year();
    let at = Date::try_new_gregorian(date.year(), date.month() as u8, date.day() as u8).ok()?;
    let language = || -> icu_locale_core::Locale {
        (locale.language().parse()).expect("the locales' ids are valid; tested")
    };
    let words = if this_year {
        let formatter = MONTH_DAYS[locale.numbers()].get_or_init(|| {
            FixedCalendarDateTimeFormatter::try_new((&language()).into(), fieldsets::MD::long())
                .expect("CLDR data for every locale's language is compiled in")
        });
        formatter.format(&at).to_string()
    } else {
        let formatter = YEAR_DAYS[locale.numbers()].get_or_init(|| {
            FixedCalendarDateTimeFormatter::try_new((&language()).into(), fieldsets::YMD::long())
                .expect("CLDR data for every locale's language is compiled in")
        });
        formatter.format(&at).to_string()
    };
    Some(words)
}

/// The locale's decimal separator: the character between 1 and 5 in "1.5".
fn decimal_separator(locale: Locale) -> char {
    signed_number(locale, 1.5, 1, false, false)
        .chars()
        .find(|c| !c.is_ascii_digit())
        .unwrap_or('.')
}

/// The ids of every message, from the English source.
pub fn message_ids() -> Vec<String> {
    Locale::EnGb
        .sources()
        .iter()
        .filter_map(|source| FluentResource::try_new((*source).to_owned()).ok())
        .flat_map(|resource| {
            resource
                .entries()
                .filter_map(|entry| match entry {
                    fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The pseudo-locale's accents, applied to the text between a message's variables.
fn accent(text: &str) -> Cow<'_, str> {
    const FROM: &str = "acdeghijklnorstuwyzACDEGHIJKLNORSTUWYZ";
    const TO: &str = "áçďéğĥíĵķĺñöŕšťüŵýžÁÇĎÉĞĤÍĴĶĹÑÖŔŠŤÜŴÝŽ";
    if !text.chars().any(|c| FROM.contains(c)) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| {
                // FROM is ASCII, so its byte index is its character index.
                FROM.find(c).map_or(c, |i| TO.chars().nth(i).unwrap_or(c))
            })
            .collect(),
    )
}

/// The pseudo-locale's length: 40% longer than English, in brackets, so that clipped
/// text and the edges of a message show.
fn lengthen(text: &str) -> String {
    let extra = (text.chars().count() * 2).div_ceil(5);
    format!("[{text}{}]", "~".repeat(extra))
}

#[cfg(test)]
mod tests;
