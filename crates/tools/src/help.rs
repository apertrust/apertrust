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

//! Help's topics (decision 97; `docs/gui.md`, Help and the Apertrust Guide): a [`Topic`]
//! is the path of the Apertrust Guide's page that answers it, under a version and a
//! language, as `tools/processing/white_balance` or `settings/storage`. The app builds the
//! URL and opens it; this crate only names pages, with no egui and no app types, so the
//! CLI and the MCP server can name them too. A tool's topic follows from its kind and its
//! id ([`ProcessingDefinition::topic`], [`UtilityDefinition::topic`], [`tool`]).

use std::borrow::Cow;

use crate::utility::{UTILITIES, UtilityDefinition};
use crate::{ProcessingDefinition, TOOLS};

/// A page of the Apertrust Guide: its path under a version and a language, as
/// `tools/processing/white_balance` or `settings/storage`. Lowercase ASCII letters, digits,
/// `-`, `_` and `/`; never empty, and no `/` at either end. A topic never holds a `#`: the
/// Guide's redirects add a heading where one is meant.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Topic(Cow<'static, str>);

impl Topic {
    /// The topic at `path`. Panics on a path that is not a topic's ([`Topic`]), so a
    /// constant that names one fails to compile.
    pub const fn new(path: &'static str) -> Topic {
        assert!(is_topic(path), "not a help topic's path");
        Topic(Cow::Borrowed(path))
    }

    /// The topic `name` under `parent`, `{parent}/{name}`, as a tool's `tools/processing/<id>`
    /// or a page of Settings' `settings/<page>`. Panics where that is not a topic's path
    /// ([`Topic`]), as [`Topic::new`] does: an id is snake_case ASCII, so a tool's or a
    /// page's never is.
    pub fn under(parent: &str, name: &str) -> Topic {
        let path = format!("{parent}/{name}");
        assert!(is_topic(&path), "not a help topic's path: {path:?}");
        Topic(Cow::Owned(path))
    }

    /// Its path, as the URL holds it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `path` is a topic's: lowercase ASCII letters, digits, `-`, `_` and `/`, not
/// empty, with no `/` at either end.
pub const fn is_topic(path: &str) -> bool {
    let bytes = path.as_bytes();
    let Some((&first, _)) = bytes.split_first() else {
        return false;
    };
    let Some((&last, _)) = bytes.split_last() else {
        return false;
    };
    if first == b'/' || last == b'/' {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'/' => {}
            _ => return false,
        }
        at += 1;
    }
    true
}

/// Where a processing tool's topic is, under its id: `tools/processing`.
const PROCESSING: &str = "tools/processing";
/// Where a utility tool's topic is, under its id: `tools/utility`.
const UTILITY: &str = "tools/utility";

impl ProcessingDefinition {
    /// Its page of the Guide, from its kind and its id with nothing declared (decision 97):
    /// `tools/processing/<id>`, as White balance's `tools/processing/white_balance`.
    pub fn topic(&self) -> Topic {
        Topic::under(PROCESSING, self.tool.id)
    }
}

impl UtilityDefinition {
    /// Its page of the Guide, from its kind and its id with nothing declared (decision 97):
    /// `tools/utility/<id>`, as Export's `tools/utility/export`.
    pub fn topic(&self) -> Topic {
        Topic::under(UTILITY, self.tool.id)
    }
}

/// The topic of the tool `id`, a processing tool's or a utility's; none for an id that is
/// no tool's.
pub fn tool(id: &str) -> Option<Topic> {
    let mut processing = TOOLS.iter().map(|tool| tool.definition());
    if let Some(definition) = processing.find(|d| d.tool.id == id) {
        return Some(definition.topic());
    }
    let utility = UTILITIES.iter().find(|utility| utility.tool.id == id);
    utility.map(UtilityDefinition::topic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_path_is_a_topic() {
        for path in [
            "browser",
            "tools-panel",
            "tools/processing/white_balance",
            "tools/utility/export",
            "settings/storage",
            "dialogs/some_dialog",
            "a1/2b",
        ] {
            assert_eq!(Topic::new(path).as_str(), path, "{path}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for path in [
            "",
            "/",
            "/browser",
            "browser/",
            "tools/processing/",
            "Browser",
            "tools panel",
            "tools-panel#hidden-tools",
            "settings.storage",
            "naïve",
            "tools\\processing",
        ] {
            assert!(!is_topic(path), "{path:?}");
            let refused = std::panic::catch_unwind(|| Topic::new(path));
            assert!(refused.is_err(), "{path:?}");
        }
    }

    #[test]
    fn a_topic_under_another_joins_them_with_a_slash() {
        let topic = Topic::under("settings", "storage");
        assert_eq!(topic.as_str(), "settings/storage");
        assert_eq!(topic, Topic::new("settings/storage"));
        for (parent, name) in [("settings", ""), ("settings", "Storage"), ("", "browser")] {
            let refused = std::panic::catch_unwind(|| Topic::under(parent, name));
            assert!(refused.is_err(), "{parent:?} {name:?}");
        }
    }

    /// Every tool has a topic, a processing tool's under `tools/processing` and a utility's
    /// under `tools/utility`, each its id's, and [`tool`] finds it by the id.
    #[test]
    fn every_tool_has_a_topic_under_its_kind() {
        for definition in TOOLS.iter().map(|tool| tool.definition()) {
            let id = definition.tool.id;
            let topic = definition.topic();
            assert!(is_topic(topic.as_str()), "{id}");
            assert_eq!(topic.as_str(), format!("tools/processing/{id}"));
            assert_eq!(tool(id), Some(topic), "{id}");
        }
        for utility in UTILITIES {
            let id = utility.tool.id;
            let topic = utility.topic();
            assert!(is_topic(topic.as_str()), "{id}");
            assert_eq!(topic.as_str(), format!("tools/utility/{id}"));
            assert_eq!(tool(id), Some(topic), "{id}");
        }
        assert_eq!(tool("no-such-tool"), None);
    }

    #[test]
    fn a_constant_topic_is_checked_as_it_compiles() {
        const BROWSER: Topic = Topic::new("browser");
        assert_eq!(BROWSER.as_str(), "browser");
    }
}
