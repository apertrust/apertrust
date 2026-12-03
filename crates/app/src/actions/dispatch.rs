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

//! The frame's keys read into the actions they ask for, before anything is drawn.

use eframe::egui::{self, Key, Modifiers, os::OperatingSystem};

use super::keymap::{
    digit_under, held, is_digit, is_function_key, is_letter, same_modifiers, typed_elsewhere,
};
use super::{Action, ActionId, Bound, Shortcut, State, Trigger, scopes};

/// What a focused widget is, for the keys it keeps: from the registry's actions, and from
/// the Mac's menus, which hold none of them while it has focus (`menus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    None,
    /// A button, a slider, a tab: it keeps the keys that move and press.
    Control,
    /// A slider, which keeps a control's keys and those that start a typed value: a digit,
    /// a minus sign and the decimal separators, so the rating's digits rest while it has the
    /// focus and typing "50" never rates the photo (decision 42; `docs/gui.md`, The caption
    /// under the photo).
    Slider,
    /// A text field: it keeps every key that types or edits.
    Text,
}

impl Focus {
    /// The focused widget's kind in `ctx`. The zoomed photo's focus stop keeps no keys, so
    /// Alt with the arrows move it and the arrows change the photo as anywhere.
    pub fn of(ctx: &egui::Context) -> Focus {
        let focused = ctx.memory(|m| m.focused());
        if ctx.text_edit_focused() {
            Focus::Text
        } else if apertrust_ui::components::takes_digits(ctx) {
            Focus::Slider
        } else if focused.is_some_and(|id| id != crate::zoom::photo_view_id()) {
            Focus::Control
        } else {
            Focus::None
        }
    }

    /// Whether the focused widget keeps `key` for itself: the widget scope, narrower than
    /// any action's. A control keeps the arrows with Ctrl on Windows and Linux too, a
    /// slider's, the curve's and the equalizer's tenth of a step, never with the Mac's Cmd;
    /// on the Mac that tenth is Option's, which no shortcut of a control's keys takes.
    pub fn keeps(self, key: Key, modifiers: Modifiers) -> bool {
        // Insert and + add a point to a focused curve.
        const CONTROL: [Key; 16] = [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Space,
            Key::Enter,
            Key::Tab,
            Key::Escape,
            Key::Backspace,
            Key::Delete,
            Key::Insert,
            Key::Plus,
        ];
        // What a text field does with Ctrl: select all, the clipboard, undo, moving and
        // deleting by word.
        const TEXT: [Key; 14] = [
            Key::A,
            Key::C,
            Key::V,
            Key::X,
            Key::Z,
            Key::Y,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Home,
            Key::End,
            Key::Backspace,
            Key::Delete,
        ];
        let command = modifiers.ctrl || modifiers.command || modifiers.mac_cmd;
        let arrow = matches!(
            key,
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
        );
        // Ctrl on Windows and Linux is egui's command without the Mac's Cmd.
        let finer = modifiers.command && !modifiers.mac_cmd;
        match self {
            Focus::None => false,
            Focus::Control if arrow && finer => true,
            Focus::Control => !command && CONTROL.contains(&key),
            Focus::Slider => {
                let starts = is_digit(key) || matches!(key, Key::Minus | Key::Period | Key::Comma);
                Focus::Control.keeps(key, modifiers) || (!command && starts)
            }
            Focus::Text if command => TEXT.contains(&key),
            // F6 and F11 still work while typing.
            Focus::Text => !is_function_key(key),
        }
    }
}

/// What the keyboard asked for this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// The actions whose keys were pressed and that can run, in order.
    pub pressed: Vec<ActionId>,
    /// The hold actions whose keys are down and that can run.
    pub held: Vec<ActionId>,
}

