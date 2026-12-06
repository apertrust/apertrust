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

//! Alt pressed and released alone, which opens the menu button's menu on Windows as F10
//! does (decision 39; `docs/gui.md`, The menu button on Windows and Linux), read from the
//! modifier changes egui-winit reports among the frame's events.

use eframe::egui::{self, Modifiers};

/// Whether Alt went down and came up with nothing else between: no key pressed, no text
/// typed, no other modifier at any moment, no pointer button pressed or held, no wheel
/// turned, and the window's focus never changed. So Alt with a letter, an access key, Alt
/// with an arrow, Alt+F4, Alt+Space and Alt+Tab never count, nor AltGr, which Windows
/// reports with Ctrl or winit drops, nor Alt+Shift, Windows' input-language switch,
/// released in either order. It lasts across frames, so a press in one frame and its
/// release in a later one count.
#[derive(Debug, Default)]
pub struct AltAlone {
    /// Whether Alt went down alone, from no modifier, and nothing has come since.
    armed: bool,
    /// The modifiers as the last change left them.
    modifiers: Modifiers,
    /// Whether the Windows key is down, from its own key events: Windows' modifiers leave
    /// it out, and Win+Alt with a key the system takes, as Game Bar's, never reaches the
    /// window, so Alt held with it never counts.
    windows_key: bool,
}

impl AltAlone {
    /// Walks the frame's `events` in order and returns whether Alt was released alone
    /// among them. `blocked` keeps the Alt down this frame from counting: a pointer button
    /// held, a dialog open, or the window asked to close (Alt+F4 reaches egui as a close,
    /// not a key). A release the window's focus changing follows in the same frame never
    /// counts: winit reports the modifiers cleared just before the focus is lost.
    pub fn read(&mut self, events: &[egui::Event], blocked: bool) -> bool {
        if blocked {
            self.armed = false;
        }
        let mut released = false;
        for event in events {
            match event {
                egui::Event::ModifiersChanged(now) => {
                    if self.armed && now.is_none() {
                        released = true;
                        self.armed = false;
                    } else if self.armed && !alt_only(*now) {
                        self.armed = false;
                    } else if !blocked
                        && !self.windows_key
                        && self.modifiers.is_none()
                        && alt_only(*now)
                    {
                        self.armed = true;
                    }
                    self.modifiers = *now;
                }
                egui::Event::WindowFocused(focused) => {
                    released = false;
                    self.armed = false;
                    // Cleared as the focus goes, as egui clears its own; kept as winit
                    // reported them as it comes.
                    if !focused {
                        self.modifiers = Modifiers::NONE;
                        self.windows_key = false;
                    }
                }
                egui::Event::Key {
                    key: egui::Key::SuperLeft | egui::Key::SuperRight,
                    pressed,
                    ..
                } => {
                    self.windows_key = *pressed;
                    self.armed = false;
                }
                // Alt's own press, which egui reports beside the modifiers' change, is
                // no key between; any other is, the Windows key included, which Windows'
                // modifiers leave out.
                egui::Event::Key {
                    key, pressed: true, ..
                } if !matches!(key, egui::Key::AltLeft | egui::Key::AltRight) => {
                    self.armed = false;
                }
                egui::Event::Text(_)
                | egui::Event::PointerButton { .. }
                | egui::Event::MouseWheel { .. } => self.armed = false,
                _ => {}
            }
        }
        released
    }
}

