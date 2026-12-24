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

//! The soft keyboard's text, given to egui through a plugin (decision 122), as
//! `android_logic::text` turns it into egui's events.

use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui;
use egui_winit::winit::platform::android::activity::AndroidApp;
use egui_winit::winit::platform::android::activity::input::TextInputState;

use crate::platform::android_logic::text;

/// The keyboard's text as the last frame took it, and the field it was typed in.
struct Seen {
    app: AndroidApp,
    text: String,
    focus: Option<egui::Id>,
}

/// The bridge's state and the main window's context, for [`changed`].
static BRIDGE: OnceLock<(Arc<Mutex<Seen>>, egui::Context)> = OnceLock::new();

/// The plugin that gives egui the keyboard's text before each frame.
struct Bridge(Arc<Mutex<Seen>>);

/// Gives the main window's context, `ctx`, the soft keyboard's text from `app`'s
/// activity.
pub(crate) fn install(ctx: &egui::Context, app: AndroidApp) {
    let seen = Arc::new(Mutex::new(Seen {
        app,
        text: String::new(),
        focus: None,
    }));
    if BRIDGE.set((Arc::clone(&seen), ctx.clone())).is_ok() {
        ctx.add_plugin(Bridge(seen));
    }
}

/// Asks the main window for a frame where the keyboard's text changed since the last
/// frame took it: called by the event loop each time it has handled what woke it.
pub(crate) fn changed() {
    let Some((seen, ctx)) = BRIDGE.get() else {
        return;
    };
    let Ok(seen) = seen.lock() else {
        return;
    };
    if seen.app.text_input_state().text != seen.text {
        ctx.request_repaint();
    }
}

impl egui::plugin::Plugin for Bridge {
    fn debug_name(&self) -> &'static str {
        "Android text input"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Ok(mut seen) = self.0.lock() else {
            return;
        };
        let focus = ctx.memory(|m| m.focused());
        let moved = focus != seen.focus;
        seen.focus = focus;
        let now = seen.app.text_input_state();
        if now.text != seen.text {
            input.events.extend(text::typed(&seen.text, &now.text));
            seen.text.clone_from(&now.text);
        }
        // A press or a move: the field holds what it took, the keyboard starts again
        // from nothing.
        if text::afresh(moved, &input.events) {
            if !seen.text.is_empty() || moved {
                seen.app.set_text_input_state(TextInputState::default());
            }
            seen.text.clear();
        }
    }
}
