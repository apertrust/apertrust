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

//! Show on photo as the shell keeps it (decision 124; `docs/gui.md`, Show on photo): the
//! one tool whose controls the photo shows, or none. It is the app's view state for the
//! run: off at every start, kept across photos and tabs, never in the edit, its history or
//! `settings.toml`.

use crate::Shell;

impl Shell {
    /// The tool whose controls the photo shows, none where no tool's are.
    pub(crate) fn on_photo(&self) -> Option<&'static str> {
        self.on_photo
    }

    /// Toggles `tool`'s Show on photo, as its header's toggle and its action do: on, any
    /// other tool's then off, one at a time; or off. Returns the tool shown now.
    pub(crate) fn toggle_on_photo(&mut self, tool: &'static str) -> Option<&'static str> {
        self.on_photo = (self.on_photo != Some(tool)).then_some(tool);
        self.on_photo
    }
}

#[cfg(test)]
mod tests {
    use apertrust_ui::Locale;
    use eframe::egui::os::OperatingSystem;

    use crate::Shell;
    use crate::settings::Settings;

    fn shell() -> Shell {
        Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix)
    }

    #[test]
    fn no_tool_is_shown_on_the_photo_at_start() {
        assert_eq!(shell().on_photo(), None);
    }

    #[test]
    fn a_tool_s_toggle_shows_it_and_hides_it_again() {
        let mut shell = shell();
        assert_eq!(shell.toggle_on_photo("ashift"), Some("ashift"));
        assert_eq!(shell.toggle_on_photo("ashift"), None);
    }

    #[test]
    fn showing_one_tool_hides_the_other() {
        let mut shell = shell();
        shell.toggle_on_photo("ashift");
        assert_eq!(shell.toggle_on_photo("crop"), Some("crop"));
        assert_eq!(shell.on_photo(), Some("crop"));
    }
}
