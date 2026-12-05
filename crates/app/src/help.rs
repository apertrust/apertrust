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

//! Help (decision 97; `docs/gui.md`, Help and the Apertrust Guide): every place offering
//! Help emits `Intent::Help` with its [`Topic`], none for the Guide's start page, and the
//! app opens the page in the system's browser. [`Guide`] builds the page's URL from
//! `help.url`, the build's version and the interface's language; the first time, and
//! again after `help.url` changes, the app asks before it opens it ([`asks`],
//! [`request`]), keeping the address agreed to in `help.allowed`; where the platform
//! shows no alert, Help runs only where it would not ask ([`runs`]). The app's side is
//! `App::help` and `App::help_answered`.

use apertrust_tools::help::Topic;
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Locale, tr, translator};
use eframe::egui;

/// The Guide's version for a build that is no release's.
const DEVELOPMENT: &str = "development";

/// Where the Apertrust Guide's pages are for this build: `{base}/{version}/{language}/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guide {
    base: String,
    version: String,
    language: &'static str,
}

impl Guide {
    /// The Guide at `base`, `help.url`, for the build of `version`, as the startup banner
    /// gives it, in the interface's `locale`.
    pub fn new(base: &str, version: &str, locale: Locale) -> Guide {
        Guide {
            base: base.trim_end_matches('/').to_owned(),
            version: version_of(version),
            language: language(locale),
        }
    }

    /// The page of `topic`, `{base}/{version}/{language}/{topic}/`, or for none the Guide's
    /// start page, `{base}/{version}/{language}/`.
    pub fn url(&self, topic: Option<&Topic>) -> String {
        let Guide {
            base,
            version,
            language,
        } = self;
        match topic {
            Some(topic) => format!("{base}/{version}/{language}/{}/", topic.as_str()),
            None => format!("{base}/{version}/{language}/"),
        }
    }
}

/// The Guide's version for the build of `version`: a release's major and minor, `X.Y`,
/// where it is exactly a release's `X.Y.Z`; `development` for every other build, a commit
/// after a tag, one with changes, one before the first release tag, a packager's other
/// version, and `0.0.0`, which a build that git could not tell its version gives.
pub fn version_of(version: &str) -> String {
    let parts: Vec<&str> = version.split('.').collect();
    let numbers = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match parts[..] {
        [x, y, _] if version != "0.0.0" && parts.iter().all(numbers) => format!("{x}.{y}"),
        _ => DEVELOPMENT.to_owned(),
    }
}

/// The Guide's language for the interface's `locale`: `en` for both Englishes, the Guide
/// written in British English as the interface's source is, and for the pseudo-locale.
fn language(locale: Locale) -> &'static str {
    match locale {
        Locale::EnGb | Locale::EnUs | Locale::Pseudo => "en",
        Locale::Uk => "uk",
        Locale::Pl => "pl",
    }
}

/// Whether Help asks before it opens the Guide at `url`, `help.url`: unless the person
/// agreed to open that address, `allowed`, `help.allowed`.
pub fn asks(allowed: Option<&str>, url: &str) -> bool {
    allowed != Some(url)
}

/// Whether Help can run: where the platform shows alerts (`alerts`), and where it shows
/// none, Windows' until its task dialog is built, only where it would not ask, the person
/// having agreed to open `url`, `help.url`, as `allowed`, `help.allowed`, says. Its items
/// are drawn disabled otherwise, saying why ([`NO_ALERT`]), as Discard History's are.
pub fn runs(alerts: bool, allowed: Option<&str>, url: &str) -> bool {
    alerts || !asks(allowed, url)
}

/// The message that says Help asks first and cannot ask here yet ([`runs`]).
pub const NO_ALERT: &str = "help-no-alert";

/// The page Help asked to open, until its question is answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The page's URL.
    pub url: String,
    /// The address the question named, `help.url` as it was asked: kept as
    /// `help.allowed` on Open.
    pub address: String,
}

