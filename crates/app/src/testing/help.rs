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

//! Help's settings and the Apertrust Guide's pages, as Help's and Learn's tests open them.

use crate::settings;

/// The Guide's start page for this build, in British English, at `base`: its version as
/// the build's own gives it, a release's `X.Y` or `development`.
pub fn start_page(base: &str) -> String {
    let version = crate::help::version_of(apertrust_base::program!().version);
    format!("{base}/{version}/en/")
}

/// Help's settings with the Guide's own address agreed to, so Help opens at once.
pub fn agreed() -> settings::Help {
    let url = "https://guide.apertrust.org".to_owned();
    settings::Help {
        url: url.clone(),
        allowed: Some(url),
        samples: None,
    }
}

/// The Guide's page of `topic` for this build, in British English.
pub fn page(topic: &str) -> String {
    format!("{}{topic}/", start_page("https://guide.apertrust.org"))
}