/// The narrowest of `registry`'s actions `key` belongs to, whether it can run or not. In a
/// scope, a shortcut naming Shift exactly wins over one the extra Shift a symbol needs
/// allows ([`Shortcut::matches_exactly`]), so Ctrl++ on a US keyboard is Ctrl+Shift+=.
fn bound<'a>(
    Bound { registry, keymap }: Bound<'a>,
    state: &State,
    (key, physical): (Key, Option<Key>),
    modifiers: Modifiers,
    mac: bool,
) -> Option<&'a Action> {
    let exactly = |s: &Shortcut| s.matches_exactly(key, physical, modifiers, mac);
    let allowed = |s: &Shortcut| s.matches(key, modifiers, mac);
    let has =
        |a: &Action, matches: &dyn Fn(&Shortcut) -> bool| keymap.keys(a.id).iter().any(matches);
    scopes(state).find_map(|scope| {
        let ours = || registry.all().filter(move |a| a.scope == scope);
        (ours().find(|a| has(a, &exactly))).or_else(|| ours().find(|a| has(a, &allowed)))
    })
}

/// A key press as [`read`] meets it.
struct Press<'a> {
    key: Key,
    physical: Option<Key>,
    modifiers: Modifiers,
    /// What it typed: egui-winit sends that right after the press.
    typed: Option<&'a str>,
}

/// The action a press belongs to, whether it can run or not. None when the focused widget
/// keeps the key, or a letter's press typed another key's character (AltGr).
fn press_action<'a>(
    keys: Bound<'a>,
    state: &State,
    focus: Focus,
    press: &Press<'_>,
    mac: bool,
) -> Option<&'a Action> {
    let foreign =
        is_letter(press.key) && press.typed.is_some_and(|t| typed_elsewhere(press.key, t));
    if focus.keeps(press.key, press.modifiers) || foreign {
        return None;
    }
    let found = digit_under(press.key, press.physical)
        .and_then(|digit| bound(keys, state, (digit, press.physical), press.modifiers, mac))
        .or_else(|| {
            bound(
                keys,
                state,
                (press.key, press.physical),
                press.modifiers,
                mac,
            )
        })?;
    // While a task inside the main window holds it, Close's keys close the task as Close
    // Window does: Ctrl+W on Windows and Linux, where Close Window has none of its own
    // (decision 114). Close rests there anyway. Elsewhere they stay Close's: with nothing
    // open, on the start window, they rest.
    match found.id {
        ActionId::CLOSE if state.inside => keys.registry.action(ActionId::CLOSE_WINDOW),
        _ => Some(found),
    }
}

