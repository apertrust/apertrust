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

//! The soft keyboard's text, given to egui (decision 122): GameActivity keeps what the
//! keyboard typed as its text input state, and android-activity hands winit a text event as
//! it changes, which winit 0.30 drops. So an egui plugin reads the state before each frame
//! and gives egui what changed since the last, as the keys and text a hardware keyboard
//! would have given ([`typed`]): a Backspace for each character taken back, then the text
//! added. A word the keyboard composes, Ukrainian or Polish as English, comes the same way
//! as it grows, and its correction as the characters it replaces taken back.
//!
//! The keyboard's state starts empty again whenever it could differ from the field's, so a
//! correction never takes back characters the field does not hold ([`afresh`]): as the
//! focus moves, and at a press of the pointer or of a hardware keyboard's key that moves
//! the cursor or the selection, either of which moves it where the keyboard cannot see it. Not at each word committed: the keyboard's next keys can come
//! before it takes the empty state, and typed twice. A field that refuses what is typed, a
//! number field letters, keeps the keyboard's state ahead of it until the next press. The event loop asks for a frame when the state changed ([`changed`], from
//! `launch::Gated`), since winit asks for none. The keyboard shows and hides as egui asks
//! for text input, which winit does on Android.
//!
//! The keyboard's action button, Done, comes as GameActivity's editor action, which winit
//! 0.30 drops too, so it reaches egui as no Enter; a hardware keyboard's Enter does. The
//! composing region is not shown as egui's preedit either: both wait for Touch mode
//! (decision 122, step 5).

use eframe::egui;

/// The events that turn `before`, the text the keyboard had typed, into `after`: a
/// Backspace for each character of `before` past their common start, then the rest of
/// `after` as text. Nothing where they are the same.
pub(crate) fn typed(before: &str, after: &str) -> Vec<egui::Event> {
    let common = before
        .chars()
        .zip(after.chars())
        .take_while(|(b, a)| b == a)
        .count();
    let taken_back = before.chars().count() - common;
    let added: String = after.chars().skip(common).collect();
    let backspace = |pressed| egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let mut events = Vec::new();
    for _ in 0..taken_back {
        events.extend([backspace(true), backspace(false)]);
    }
    if !added.is_empty() {
        events.push(egui::Event::Text(added));
    }
    events
}

/// Whether the keyboard's state is to start empty before this frame's `events`: the focus
/// moved (`moved`), or a pointer or a key that moves the cursor pressed, which may have
/// moved the field's cursor or selection.
pub(crate) fn afresh(moved: bool, events: &[egui::Event]) -> bool {
    use egui::Key;
    moved
        || events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton { pressed: true, .. }
                    | egui::Event::Touch {
                        phase: egui::TouchPhase::Start,
                        ..
                    }
                    | egui::Event::Key {
                        key: Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::ArrowUp
                            | Key::ArrowDown
                            | Key::Home
                            | Key::End
                            | Key::PageUp
                            | Key::PageDown,
                        pressed: true,
                        ..
                    }
            )
        })
}

#[cfg(target_os = "android")]
pub(crate) use bridge::{changed, install};

#[cfg(target_os = "android")]
mod bridge {
    use std::sync::{Arc, Mutex, OnceLock};

    use eframe::egui;
    use egui_winit::winit::platform::android::activity::AndroidApp;
    use egui_winit::winit::platform::android::activity::input::TextInputState;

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
                input.events.extend(super::typed(&seen.text, &now.text));
                seen.text.clone_from(&now.text);
            }
            // A press or a move: the field holds what it took, the keyboard starts again
            // from nothing.
            if super::afresh(moved, &input.events) {
                if !seen.text.is_empty() || moved {
                    seen.app.set_text_input_state(TextInputState::default());
                }
                seen.text.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backspaces(events: &[egui::Event]) -> usize {
        events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Backspace,
                        pressed: true,
                        ..
                    }
                )
            })
            .count()
    }

    fn text(events: &[egui::Event]) -> String {
        events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn what_the_keyboard_added_is_typed_as_text() {
        let events = typed("Wed", "Wedding");
        assert_eq!((backspaces(&events), text(&events).as_str()), (0, "ding"));
        assert!(typed("same", "same").is_empty());
    }

    #[test]
    fn what_it_took_back_is_backspaces_before_its_replacement() {
        // A correction: "wonder" becomes "wander ".
        let events = typed("wonder", "wander ");
        assert_eq!((backspaces(&events), text(&events).as_str()), (5, "ander "));
        assert!(matches!(events.last(), Some(egui::Event::Text(_))));
        // A deletion alone.
        assert_eq!(backspaces(&typed("abc", "a")), 2);
        assert!(text(&typed("abc", "a")).is_empty());
    }

    #[test]
    fn a_press_a_cursor_key_or_a_moved_focus_starts_the_keyboard_afresh() {
        let button = |pressed| egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (press, release) = (button(true), button(false));
        assert!(afresh(false, &[press]));
        assert!(afresh(true, &[]));
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        };
        assert!(afresh(false, &[key(egui::Key::ArrowLeft)]));
        assert!(afresh(false, &[key(egui::Key::End)]));
        // The bridge's own Backspaces, and text, move nothing the keyboard cannot see.
        assert!(!afresh(
            false,
            &[
                release,
                key(egui::Key::Backspace),
                egui::Event::Text("a".to_owned())
            ]
        ));
    }

    #[test]
    fn a_ukrainian_word_composed_counts_characters_not_bytes() {
        let events = typed("Привіт", "Привітання");
        assert_eq!((backspaces(&events), text(&events).as_str()), (0, "ання"));
        let events = typed("Zażółć", "Zażó");
        assert_eq!((backspaces(&events), text(&events).as_str()), (2, ""));
    }
}
