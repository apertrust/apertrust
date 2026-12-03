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

//! The interface's mode (decision 94, `docs/gui.md`, Touch mode): Standard for a pointer
//! and a keyboard, Touch for a finger, one interface either way. The app sets the mode
//! `interface.mode` gives, as it sets the theme ([`set_mode`]), and a component asks it
//! ([`mode`]) for what Touch mode changes. Touch mode's sizes come with the theme
//! ([`Theme::in_mode`](crate::Theme::in_mode)), so a component reads its tokens as ever.

use apertrust_base::settings::Choice;
use egui::Id;
use egui::os::OperatingSystem;

/// The interface's two modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// For a mouse or a trackpad and a keyboard.
    #[default]
    Standard,
    /// For a finger on a touch screen.
    Touch,
}

/// The Interface setting's options, `interface.mode` (decision 43).
impl Choice for Mode {
    const OPTIONS: &'static [(Mode, &'static str)] =
        &[(Mode::Standard, "standard"), (Mode::Touch, "touch")];
}

impl Mode {
    /// The mode on `os` until the user chooses one: Touch on Android, Standard on Windows,
    /// macOS and Linux. It follows the platform alone, never the hardware.
    pub fn default_on(os: OperatingSystem) -> Mode {
        match os {
            OperatingSystem::Android => Mode::Touch,
            OperatingSystem::Unknown
            | OperatingSystem::IOS
            | OperatingSystem::Nix
            | OperatingSystem::Mac
            | OperatingSystem::Windows => Mode::Standard,
        }
    }

    /// The other mode, as View › Touch Mode switches it.
    pub fn toggled(self) -> Mode {
        match self {
            Mode::Standard => Mode::Touch,
            Mode::Touch => Mode::Standard,
        }
    }

    /// Whether names a setting shows or hides show, `shown` what it says: the Toolbar's
    /// labels (`toolbar.labels`) and the Tools panel's tab names (`tools_panel.tab_names`).
    /// The settings keep what they say.
    pub fn names_shown(self, shown: bool) -> bool {
        shown || self.names_always_shown()
    }

    /// Whether this mode shows those names whatever their settings say: Touch mode does,
    /// since no hover brings their tooltips, so Settings draws their rows disabled in it.
    pub fn names_always_shown(self) -> bool {
        self == Mode::Touch
    }

    /// Whether the Tools panel is a bottom sheet under the photo in a window `window`
    /// points large, in place of a panel at its side: in Touch mode, with the window taller
    /// than wide, portrait.
    pub fn sheet(self, window: egui::Vec2) -> bool {
        self == Mode::Touch && window.y > window.x
    }
}

/// Makes `mode` the one every component asks, and the theme's sizes its own
/// ([`Theme::in_mode`](crate::Theme::in_mode)), from the next frame.
pub fn set_mode(ctx: &egui::Context, mode: Mode) {
    ctx.data_mut(|data| data.insert_temp(mode_id(), mode));
    crate::theme::show(ctx);
}

/// The mode in use; Standard until [`set_mode`] is called.
pub fn mode(ctx: &egui::Context) -> Mode {
    ctx.data(|data| data.get_temp::<Mode>(mode_id()))
        .unwrap_or_default()
}

fn mode_id() -> Id {
    Id::unique("apertrust-ui mode")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decision 94: Touch by default on Android, Standard on the desktops and anywhere
    /// else.
    #[test]
    fn the_mode_until_one_is_chosen_is_touch_on_android_alone() {
        use OperatingSystem::{Android, IOS, Mac, Nix, Unknown, Windows};
        let cases = [
            (Android, Mode::Touch),
            (Windows, Mode::Standard),
            (Mac, Mode::Standard),
            (Nix, Mode::Standard),
            (IOS, Mode::Standard),
            (Unknown, Mode::Standard),
        ];
        for (os, expected) in cases {
            assert_eq!(Mode::default_on(os), expected, "{os:?}");
        }
    }

    /// Touch mode shows the Toolbar's labels and the tabs' names whatever their settings
    /// say; Standard as they say.
    #[test]
    fn touch_mode_always_shows_names() {
        assert!(Mode::Touch.names_always_shown());
        assert!(!Mode::Standard.names_always_shown());
        assert!(Mode::Touch.names_shown(false));
        assert!(Mode::Touch.names_shown(true));
        assert!(!Mode::Standard.names_shown(false));
        assert!(Mode::Standard.names_shown(true));
    }

    /// The Tools panel is a bottom sheet in Touch mode in a portrait window alone: never in
    /// Standard, nor in a landscape or square window.
    #[test]
    fn the_tools_panel_is_a_sheet_in_touch_mode_s_portrait() {
        let (portrait, landscape) = (egui::vec2(800.0, 1200.0), egui::vec2(1200.0, 800.0));
        assert!(Mode::Touch.sheet(portrait));
        assert!(!Mode::Touch.sheet(landscape));
        assert!(!Mode::Touch.sheet(egui::vec2(900.0, 900.0)));
        assert!(!Mode::Standard.sheet(portrait));
    }

    /// The context holds the mode set, Standard before any.
    #[test]
    fn a_component_asks_the_mode_the_app_set() {
        let ctx = egui::Context::default();
        assert_eq!(mode(&ctx), Mode::Standard);
        set_mode(&ctx, Mode::Touch);
        assert_eq!(mode(&ctx), Mode::Touch);
        set_mode(&ctx, mode(&ctx).toggled());
        assert_eq!(mode(&ctx), Mode::Standard);
    }
}
