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

//! Learn (decision 97; `docs/gui.md`, Learn): the Toolbar's button opening a panel of the
//! Apertrust Guide's main places, `apertrust-ui`'s [`Learn`]. Its links are compiled in,
//! each a [`Topic`] with its words in the app's Fluent files, the same wherever it opens
//! and whatever photo is shown; a link chosen asks for its page as every Help does
//! (`Ask::Help`), so asking first and the URL are Help's. Every topic here is among
//! `help::every_topic`, so `--list-help-topics` lists it for the Guide's checks.

use apertrust_tools::help::Topic;
use apertrust_ui::components::{Learn, LearnGroup, LearnLink};
use apertrust_ui::{Icon, Translator};

/// One of the panel's links: its words' message, which is its id, a second line's where it
/// has one, its icon, and the page it opens, none for the Guide's start page.
struct Link {
    message: &'static str,
    detail: Option<&'static str>,
    icon: Icon,
    topic: Option<Topic>,
}

/// A link to the page of `topic`, named by `message`, drawn as `icon`.
const fn link(message: &'static str, icon: Icon, topic: &'static str) -> Link {
    Link {
        message,
        detail: None,
        icon,
        topic: Some(Topic::new(topic)),
    }
}

/// [`link`] with a second line, named by `detail`.
const fn detailed(
    message: &'static str,
    detail: &'static str,
    icon: Icon,
    topic: &'static str,
) -> Link {
    Link {
        message,
        detail: Some(detail),
        icon,
        topic: Some(Topic::new(topic)),
    }
}

/// Start: the tutorial.
static START: [Link; 1] = [detailed(
    "learn-first-edit",
    "learn-first-edit-detail",
    Icon::Edited,
    "getting-started/first-edit",
)];

/// Common tasks: the how-to's.
static TASKS: [Link; 6] = [
    link("learn-brighten", Icon::WorksOn, "how-to/brighten-a-photo"),
    link(
        "learn-highlights",
        Icon::ClipHighlights,
        "how-to/recover-blown-highlights",
    ),
    link("learn-colour-cast", Icon::Pick, "how-to/fix-a-colour-cast"),
    link(
        "learn-horizon",
        Icon::Straighten,
        "how-to/straighten-the-horizon",
    ),
    link(
        "learn-import-card",
        Icon::HardDrive,
        "how-to/import-from-a-card",
    ),
    link(
        "learn-export-web",
        Icon::Export,
        "how-to/export-for-the-web",
    ),
];

/// The app: the window at a glance, then its parts as tiles.
static WINDOW: [Link; 1] = [detailed(
    "learn-window",
    "learn-window-detail",
    Icon::PhotosSelected,
    "the-window",
)];

/// The app's parts, as tiles.
static TILES: [Link; 8] = [
    link("learn-browser", Icon::BrowserLeft, "browser"),
    link("learn-viewer", Icon::Photo, "viewer"),
    link("learn-tools-panel", Icon::ToolsPanelRight, "tools-panel"),
    link("learn-toolbar", Icon::Toolbar, "toolbar"),
    link("learn-import", Icon::Import, "import"),
    link("learn-export", Icon::Export, "tools/utility/export"),
    link("learn-tools", Icon::Adjust, "tools"),
    link("learn-settings", Icon::Settings, "settings"),
];

/// Concepts: the Guide's explanations.
static CONCEPTS: [Link; 4] = [
    link(
        "learn-scene-referred",
        Icon::Info,
        "concepts/scene-referred-editing",
    ),
    link("learn-two-kinds", Icon::Info, "concepts/two-kinds-of-tools"),
    link("learn-edit-file", Icon::Info, "concepts/the-edit-file"),
    link(
        "learn-processing-order",
        Icon::Info,
        "concepts/processing-order",
    ),
];

/// The footer's Apertrust Guide: the start page.
static GUIDE: [Link; 1] = [Link {
    message: "action-guide",
    detail: None,
    icon: Icon::Learn,
    topic: None,
}];

/// Every link that opens a page, in the panel's reading order.
fn links() -> impl Iterator<Item = &'static Link> {
    let lists: [&'static [Link]; 6] = [&START, &TASKS, &WINDOW, &TILES, &CONCEPTS, &GUIDE];
    lists.into_iter().flatten()
}

/// Every topic the panel opens, for `help::every_topic`.
pub fn topics() -> impl Iterator<Item = Topic> {
    links().filter_map(|link| link.topic.clone())
}

/// The page the link `id` opens: its topic, or none for the Guide's start page; none at all
/// for an id that is no link's.
pub fn page(id: &str) -> Option<Option<Topic>> {
    let link = links().find(|link| link.message == id)?;
    Some(link.topic.clone())
}

/// The panel in the language of `words`: the links, then the footer's Apertrust Guide and
/// Keyboard shortcuts, drawn disabled until Help › Keyboard Shortcuts is built.
pub fn panel(words: &Translator) -> Learn {
    let made = |link: &Link| {
        let made = LearnLink::new(link.message, link.icon, words.text(link.message));
        match link.detail {
            Some(detail) => made.detail(words.text(detail)),
            None => made,
        }
    };
    let made_all = |links: &[Link]| links.iter().map(made).collect::<Vec<_>>();
    let group = |title: &str, links: &[Link]| LearnGroup::new(words.text(title), made_all(links));
    let shortcuts = LearnLink::new(
        "learn-keyboard-shortcuts",
        Icon::Keyboard,
        words.text("learn-keyboard-shortcuts"),
    )
    .disabled(words.text("learn-later"));
    Learn::new(words.text("action-learn"))
        .left(vec![
            group("learn-start", &START),
            group("learn-tasks", &TASKS),
        ])
        .right(vec![
            group("learn-app", &WINDOW).tiles(made_all(&TILES)),
            group("learn-concepts", &CONCEPTS),
        ])
        .footer(
            vec![made(&GUIDE[0]).strong(), shortcuts],
            words.text("learn-opens-in-browser"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each link names its page once, the Guide's start page the footer's alone; its words
    /// are messages every language has.
    #[test]
    fn each_link_opens_its_own_page() {
        let all: Vec<&Link> = links().collect();
        assert_eq!(all.len(), 21);
        let topics: Vec<Topic> = topics().collect();
        let mut unique = topics.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), topics.len(), "a topic twice");
        assert_eq!(topics.len(), 20, "the start page has none");
        assert_eq!(page("action-guide"), Some(None));
        assert_eq!(
            page("learn-tools-panel"),
            Some(Some(Topic::new("tools-panel")))
        );
        assert_eq!(page("learn-keyboard-shortcuts"), None);
        for locale in apertrust_ui::Locale::ALL {
            let words = Translator::new(locale);
            for link in links() {
                assert!(words.has(link.message), "{locale:?}: {}", link.message);
            }
        }
    }

    /// The design system's panel, which its gallery and tests draw
    /// (`apertrust_ui::gallery::learn_panel`), is the one the app shows, in every language.
    #[test]
    fn the_gallery_s_panel_is_the_app_s() {
        for locale in apertrust_ui::Locale::ALL {
            let ctx = eframe::egui::Context::default();
            apertrust_ui::set_locale(&ctx, locale);
            let gallery = apertrust_ui::gallery::learn_panel(&ctx);
            assert_eq!(panel(&Translator::new(locale)), gallery, "{locale:?}");
        }
    }
}
