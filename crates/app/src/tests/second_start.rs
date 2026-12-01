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

//! A second start on the same user data folder (decision 89).

use super::*;

/// The alert a refused start raises names its flags, in every language.
#[test]
fn the_running_alert_names_the_flags() {
    let ctx = egui::Context::default();
    for locale in Locale::ALL {
        apertrust_ui::set_locale(&ctx, locale);
        let request = alerts::running_request(&ctx, "--safe-mode");
        assert!(request.message.contains("--safe-mode"), "{locale:?}");
        assert!(request.check().is_ok(), "{locale:?}");
    }
}

/// Another user data folder's name ends the window's title; the platform's, however
/// it is written, shows none (decision 89).
#[test]
fn another_user_data_folder_names_the_window() {
    let folder = crate::testing::settings::Folder::new("window-title");
    let (work, default) = (folder.0.join("work"), folder.0.join("default"));
    for made in [&work, &default] {
        std::fs::create_dir(made).expect("a folder");
    }
    let named = format!("{APP_NAME} — work");
    assert_eq!(window_title(Some(&work), Some(&default)), named);
    assert_eq!(window_title(Some(&work), None), named);
    let roundabout = work.join("..").join("default");
    assert_eq!(window_title(Some(&roundabout), Some(&default)), APP_NAME);
    assert_eq!(window_title(None, Some(&default)), APP_NAME);
}