/// "Open the Apertrust Guide?", naming its `address`, `help.url` as set: Open, the default,
/// and Cancel. The answers are Open's index 0 (the yes) and Cancel's 1.
pub fn request(ctx: &egui::Context, address: &str) -> Request {
    let mut args = Args::new();
    args.set("address", address);
    let message = translator(ctx).text_with("alert-help-message", Some(&args));
    Request::new(tr(ctx, "alert-help-title"), message)
        .button(tr(ctx, "alert-help-button"), Role::Default)
        .button(tr(ctx, "alert-cancel"), Role::Cancel)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://guide.apertrust.org";

    /// A release's `X.Y.Z` opens its major and minor's Guide; every other build the
    /// development Guide.
    #[test]
    fn a_release_opens_its_own_guide_and_every_other_build_the_development_one() {
        for (version, guide) in [
            ("1.0.0", "1.0"),
            ("1.2.3", "1.2"),
            ("10.11.12", "10.11"),
            ("1.0.0+3~g9201df0", "development"),
            ("1.0.0-dirty", "development"),
            ("1.0.0+3~g9201df0-dirty", "development"),
            ("0.0.0+197~g9201df0", "development"),
            ("0.0.0", "development"),
            ("1.0", "development"),
            ("1.0.0.0", "development"),
            ("1.0.0-rc1", "development"),
            ("1.0.0~ubuntu1", "development"),
            ("v1.0.0", "development"),
            ("1..0", "development"),
            ("", "development"),
        ] {
            assert_eq!(version_of(version), guide, "{version:?}");
        }
    }

    /// `{base}/{version}/{language}/{topic}/`, or the start page without a topic, in the
    /// interface's language, English for both Englishes and the pseudo-locale, a `/` at the
    /// end of `help.url` dropped.
    #[test]
    fn the_url_joins_the_address_the_version_the_language_and_the_topic() {
        let topic = Topic::new("tools/processing/temperature");
        for (base, version, locale, topic, url) in [
            (
                BASE,
                "1.0.0",
                Locale::Uk,
                None,
                "https://guide.apertrust.org/1.0/uk/",
            ),
            (
                BASE,
                "1.0.0",
                Locale::Uk,
                Some(&topic),
                "https://guide.apertrust.org/1.0/uk/tools/processing/temperature/",
            ),
            (
                BASE,
                "1.2.0",
                Locale::Pl,
                None,
                "https://guide.apertrust.org/1.2/pl/",
            ),
            (
                BASE,
                "1.0.0",
                Locale::EnGb,
                None,
                "https://guide.apertrust.org/1.0/en/",
            ),
            (
                BASE,
                "1.0.0",
                Locale::EnUs,
                None,
                "https://guide.apertrust.org/1.0/en/",
            ),
            (
                BASE,
                "1.0.0",
                Locale::Pseudo,
                None,
                "https://guide.apertrust.org/1.0/en/",
            ),
            (
                BASE,
                "1.0.0+3~g9201df0",
                Locale::EnGb,
                Some(&topic),
                "https://guide.apertrust.org/development/en/tools/processing/temperature/",
            ),
            (
                "http://localhost:4321/",
                "0.0.0+197~g9201df0",
                Locale::Pl,
                Some(&topic),
                "http://localhost:4321/development/pl/tools/processing/temperature/",
            ),
            (
                "https://example.org/guide//",
                "2.1.0",
                Locale::Uk,
                None,
                "https://example.org/guide/2.1/uk/",
            ),
        ] {
            let guide = Guide::new(base, version, locale);
            assert_eq!(guide.url(topic), url, "{base} {version} {locale:?}");
        }
    }

    /// Help asks unless the person agreed to open this very address.
    #[test]
    fn help_asks_unless_this_address_was_agreed_to() {
        assert!(asks(None, BASE));
        assert!(asks(Some("http://localhost:4321"), BASE));
        assert!(asks(Some("https://guide.apertrust.org/"), BASE));
        assert!(!asks(Some(BASE), BASE));
    }

    /// Where the platform shows no alert, Help runs only where it would not ask.
    #[test]
    fn without_alerts_help_runs_only_where_it_would_not_ask() {
        assert!(runs(true, None, BASE));
        assert!(runs(false, Some(BASE), BASE));
        assert!(!runs(false, None, BASE));
        assert!(!runs(false, Some("http://localhost:4321"), BASE));
    }
}
