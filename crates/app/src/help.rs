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
//! shows no alert, Help runs only where it would not ask ([`runs`], [`offered`]). A tool
//! names its own topic (`apertrust_tools::help`); every other place offering Help is a
//! [`Place`], and [`every_topic`] lists them all. The app's side is `App::help` and
//! `App::help_answered`. Help › Report a Bug… and Suggest an Idea… open the repository's
//! issue forms by the same path ([`Feedback`]), the bug form filled in with the version,
//! the system and the graphics card ([`Feedback::url`]).

use apertrust_base::settings::Page;
use apertrust_tools::help::Topic;
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Locale, tr, translator};
use eframe::egui;
use egui::os::OperatingSystem;

use crate::{learn, platform, settings, workspaces};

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
/// where it is exactly a release's `X.Y.Z`, an alpha's or a beta's `a` or `b` after it
/// apart (decision 44); `development` for every other build, a commit
/// after a tag, one with changes, one before the first release tag, a packager's other
/// version, and `0.0.0`, which a build that git could not tell its version gives.
pub fn version_of(version: &str) -> String {
    let mut parts: Vec<&str> = version.split('.').collect();
    if let Some(last) = parts.last_mut() {
        *last = last.strip_suffix(['a', 'b']).unwrap_or(last);
    }
    let numbers = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match parts[..] {
        [x, y, _] if version != "0.0.0" && parts.iter().all(numbers) => format!("{x}.{y}"),
        _ => DEVELOPMENT.to_owned(),
    }
}

/// The Guide's language for the interface's `locale`: `en` for both Englishes, the Guide
/// written in British English as the interface's source is, for the pseudo-locale, and for
/// German, which has no Guide yet.
fn language(locale: Locale) -> &'static str {
    match locale {
        Locale::EnGb | Locale::EnUs | Locale::Pseudo | Locale::De => "en",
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
/// none only where it would not ask, the person having agreed to open `url`, `help.url`, as
/// `allowed`, `help.allowed`, says. Its items are drawn disabled otherwise, saying why
/// ([`NO_ALERT`]), as Discard History's are.
pub fn runs(alerts: bool, allowed: Option<&str>, url: &str) -> bool {
    alerts || !asks(allowed, url)
}

/// The message that says Help asks first and cannot ask here yet ([`runs`]).
pub const NO_ALERT: &str = "help-no-alert";

/// Whether Help can run on `os` with `help`'s settings ([`runs`]): the one check every
/// place offering Help follows, the shell's state for its actions and items, the Import
/// sheet and Settings for their footers' buttons.
pub fn offered(help: &settings::Help, os: OperatingSystem) -> bool {
    let alerts = platform::dialog_host::shows_alerts(os);
    runs(alerts, help.allowed.as_deref(), &help.url)
}

/// Why a button or item offering Help outside the shell's actions rests, the browser bar's
/// options, the Import sheet's and Settings' footers: where Help cannot run here
/// ([`offered`]), saying so; none where it can.
pub fn why_not(help: &settings::Help, ctx: &egui::Context) -> Option<String> {
    (!offered(help, ctx.os())).then(|| tr(ctx, NO_ALERT))
}

/// A place offering Help that is not a tool (decision 97), each with its own topic: a
/// tool's comes from its kind and id (`apertrust_tools::help::tool`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The Browser, from the browser bar's options and its own menu: `browser`.
    Browser,
    /// The Viewer: `viewer`.
    Viewer,
    /// The Toolbar, from the toolbar menu: `toolbar`.
    Toolbar,
    /// The Tools panel, from its ⋮: `tools-panel`.
    ToolsPanel,
    /// The Import sheet, from its footer's Help: `import`.
    Import,
    /// A page of Settings, from its Help button: `settings/<page>`.
    Settings(Page),
}

impl Place {
    /// Every place, each page of Settings among them.
    pub fn all() -> impl Iterator<Item = Place> {
        let places = [
            Place::Browser,
            Place::Viewer,
            Place::Toolbar,
            Place::ToolsPanel,
            Place::Import,
        ];
        places.into_iter().chain(Page::ALL.map(Place::Settings))
    }

