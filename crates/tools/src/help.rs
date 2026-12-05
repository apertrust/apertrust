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
//! language, as `tools/processing/temperature` or `settings/storage`. The app builds the
//! URL and opens it; this crate only names pages, with no egui and no app types, so the
//! CLI and the MCP server can name them too.

use std::borrow::Cow;

/// A page of the Apertrust Guide: its path under a version and a language, as
/// `tools/processing/temperature` or `settings/storage`. Lowercase ASCII letters, digits,
/// `-`, `_` and `/`; never empty, and no `/` at either end. A topic never holds a `#`: the
/// Guide's redirects add a heading where one is meant.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Topic(Cow<'static, str>);

impl Topic {
    /// The topic at `path`. Panics on a path that is not a topic's ([`Topic`]), so a
    /// constant that names one fails to compile.
    pub const fn new(path: &'static str) -> Topic {
        assert!(valid(path), "not a help topic's path");
        Topic(Cow::Borrowed(path))
    }

    /// Its path, as the URL holds it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `path` is a topic's: lowercase ASCII letters, digits, `-`, `_` and `/`, not
/// empty, with no `/` at either end.
const fn valid(path: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_path_is_a_topic() {
        for path in [
            "browser",
            "tools-panel",
            "tools/processing/temperature",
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
            assert!(!valid(path), "{path:?}");
            let refused = std::panic::catch_unwind(|| Topic::new(path));
            assert!(refused.is_err(), "{path:?}");
        }
    }

    #[test]
    fn a_constant_topic_is_checked_as_it_compiles() {
        const BROWSER: Topic = Topic::new("browser");
        assert_eq!(BROWSER.as_str(), "browser");
    }
}