/// Takes out of `events` the presses that belong to an action, with `focus` the focused
/// widget's kind and `mac` the platform's, and returns the actions they asked for that can
/// run in `state`, in order. Keys the focused widget keeps stay, and so does every key no
/// action has.
fn take_presses(
    events: &mut Vec<egui::Event>,
    keys: Bound<'_>,
    state: &State,
    focus: Focus,
    mac: bool,
) -> Vec<ActionId> {
    let mut pressed = Vec::new();
    let mut taken = Vec::with_capacity(events.len());
    for (i, event) in events.iter().enumerate() {
        let egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat,
            modifiers,
        } = *event
        else {
            taken.push(false);
            continue;
        };
        let typed = match events.get(i + 1) {
            Some(egui::Event::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        let press = Press {
            key,
            physical: physical_key,
            modifiers,
            typed,
        };
        // A plain Escape stays with the widget that had the keys as the last frame ended,
        // which egui has taken the focus from already: a field's cancel, a list's close.
        if key == Key::Escape && modifiers.is_none() && state.escape_kept {
            taken.push(false);
            continue;
        }
        let found = press_action(keys, state, focus, &press, mac);
        if let Some(action) = found {
            let fires = match action.trigger {
                Trigger::Press => !repeat,
                Trigger::Repeat => true,
                Trigger::Hold => false,
            };
            if fires && action.can_run(state) {
                pressed.push(action.id);
            }
        }
        taken.push(found.is_some());
    }
    let mut taken = taken.into_iter();
    events.retain(|_| !taken.next().unwrap_or(false));
    pressed
}

/// The actions the keys a dialog's own window left alone ask for (`docs/gui.md`, How a
/// dialog is built now): its window has no keymap, so what it did not take reaches the
/// app's, with `focus` the dialog's focused widget, which keeps its own keys, and `state`
/// the app's with the dialog open, which decides what rests. Hold actions never run from
/// there: they are the view's, which rest under a dialog.
pub fn read_from_dialog(
    events: &[egui::Event],
    focus: Focus,
    os: OperatingSystem,
    bound: Bound<'_>,
    state: &State,
) -> Vec<ActionId> {
    let mut events = events.to_vec();
    take_presses(&mut events, bound, state, focus, os == OperatingSystem::Mac)
}

/// Reads the frame's keys before anything is drawn: takes out of egui's input the presses
/// that belong to an action, and reports the actions that can run. Keys the focused widget
/// keeps are left to it, and so is every key no action has.
pub fn read(ctx: &egui::Context, bound: Bound<'_>, state: &State) -> Keys {
    let focus = Focus::of(ctx);
    let mac = ctx.os() == OperatingSystem::Mac;
    let mut keys = Keys::default();
    ctx.input_mut(|input| {
        keys.pressed = take_presses(&mut input.events, bound, state, focus, mac);
        let holds = (bound.registry.all())
            .filter(|a| a.trigger == Trigger::Hold && scopes(state).any(|scope| scope == a.scope));
        for action in holds {
            let down = bound.keymap.keys(action.id).iter().any(|s| {
                input.key_down(s.key)
                    && same_modifiers(input.modifiers, s.modifiers, s.key, mac)
                    && !focus.keeps(s.key, input.modifiers)
            });
            if down && action.can_run(state) {
                keys.held.push(action.id);
            }
        }
    });
    keys
}

/// The keys a focused text field undoes, redoes or selects all of its text with, egui's
/// own whatever keys the actions have, as a press and its release: what Undo, Redo and
/// Select All hand the field when chosen from a menu while it has the focus (decision 39),
/// added to the next frame's input. None for any other action.
pub fn field_keys(id: ActionId, os: OperatingSystem) -> Option<[egui::Event; 2]> {
    let (key, shift) = match id {
        ActionId::UNDO => (Key::Z, Modifiers::NONE),
        ActionId::REDO => (Key::Z, Modifiers::SHIFT),
        ActionId::SELECT_ALL => (Key::A, Modifiers::NONE),
        _ => return None,
    };
    let modifiers = held(Modifiers::COMMAND.plus(shift), os == OperatingSystem::Mac);
    let key = |pressed| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    };
    Some([key(true), key(false)])
}

/// Whether this frame's Tab moves the focus through the window's regions, as F6 does
/// ([`next_widget`]): forward for a plain Tab, back for Shift+Tab, with the focus on none
/// of a dialog's, a sheet's or a popup's widgets, so on none or on a widget the last pass
/// drew on the window itself or a notice over it ([`window_layer`]). egui's own
/// move, through the widgets in the order it met them, is cancelled before any widget
/// takes its turn, the move made after the frame instead. No control of the window's
/// regions keeps Tab for itself; the customise mode's line does, under `state.dialog`.
/// Called before anything is drawn.
pub fn tab(ctx: &egui::Context, state: &State) -> Option<bool> {
    let forward = ctx.input(|i| {
        i.events.iter().rev().find_map(|event| match event {
            egui::Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
                ..
            } if modifiers.is_none() || modifiers.shift_only() => Some(!modifiers.shift),
            _ => None,
        })
    })?;
    let focused = ctx.memory(|m| m.focused());
    let on_window = ctx.viewport(|viewport| {
        focused.is_none_or(|id| {
            (viewport.prev_pass.widgets.get(id)).is_some_and(|w| window_layer(w.layer_id))
        })
    });
    if state.dialog || !on_window {
        return None;
    }
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    Some(forward)
}

/// `widgets`, the focusable widgets in the order egui met them with the part of each in
/// sight, in the order F6 and Tab go through them, each with its region: region by region
/// in `regions`' order, each region's in egui's. A widget's region holds the centre of its
/// part in sight; one outside every region, or with none in sight, scrolled out of its
/// list, goes with the widget before it, as a picker's point on the photo at Fit goes with
/// the viewer bar, and one before any region's is left out.
fn by_region(regions: &[egui::Rect], widgets: &[(egui::Id, egui::Rect)]) -> Vec<(usize, egui::Id)> {
    let mut before = None;
    let mut order: Vec<(usize, egui::Id)> = widgets
        .iter()
        .filter_map(|(id, rect)| {
            let held = |r: &egui::Rect| rect.is_positive() && r.contains(rect.center());
            let region = regions.iter().position(held).or(before);
            before = region;
            Some((region?, *id))
        })
        .collect();
    order.sort_by_key(|(region, _)| *region);
    order
}