    /// Its page of the Guide.
    pub fn topic(self) -> Topic {
        match self {
            Place::Browser => Topic::new("browser"),
            Place::Viewer => Topic::new("viewer"),
            Place::Toolbar => Topic::new("toolbar"),
            Place::ToolsPanel => Topic::new("tools-panel"),
            Place::Import => Topic::new("import"),
            Place::Settings(page) => Topic::under("settings", page.id()),
        }
    }
}

/// An issue form of the repository that Help opens in the system's browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    /// Help › Report a Bug…: `bug.yml`, its `version`, `os` and `gpu` fields filled in.
    Bug,
    /// Help › Suggest an Idea…: `idea.yml`, nothing filled in.
    Idea,
}

/// What Report a Bug… fills in, each by the id of its field in `bug.yml`, and nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts<'a> {
    /// The version with its commit, as `--version` prints it.
    pub version: &'a str,
    /// The system and its version.
    pub os: &'a str,
    /// The engine's graphics card, its backend and driver; none where the app has none.
    pub gpu: Option<&'a str>,
}

impl Feedback {
    /// The form's address; for the bug form, with `facts` percent-encoded after it.
    pub fn url(self, facts: &Facts<'_>) -> String {
        let new = format!("{}/issues/new", apertrust_base::log::REPOSITORY);
        match self {
            Feedback::Idea => format!("{new}?template=idea.yml"),
            Feedback::Bug => {
                let mut url = format!("{new}?template=bug.yml");
                let fields = [
                    ("version", Some(facts.version)),
                    ("os", Some(facts.os)),
                    ("gpu", facts.gpu),
                ];
                for (id, value) in fields {
                    if let Some(value) = value.filter(|value| !value.is_empty()) {
                        url.push_str(&format!("&{id}={}", percent_encoded(value)));
                    }
                }
                url
            }
        }
    }
}

/// `text` as a query value: every byte but a letter, digit, `-`, `.`, `_` or `~` as `%XX`.
fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte));
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// The system's name and version, `macOS 15.1`, `Windows 11 Pro`, as `sysinfo` words them;
/// the build's own system where it cannot say.
pub fn system() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned())
}

/// The hidden argument that prints every topic the app opens, one a line, and opens no
/// window, for the Apertrust Guide's checks (decision 97): `--list-help-topics`.
pub const TOPICS_FLAG: &str = "--list-help-topics";

/// Whether `args`, the command line after the program's name, starts with [`TOPICS_FLAG`].
pub fn topics_asked(mut args: impl Iterator<Item = std::ffi::OsString>) -> bool {
    args.next().is_some_and(|arg| arg == TOPICS_FLAG)
}

/// What `--list-help-topics` prints: [`every_topic`], a topic a line.
pub fn topic_lines() -> String {
    every_topic()
        .iter()
        .map(|topic| format!("{}\n", topic.as_str()))
        .collect()
}

/// Every topic the app opens, sorted, each once: every Tools panel tool's, every place's
/// and every one Learn's panel links to (`learn::topics`); the Import tool's none, its Help
/// the sheet's ([`Place::Import`]). For the test that holds each to a topic and
/// `--list-help-topics`, which the Guide's checks run.
pub fn every_topic() -> Vec<Topic> {
    let tools = workspaces::known().into_iter();
    let tools = tools.filter_map(apertrust_tools::help::tool);
    let places = Place::all().map(Place::topic);
    let mut topics: Vec<Topic> = tools.chain(places).chain(learn::topics()).collect();
    topics.sort();
    topics.dedup();
    topics
}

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