/// Whether `m` is Alt and no other modifier.
fn alt_only(m: Modifiers) -> bool {
    m.alt && !m.shift && !m.ctrl && !m.command && !m.mac_cmd
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, PointerButton, Pos2, Vec2};

    use super::*;

    fn modifiers(m: Modifiers) -> egui::Event {
        egui::Event::ModifiersChanged(m)
    }

    fn key(key: Key, pressed: bool, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        }
    }

    /// Alt with `key` between its press and its release, as egui-winit sends it.
    fn alt_with(key_pressed: Key) -> Vec<egui::Event> {
        vec![
            modifiers(Modifiers::ALT),
            key(key_pressed, true, Modifiers::ALT),
            key(key_pressed, false, Modifiers::ALT),
            modifiers(Modifiers::NONE),
        ]
    }

    /// Whether `frames`, read one after another by one [`AltAlone`], fire in their last.
    fn fires(frames: &[Vec<egui::Event>]) -> bool {
        let mut alt = AltAlone::default();
        let mut last = false;
        for events in frames {
            last = alt.read(events, false);
        }
        last
    }

    /// Alt pressed and released as egui-winit 0.38 reports it on Windows, read from the
    /// app's own log: the modifiers' change, then Alt's own key, each way.
    #[test]
    fn alt_s_own_key_is_no_key_between() {
        let alt = |pressed, now| vec![modifiers(now), key(Key::AltLeft, pressed, now)];
        assert!(fires(&[
            alt(true, Modifiers::ALT),
            alt(false, Modifiers::NONE)
        ]));
        // Held, its repeats change nothing.
        let repeat = egui::Event::Key {
            key: Key::AltLeft,
            physical_key: Some(Key::AltLeft),
            pressed: true,
            repeat: true,
            modifiers: Modifiers::ALT,
        };
        assert!(fires(&[
            alt(true, Modifiers::ALT),
            vec![repeat],
            alt(false, Modifiers::NONE)
        ]));
        // The Windows key held first, then Alt, as Game Bar's Win+Alt+PrtScn: Alt never
        // arms, whatever the system takes of the key between; once Win is up, it counts again.
        let win = |pressed| vec![key(Key::SuperLeft, pressed, Modifiers::NONE)];
        assert!(!fires(&[
            win(true),
            alt(true, Modifiers::ALT),
            alt(false, Modifiers::NONE)
        ]));
        assert!(fires(&[
            win(true),
            win(false),
            alt(true, Modifiers::ALT),
            alt(false, Modifiers::NONE)
        ]));
        // The Windows key between, which Windows' modifiers leave out, still counts.
        assert!(!fires(&[
            alt(true, Modifiers::ALT),
            vec![key(Key::SuperLeft, true, Modifiers::ALT)],
            alt(false, Modifiers::NONE)
        ]));
    }

    #[test]
    fn alt_pressed_and_released_alone_fires() {
        let down = modifiers(Modifiers::ALT);
        let up = modifiers(Modifiers::NONE);
        assert!(fires(&[vec![down.clone(), up.clone()]]));
        assert!(fires(&[vec![down.clone()], vec![], vec![up.clone()]]));
        // A pointer's move between is nothing, and the release fires once.
        let mut alt = AltAlone::default();
        assert!(!alt.read(std::slice::from_ref(&down), false));
        let moved = egui::Event::PointerMoved(Pos2::new(10.0, 10.0));
        assert!(alt.read(&[moved, up.clone()], false));
        assert!(!alt.read(&[], false));
        // And again.
        assert!(alt.read(&[down, up], false));
    }

    #[test]
    fn alt_with_a_key_between_does_not_fire() {
        for pressed in [Key::F, Key::ArrowRight, Key::F4, Key::Space, Key::Tab] {
            assert!(!fires(&[alt_with(pressed)]), "{pressed:?}");
            // Over two frames, the key in the first.
            let mut events = alt_with(pressed);
            let up = events.split_off(3);
            assert!(!fires(&[events, up]), "{pressed:?}");
        }
        // What a key typed.
        let typed = vec![
            modifiers(Modifiers::ALT),
            egui::Event::Text("ą".to_owned()),
            modifiers(Modifiers::NONE),
        ];
        assert!(!fires(&[typed]));
    }

    #[test]
    fn alt_with_another_modifier_does_not_fire() {
        let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
        let alt_shift = Modifiers::ALT | Modifiers::SHIFT;
        // AltGr as Windows reports it, Ctrl first or both at once.
        let alt_gr = [
            modifiers(Modifiers::CTRL),
            modifiers(ctrl_alt),
            modifiers(Modifiers::ALT),
            modifiers(Modifiers::NONE),
        ];
        assert!(!fires(&[alt_gr.to_vec()]));
        let both = [modifiers(ctrl_alt), modifiers(Modifiers::NONE)];
        assert!(!fires(&[both.to_vec()]));
        // Alt+Shift, released Shift first or Alt first.
        for last in [Modifiers::ALT, Modifiers::SHIFT] {
            let events = vec![
                modifiers(Modifiers::ALT),
                modifiers(alt_shift),
                modifiers(last),
                modifiers(Modifiers::NONE),
            ];
            assert!(!fires(&[events]), "{last:?}");
        }
        // Shift then Alt, Shift released before Alt.
        let shift_first = vec![
            modifiers(Modifiers::SHIFT),
            modifiers(alt_shift),
            modifiers(Modifiers::ALT),
            modifiers(Modifiers::NONE),
        ];
        assert!(!fires(&[shift_first]));
        // The command key, as Ctrl is off the Mac.
        let command = vec![
            modifiers(Modifiers::ALT),
            modifiers(Modifiers::ALT | Modifiers::COMMAND),
            modifiers(Modifiers::ALT),
            modifiers(Modifiers::NONE),
        ];
        assert!(!fires(&[command]));
    }

    #[test]
    fn alt_with_the_pointer_does_not_fire() {
        let down = modifiers(Modifiers::ALT);
        let up = modifiers(Modifiers::NONE);
        let press = egui::Event::PointerButton {
            pos: Pos2::new(10.0, 10.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::ALT,
        };
        assert!(!fires(&[vec![down.clone(), press, up.clone()]]));
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::ALT,
        };
        assert!(!fires(&[vec![down.clone(), wheel, up.clone()]]));
        // Alt pressed with a button already held, released after the button.
        let mut alt = AltAlone::default();
        assert!(!alt.read(std::slice::from_ref(&down), true));
        assert!(!alt.read(std::slice::from_ref(&up), false));
        // A close asked while Alt is held, as Alt+F4 asks it.
        let mut alt = AltAlone::default();
        assert!(!alt.read(std::slice::from_ref(&down), false));
        assert!(!alt.read(&[], true));
        assert!(!alt.read(&[up], false));
    }

    #[test]
    fn alt_after_the_window_lost_the_focus_does_not_fire() {
        // Alt+Tab away: winit clears the modifiers, then the focus goes.
        let away = vec![
            modifiers(Modifiers::ALT),
            modifiers(Modifiers::NONE),
            egui::Event::WindowFocused(false),
        ];
        assert!(!fires(&[away]));
        let mut alt = AltAlone::default();
        assert!(!alt.read(&[modifiers(Modifiers::ALT)], false));
        assert!(!alt.read(&[egui::Event::WindowFocused(false)], false));
        assert!(!alt.read(&[modifiers(Modifiers::NONE)], false));
        // Alt+Tab back, Alt still held as the focus comes and released after.
        let back = vec![modifiers(Modifiers::ALT), egui::Event::WindowFocused(true)];
        assert!(!fires(&[back, vec![modifiers(Modifiers::NONE)]]));
    }
}