/// Whether `layer` is the main window's own, for F6 and Tab: the window's, or a notice's
/// over it, the batch's or the start notice; never a popup's, a tooltip's or a dialog's.
fn window_layer(layer: egui::LayerId) -> bool {
    layer == egui::LayerId::background()
        || layer == crate::batch_notice::layer()
        || layer == crate::recovery::notice_layer()
}

/// The widgets drawn on the main window's own layers that can take focus
/// ([`window_layer`]), in the order egui met them, each with the part of it in sight. A
/// notice's come as one after the last widget its first lies over, the Viewer's: the
/// batch's as this frame drew it, the start notice's as the last pass did, since it is
/// drawn at the frame's end (`App::finish_frame`).
pub fn focusable(ctx: &egui::Context) -> Vec<(egui::Id, egui::Rect)> {
    let on = |widgets: &egui::WidgetRects, layer| -> Vec<(egui::Id, egui::Rect)> {
        (widgets.get_layer(layer))
            .filter(|w| w.enabled && w.visible && w.sense.is_focusable())
            .map(|w| (w.id, w.interact_rect))
            .collect()
    };
    ctx.viewport(|viewport| {
        let (this, last) = (&viewport.this_pass.widgets, &viewport.prev_pass.widgets);
        let mut widgets = on(this, egui::LayerId::background());
        let notices = [
            on(this, crate::batch_notice::layer()),
            on(last, crate::recovery::notice_layer()),
        ];
        for notice in notices {
            let Some((_, first)) = notice.first() else {
                continue;
            };
            let under = (widgets.iter()).rposition(|(_, rect)| rect.contains(first.center()));
            let at = under.map_or(widgets.len(), |at| at + 1);
            widgets.splice(at..at, notice);
        }
        widgets
    })
}

/// The widget F6 moves the focus to: the first that takes focus in the region after the
/// focused widget's, or before it going back, in `regions`' order (the Toolbar, the
/// viewer bar, the Tools panel, the Browser). With nothing focused, F6 starts at the
/// first region and Shift+F6 at the last. `widgets` are the focusable widgets in the order
/// egui met them.
pub fn next_region(
    regions: &[egui::Rect],
    widgets: &[(egui::Id, egui::Rect)],
    focused: Option<egui::Id>,
    forward: bool,
) -> Option<egui::Id> {
    let n = regions.len();
    let order = by_region(regions, widgets);
    let current = focused
        .and_then(|id| order.iter().find(|(_, w)| *w == id))
        .map(|(region, _)| *region);
    (1..=n)
        .map(|k| match (current, forward) {
            (Some(c), true) => (c + k) % n,
            (Some(c), false) => (c + n - k % n) % n,
            (None, true) => k - 1,
            (None, false) => n - k,
        })
        .find_map(|region| {
            (order.iter())
                .find(|(r, _)| *r == region)
                .map(|(_, id)| *id)
        })
}

/// The widget Tab moves the focus to, or Shift+Tab going back: the next in the focused
/// widget's region, past its last the first of the next region that has one, round to
/// the first region after the last, in the order F6 goes through them ([`next_region`]).
/// With nothing focused, or the focus on a widget neither reaches, Tab starts at the
/// first and Shift+Tab at the last.
pub fn next_widget(
    regions: &[egui::Rect],
    widgets: &[(egui::Id, egui::Rect)],
    focused: Option<egui::Id>,
    forward: bool,
) -> Option<egui::Id> {
    let order = by_region(regions, widgets);
    let n = order.len();
    let at = focused.and_then(|id| order.iter().position(|(_, w)| *w == id));
    let next = match (at, forward) {
        (Some(at), true) => (at + 1) % n,
        (Some(at), false) => (at + n - 1) % n,
        (None, true) => 0,
        (None, false) => n.checked_sub(1)?,
    };
    order.get(next).map(|(_, id)| *id)
}

#[cfg(test)]
mod tests;