/// "Open GitHub?", saying which of the repository's issue forms `form` opens and, for the
/// bug form, what it fills in: Open, the default, and Cancel, the answers as [`request`]'s.
pub fn feedback_request(ctx: &egui::Context, form: Feedback) -> Request {
    let message = match form {
        Feedback::Bug => "alert-report-bug-message",
        Feedback::Idea => "alert-suggest-idea-message",
    };
    Request::new(tr(ctx, "alert-feedback-title"), tr(ctx, message))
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
            ("0.1.0a", "0.1"),
            ("0.4.0b", "0.4"),
            ("0.1.0a+3~gabc1234", "development"),
            ("0.1.0a-dirty", "development"),
            ("0.1.0ab", "development"),
            ("0.1.0c", "development"),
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
        let topic = Topic::new("tools/processing/white_balance");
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
                "https://guide.apertrust.org/1.0/uk/tools/processing/white_balance/",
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
                "https://guide.apertrust.org/development/en/tools/processing/white_balance/",
            ),
            (
                "http://localhost:4321/",
                "0.0.0+197~g9201df0",
                Locale::Pl,
                Some(&topic),
                "http://localhost:4321/development/pl/tools/processing/white_balance/",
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

    /// Every place has its topic, a page of Settings its page's under `settings`, and the
    /// topics the app opens are each tool's and each place's, once.
    #[test]
    fn every_place_and_every_tool_has_a_topic() {
        let places: Vec<String> = Place::all()
            .map(|p| p.topic().as_str().to_owned())
            .collect();
        for topic in ["browser", "viewer", "toolbar", "tools-panel", "import"] {
            assert!(places.iter().any(|p| p == topic), "{topic}");
        }
        for page in Page::ALL {
            let topic = format!("settings/{}", page.id());
            assert!(places.contains(&topic), "{topic}");
        }
        let every = every_topic();
        for tool in workspaces::known() {
            let topic = apertrust_tools::help::tool(tool).expect("a tool's topic");
            assert!(every.contains(&topic), "{tool}");
        }
        for place in Place::all() {
            assert!(every.contains(&place.topic()), "{place:?}");
        }
        for topic in learn::topics() {
            assert!(every.contains(&topic), "{topic:?}");
        }
        let import = apertrust_tools::help::tool(apertrust_tools::utility::import::ID);
        assert!(
            !every.contains(&import.expect("a utility")),
            "the sheet's Help is `import`"
        );
        assert!(every.is_sorted() && every.windows(2).all(|w| w[0] != w[1]));
    }

    /// `--list-help-topics` prints every topic, one a line, sorted, each once, a line of
    /// nothing but its path; only as the command line's first argument.
    #[test]
    fn the_topics_are_listed_one_a_line() {
        let lines = topic_lines();
        assert!(lines.ends_with('\n'));
        let listed: Vec<&str> = lines.lines().collect();
        let every = every_topic();
        assert_eq!(listed, every.iter().map(Topic::as_str).collect::<Vec<_>>());
        assert!(listed.contains(&"tools/processing/exposure"));
        assert!(listed.contains(&"tools/utility/export"));
        assert!(listed.contains(&"settings/storage"));
        assert!(listed.contains(&"getting-started/first-edit"));
        assert!(
            listed
                .iter()
                .all(|line| apertrust_tools::help::is_topic(line))
        );
        let args = |list: &[&str]| {
            list.iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>()
        };
        assert!(topics_asked(args(&[TOPICS_FLAG]).into_iter()));
        assert!(!topics_asked(args(&[]).into_iter()));
        assert!(!topics_asked(args(&["IMG_1.ARW", TOPICS_FLAG]).into_iter()));
    }

    /// Where the platform shows no alert, Help runs only where it would not ask.
    #[test]
    fn without_alerts_help_runs_only_where_it_would_not_ask() {
        assert!(runs(true, None, BASE));
        assert!(runs(false, Some(BASE), BASE));
        assert!(!runs(false, None, BASE));
        assert!(!runs(false, Some("http://localhost:4321"), BASE));
    }

    /// The idea form has nothing filled in; the bug form has the version, the system and
    /// the card, each by its field's id in `bug.yml`, percent-encoded, an unknown card left
    /// out, and nothing else.
    #[test]
    fn the_bug_form_holds_the_version_the_system_and_the_card_encoded_and_nothing_more() {
        let facts = Facts {
            version: "0.1.0+197~g9201df0",
            os: "macOS 15.1 & more/é",
            gpu: Some("Apple M4 (Metal, IntegratedGpu), driver 1.0"),
        };
        let forms = "https://github.com/apertrust/apertrust/issues/new";
        assert_eq!(
            Feedback::Idea.url(&facts),
            format!("{forms}?template=idea.yml")
        );
        assert_eq!(
            Feedback::Bug.url(&facts),
            format!(
                "{forms}?template=bug.yml&version=0.1.0%2B197~g9201df0\
                 &os=macOS%2015.1%20%26%20more%2F%C3%A9\
                 &gpu=Apple%20M4%20%28Metal%2C%20IntegratedGpu%29%2C%20driver%201.0"
            )
        );
        let no_card = Facts { gpu: None, ..facts };
        assert!(!Feedback::Bug.url(&no_card).contains("gpu"));
    }
}
