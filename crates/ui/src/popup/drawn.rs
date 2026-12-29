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

//! The drawn popups (`docs/gui.md`, The menu bar, The drawn menus). The last popup opened
//! takes its keys out of each frame's input before egui reads it, so they are its own and
//! nothing under it sees them; [`show`] draws every open one and takes the pointer, where
//! the app calls it in the frame. An answer lasts the frame it arrives on, and is gone
//! once read.
//!
//! - A dropdown, `Choice`'s list, opens under its anchor with its end edge on the anchor's
//!   and at least as wide, above it where it would run off the window's bottom, the
//!   chosen option checked and highlighted. Typed text filters it as darktable's combo
//!   boxes do, as `filter` has it: the matches in SemiBold, the other options at half
//!   strength; ↑ and ↓ move the highlight among the options that match and can be chosen;
//!   Enter or Space choose the highlighted one, with text typed Enter the only match that
//!   can be; Backspace takes a character back; Escape closes it.
//! - A grid, a choice of icons ([`grid`]), opens under its anchor with its end edge on the
//!   anchor's; the arrows move its highlight a cell or a row, Enter or Space choose, Escape
//!   closes it; a click or a tap chooses a cell, with no sliding finger.
//! - A menu opens under its anchor on `raised`, with the menus' border and shadow, and a
//!   submenu to the side of its line, towards the end where it fits, else towards the
//!   start.
//! - An item's icon ([`Item::icon()`]) is drawn before its words, `sizes.icon_large` square
//!   in their colour, lit and dimmed with them, after the check marks' room; the words of
//!   every line of its level start after the icons' room, and a level with no icon takes
//!   none.
//! - ↓ and ↑ move through the lines but the separators and headings, disabled ones
//!   included, so screen readers learn they exist; → or Enter opens a submenu and ←
//!   closes it; Enter or Space chooses an item; Escape closes a level, the last giving
//!   the focus back; Tab closes them all; a letter moves to the next line starting with
//!   it.
//! - An item with an alternate shows it in its place while Option (Alt) is held, as
//!   macOS's alternate items do: a click, or Enter with it held, chooses the alternate.
//! - Under the pointer a line is chosen at once, and a submenu opens, or another closes,
//!   once the pointer has rested on it a moment, so it can cross other lines on its way
//!   to a submenu. A press outside closes them all.
//! - In Touch mode a finger pressed on a level chooses the line under it as it slides, as
//!   the pointer does, and lifted takes the line under it as a click would, wherever it
//!   went down; lifted outside every level, it closes them all with nothing chosen
//!   (decision 94; `docs/gui.md`, Touch mode's gestures). A long press, held still, is the
//!   secondary press, and its lift chooses nothing. Standard's press must be let go
//!   on the line it went down on, as egui's click.
//! - The focus is on the chosen line, so screen readers read it, in a menu with its name;
//!   the lines are menu items, a check box for one that can be checked, a submenu's
//!   telling that it opens a menu and whether it is open.

use std::borrow::Cow;
use std::sync::Arc;

use egui::accesskit::{HasPopup, Orientation, Role};
use egui::containers::scroll_area::{DragScroll, ScrollSource};
use egui::os::OperatingSystem;
use egui::style::ScrollAnimation;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Area, Color32, Context, Event, FontFamily, FontId, Frame, Id, Key, Order, Painter, Pos2,
    RawInput, Rect, Response, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

mod search;

use super::{Answer, Entry, Item, Kind, Request, Service, Submenu, filter, grid, slider, words};
use crate::Tip as _;
use crate::access_key::underlined;
use crate::components::{group_label_text, key_scale};
use crate::{Icon, Mode, Theme, fonts, theme, translator};

/// How long the pointer rests on a line before its submenu opens, or another closes.
const PAUSE: f64 = 0.2;

/// The plugin that gives the last popup opened its keys, before each frame. It draws
/// nothing: egui would deadlock, in a debug build, on a widget under the pointer drawn
/// while a plugin runs.
pub(super) struct Drawn;

impl egui::plugin::Plugin for Drawn {
    fn debug_name(&self) -> &'static str {
        "apertrust popups"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        take_keys(ctx, input);
    }
}

/// Every open popup and the answers of this frame, in egui's memory; and the installed
/// service, with the popups it shows and the answers it gave since the last frame.
#[derive(Clone, Default)]
pub(super) struct Popups {
    open: Vec<(Id, Open)>,
    answers: Vec<(Id, Answer)>,
    pub(super) service: Option<Arc<dyn Service>>,
    native: Vec<(Id, Native)>,
    /// The service's answers, each with where the focus goes back, for the next frame.
    arriving: Vec<(Id, Answer, Option<Id>)>,
    /// The frame a press outside the popups closed one, which the rest of that frame still
    /// sees as a press.
    pressed_out: Option<u64>,
}

/// A popup the service shows.
#[derive(Clone)]
struct Native {
    anchor: Rect,
    /// Where the focus goes back as it closes.
    restore: Option<Id>,
}

impl Popups {
    /// Opens `id` as the service's, in place of any popup open under it.
    pub(super) fn open_native(&mut self, id: Id, anchor: Rect, restore: Option<Id>) {
        self.open.retain(|(open, _)| *open != id);
        self.native.retain(|(open, _)| *open != id);
        self.native.push((id, Native { anchor, restore }));
    }

    pub(super) fn is_native(&self, id: Id) -> bool {
        self.native.iter().any(|(open, _)| *open == id)
    }

    /// The service's `answer` for `id`, kept for the next frame, if `id` is still its.
    pub(super) fn answered(&mut self, id: Id, answer: Answer) {
        if let Some(at) = self.native.iter().position(|(open, _)| *open == id) {
            let (_, native) = self.native.remove(at);
            self.arriving.push((id, answer, native.restore));
        }
    }

    pub(super) fn open(
        &mut self,
        id: Id,
        request: Request,
        restore: Option<Id>,
        pointer: Option<Pos2>,
        pass: u64,
        slider: Option<slider::State>,
    ) {
        // Opened again in place of itself, it still gives the focus back to what had it
        // first, not to one of its own lines.
        let restore = self
            .open
            .iter()
            .find(|(open, _)| *open == id)
            .map_or(restore, |(_, open)| open.restore);
        self.open.retain(|(open, _)| *open != id);
        self.native.retain(|(open, _)| *open != id);
        let top = &request.entries;
        let expanded = request.expanded.as_deref().and_then(|wanted| {
            top.iter()
                .position(|entry| matches!(entry, Entry::Submenu(submenu) if submenu.id == wanted))
        });
        let path = match (request.kind, expanded) {
            // The checked option, else the first that can be chosen.
            (Kind::Slider, _) => vec![None],
            // A searchable dropdown's top holds submenus, which the menu's step reaches.
            (Kind::Dropdown, _) if request.search.is_some() => vec![search::start(top)],
            (Kind::Dropdown | Kind::Grid, _) => vec![
                top.iter()
                    .position(
                        |entry| matches!(entry, Entry::Item(item) if item.checked == Some(true)),
                    )
                    .or_else(|| filter::step(top, "", None, 1)),
            ],
            (_, Some(index)) => vec![Some(index), step(entries_of(top, &[Some(index)]), None, 1)],
            (_, None) => vec![step(top, None, 1)],
        };
        self.open.push((
            id,
            Open {
                request,
                path,
                hover: None,
                pointer,
                restore,
                rects: Vec::new(),
                drawn: pass,
                shown: None,
                filter: String::new(),
                flat: None,
                scroll: true,
                finger: false,
                slider,
            },
        ));
    }

    /// Replaces the entries of `id`, if it is open, drawn and searchable, as it opened with
    /// them.
    pub(super) fn replace(&mut self, id: Id, entries: Vec<Entry>) {
        let found = self.open.iter_mut().find(|(open, _)| *open == id);
        let Some((_, open)) = found.filter(|(_, open)| open.request.search.is_some()) else {
            return;
        };
        open.request.entries = entries;
        open.filter.clear();
        open.flat = None;
        open.path = vec![search::start(&open.request.entries)];
        open.scroll = true;
    }

    /// Closes `id`, drawn or the service's, with `answer`; where the focus goes back, if it
    /// was open.
    pub(super) fn close(&mut self, id: Id, answer: Answer) -> Option<Option<Id>> {
        let restore = if let Some(at) = self.open.iter().position(|(open, _)| *open == id) {
            self.open.remove(at).1.restore
        } else {
            let at = self.native.iter().position(|(open, _)| *open == id)?;
            self.native.remove(at).1.restore
        };
        // A slider's last live value is overtaken by how it closed.
        self.answers
            .retain(|(old, answer)| *old != id || !matches!(answer, Answer::Live(_)));
        self.answers.push((id, answer));
        Some(restore)
    }

    /// A slider popup's `value` moved, still open: the answer of this frame, in place of
    /// the last.
    pub(super) fn live(&mut self, id: Id, value: f64) {
        self.answers
            .retain(|(old, answer)| *old != id || !matches!(answer, Answer::Live(_)));
        self.answers.push((id, Answer::Live(value)));
    }

    pub(super) fn pressed_out(&self, frame: u64) -> bool {
        self.pressed_out == Some(frame)
    }

    pub(super) fn any_open(&self) -> bool {
        !self.open.is_empty() || !self.native.is_empty()
    }

    /// Whether `at` is on a level of an open drawn popup as last drawn.
    pub(super) fn covers(&self, at: Pos2) -> bool {
        self.open.iter().any(|(_, open)| open.covers(at))
    }

    /// Every open popup's id, drawn or the service's.
    pub(super) fn open_ids(&self) -> Vec<Id> {
        let drawn = self.open.iter().map(|(id, _)| *id);
        drawn.chain(self.native.iter().map(|(id, _)| *id)).collect()
    }

    pub(super) fn anchor(&self, id: Id) -> Option<Rect> {
        let drawn = self.open.iter().find(|(open, _)| *open == id);
        let native = self.native.iter().find(|(open, _)| *open == id);
        drawn
            .map(|(_, open)| open.request.anchor)
            .or_else(|| native.map(|(_, native)| native.anchor))
    }

    /// The answer of `id`, taken: read once, it is gone.
    pub(super) fn answer(&mut self, id: Id) -> Option<Answer> {
        let at = self
            .answers
            .iter()
            .position(|(answered, _)| *answered == id)?;
        Some(self.answers.remove(at).1)
    }

    fn update(&mut self, id: Id, state: Open) {
        if let Some((_, open)) = self.open.iter_mut().find(|(open, _)| *open == id) {
            *open = state;
        }
    }
}

/// Runs `f` on the popups in egui's memory. It holds the context's lock: `f` must not
/// call the context.
pub(super) fn with<R>(ctx: &Context, f: impl FnOnce(&mut Popups) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Popups>(Id::unique("apertrust-ui popups"))))
}

/// One open popup.
#[derive(Clone)]
struct Open {
    request: Request,
    /// The chosen line of each open level, from the top. Every level but the last shows
    /// the submenu chosen in it as the next level; a submenu the pointer opened has none
    /// chosen yet.
    path: Vec<Option<usize>>,
    /// The line the pointer rests on where resting acts: a submenu's line, or a line of a
    /// level with a submenu open from another; and since when.
    hover: Option<Hover>,
    /// Where the pointer was last frame, so only its moves choose a line.
    pointer: Option<Pos2>,
    /// What had the focus as it opened.
    restore: Option<Id>,
    /// Each level's rectangle as last drawn, for presses outside and a finger's
    /// ([`Open::covers`]).
    rects: Vec<Rect>,
    /// The pass it was opened in or last drawn in ([`show`]).
    drawn: u64,
    /// The pass it was last shown in, so a second [`show`] in a pass leaves it be.
    shown: Option<u64>,
    /// What is typed to filter a dropdown.
    filter: String,
    /// A searchable dropdown's top level while text is typed: the flat list of the items
    /// that match it, in place of the request's entries ([`search::flat`]). None
    /// otherwise.
    flat: Option<Vec<Entry>>,
    /// Whether the chosen line of each level is to be scrolled into view as the level is
    /// drawn: after a key moved it, and as the popup opens.
    scroll: bool,
    /// Whether a finger went down on one of its levels in Touch mode and is not yet lifted
    /// nor held into a long press: lifted, it takes the line under it.
    finger: bool,
    /// A slider popup's state.
    slider: Option<slider::State>,
}

impl Open {
    /// Whether `at` is on one of its levels as last drawn.
    fn covers(&self, at: Pos2) -> bool {
        self.rects.iter().any(|rect| rect.contains(at))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Hover {
    level: usize,
    index: usize,
    since: f64,
}

/// How a popup closes this frame: its answer, and whether the focus goes back.
type Closing = (Answer, bool);

/// Draws every open popup, applies what the pointer did to it, and answers those that
/// close.
pub(super) fn show(ctx: &Context) {
    let open = with(ctx, |popups| popups.open.clone());
    let pass = ctx.cumulative_pass_nr();
    for (id, mut state) in open {
        if state.shown == Some(pass) {
            continue;
        }
        state.shown = Some(pass);
        state.drawn = pass;
        let closing = run(ctx, id, &mut state);
        settle(ctx, id, state, closing);
    }
}

/// Keeps `state` as the popup `id`'s, or closes it, giving the focus back if asked.
fn settle(ctx: &Context, id: Id, state: Open, closing: Option<Closing>) {
    match closing {
        None => with(ctx, |popups| popups.update(id, state)),
        Some((answer, give_back)) => {
            with(ctx, |popups| popups.close(id, answer));
            // A frame without the popup, though nothing else asks for one.
            ctx.request_repaint();
            if give_back && let Some(restore) = state.restore {
                ctx.memory_mut(|m| m.request_focus(restore));
            }
        }
    }
}

fn run(ctx: &Context, id: Id, open: &mut Open) -> Option<Closing> {
    if open.request.kind == Kind::Slider {
        return run_slider(ctx, id, open);
    }
    let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
    if let Some(Some(at)) = press
        && !open.request.inside.contains(at)
        && !open.covers(at)
    {
        let frame = ctx.cumulative_frame_nr();
        with(ctx, |popups| popups.pressed_out = Some(frame));
        return Some((Answer::Dismissed, false));
    }
    if let Some(Some(at)) = press {
        // A grid chooses on a click or a tap alone, with no finger sliding over its cells.
        open.finger =
            crate::mode(ctx) == Mode::Touch && open.request.kind != Kind::Grid && open.covers(at);
    }
    // A long press is the secondary press (decision 94): lifted, it chooses nothing.
    if crate::touch::long_press(ctx).is_some() {
        open.finger = false;
    }
    let pointer = if open.request.kind == Kind::Grid {
        draw_grid(ctx, id, open)
    } else {
        draw(ctx, id, open)
    };
    if let Some(closing) = point(ctx, open, pointer) {
        return Some(closing);
    }
    focus(id, ctx, open);
    None
}

/// A slider popup: drawn, and the pointer applied; its value moving is told as it does.
fn run_slider(ctx: &Context, id: Id, open: &mut Open) -> Option<Closing> {
    let Some(state) = open.slider.as_mut() else {
        return Some((Answer::Dismissed, false));
    };
    let (closing, live) = state.run(ctx, id);
    open.rects = vec![state.frame()];
    if let Some(value) = live {
        with(ctx, |popups| popups.live(id, value));
    }
    closing
}

/// Before a frame: clears the last frame's answers, takes the service's since then as this
/// frame's, giving the focus back where each says, and gives the last popup opened its
/// keys, taken out of the frame's input. A popup the last pass neither opened nor drew is
/// closed and takes none, so a frame that skipped [`show`] never eats a key.
fn take_keys(ctx: &Context, input: &mut RawInput) {
    let (last, restores) = with(ctx, |popups| {
        popups.answers.clear();
        let mut restores = Vec::new();
        for (id, answer, restore) in std::mem::take(&mut popups.arriving) {
            popups.answers.push((id, answer));
            restores.extend(restore);
        }
        (popups.open.last().cloned(), restores)
    });
    for restore in restores {
        ctx.memory_mut(|m| m.request_focus(restore));
    }
    let Some((id, mut open)) = last else {
        return;
    };
    // The pass about to run is the one after the last completed.
    if open.drawn + 1 < ctx.cumulative_pass_nr() {
        with(ctx, |popups| popups.close(id, Answer::Dismissed));
        return;
    }
    let os = ctx.os();
    let slider = open.request.kind == Kind::Slider;
    // What a press with Alt typed stays with it, the app's, so Alt with a menu's access key
    // is read by the letter the layout typed, as ф on a Ukrainian keyboard.
    let mut after_alt = false;
    let (mine, others) = std::mem::take(&mut input.events)
        .into_iter()
        .partition::<Vec<_>, _>(|event| {
            let ours = if slider {
                slider_is_ours(event, os)
            } else {
                is_ours(event)
            } && !(after_alt && matches!(event, Event::Text(_)));
            after_alt =
                matches!(event, Event::Key { pressed: true, modifiers, .. } if modifiers.alt);
            ours
        });
    input.events = others;
    // An app's key, which a slider popup leaves in the input, closes it, putting the value
    // back, before the app runs it (decision 42).
    let app_key = slider && input.events.iter().any(is_app_key);
    if mine.is_empty() && !app_key {
        return;
    }
    let mut closing = if mine.is_empty() {
        None
    } else {
        keys(ctx, &mut open, mine)
    };
    if closing.is_none()
        && app_key
        && let Some(state) = &open.slider
    {
        closing = Some((state.cancelled(), true));
    }
    settle(ctx, id, open, closing);
}

/// What `events`, the popup's keys, do to it, in order.
fn keys(ctx: &Context, open: &mut Open, events: Vec<Event>) -> Option<Closing> {
    open.hover = None;
    open.scroll = true;
    if open.request.kind == Kind::Slider {
        return open
            .slider
            .as_mut()?
            .keys(events, ctx.os(), &translator(ctx));
    }
    if open.request.kind == Kind::Dropdown {
        return if open.request.search.is_some() {
            search::keys(open, events)
        } else {
            dropdown_keys(open, events)
        };
    }
    if open.request.kind == Kind::Grid {
        return grid_keys(open, events);
    }
    for event in events {
        if let Some(closing) = menu_event(open, event) {
            return Some(closing);
        }
    }
    None
}

/// What one of a menu's events does to it: ↑ and ↓ move through the lines of the deepest
/// level, → and Enter open a submenu, Enter and Space choose an item, ← and Escape close a
/// level, Escape at the top and Tab the menu, and a letter moves to the next line starting
/// with it.
fn menu_event(open: &mut Open, event: Event) -> Option<Closing> {
    let level = open.path.len() - 1;
    let entries = entries_of(
        top_of(&open.request.entries, &open.flat),
        &open.path[..level],
    );
    let chosen = open.path[level];
    let line = chosen.and_then(|index| entries.get(index));
    match event {
        Event::Key { key, modifiers, .. } => match key {
            Key::ArrowDown => open.path[level] = step(entries, chosen, 1),
            Key::ArrowUp => open.path[level] = step(entries, chosen, -1),
            Key::ArrowRight | Key::Enter | Key::Space => match line {
                Some(Entry::Submenu(submenu)) => {
                    open.path.push(step(&submenu.entries, None, 1));
                }
                Some(Entry::Item(item))
                    if key != Key::ArrowRight && item.held(modifiers.alt).enabled =>
                {
                    let item = item.held(modifiers.alt);
                    return Some((Answer::Chosen(item.id.clone()), true));
                }
                _ => {}
            },
            Key::ArrowLeft => {
                if level > 0 {
                    open.path.pop();
                }
            }
            Key::Escape => {
                if level == 0 {
                    return Some((Answer::Dismissed, true));
                }
                open.path.pop();
            }
            Key::Tab => return Some((Answer::Dismissed, true)),
            _ => {}
        },
        Event::Text(text) => {
            if let Some(letter) = text.chars().next().filter(|c| !c.is_whitespace()) {
                open.path[level] = starting_with(entries, chosen, letter, level == 0).or(chosen);
            }
        }
        _ => {}
    }
    None
}

/// What `events` do to a grid: the arrows move the highlight a cell or a row, Enter or
/// Space choose the highlighted cell, Escape and Tab close it.
fn grid_keys(open: &mut Open, events: Vec<Event>) -> Option<Closing> {
    let columns = open.request.grid.as_ref().map_or(1, |spec| spec.columns);
    let len = open.request.entries.len();
    for event in events {
        let Event::Key {
            key,
            repeat,
            pressed: true,
            ..
        } = event
        else {
            continue;
        };
        match key {
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                open.path[0] = grid::step(columns, len, open.path[0], key);
            }
            // A held key opening the grid must not choose from it.
            Key::Enter | Key::Space if repeat => {}
            Key::Enter | Key::Space => {
                return match open.path[0].and_then(|at| open.request.entries.get(at)) {
                    Some(Entry::Item(item)) if item.enabled => {
                        Some((Answer::Chosen(item.id.clone()), true))
                    }
                    _ => Some((Answer::Dismissed, true)),
                };
            }
            Key::Escape | Key::Tab => return Some((Answer::Dismissed, true)),
            _ => {}
        }
    }
    None
}

/// What `events` do to a dropdown (`docs/gui.md`, Choice rows: two styles): typed text
/// filters it, ↑ and ↓ move among the options that match and can be chosen, Enter or
/// Space choose.
fn dropdown_keys(open: &mut Open, events: Vec<Event>) -> Option<Closing> {
    let entries = &open.request.entries;
    for event in events {
        match event {
            Event::Key {
                key,
                repeat,
                pressed: true,
                modifiers,
                ..
            } => match key {
                Key::ArrowDown | Key::ArrowUp => {
                    let by = if key == Key::ArrowDown { 1 } else { -1 };
                    let to = filter::step(entries, &open.filter, open.path[0], by);
                    open.path[0] = to.or(open.path[0]);
                }
                // A held key opening the list must not choose from it.
                Key::Enter | Key::Space if repeat => {}
                // Once text is typed a space is part of it, from its own text event.
                Key::Space if !open.filter.is_empty() => {}
                Key::Enter | Key::Space => {
                    // The option shown: its alternate where Alt is held with the key.
                    let chosen = if open.filter.is_empty() {
                        // The highlighted option, which starts on the chosen one, so a bare
                        // Enter just closes; one that cannot be chosen closes it too.
                        match open.path[0].and_then(|at| entries.get(at)) {
                            Some(Entry::Item(item)) if item.held(modifiers.alt).enabled => {
                                Some(item.held(modifiers.alt))
                            }
                            _ => return Some((Answer::Dismissed, true)),
                        }
                    } else if open.request.typed {
                        // Only the option whose words it is, whatever the case, as
                        // darktable's editable combobox: a part of one is the caller's.
                        filter::whole_choice(entries, &open.filter)
                            .map(|item| item.held(modifiers.alt))
                            .filter(|item| item.enabled)
                    } else {
                        filter::only_choice(entries, &open.filter)
                            .map(|item| item.held(modifiers.alt))
                            .filter(|item| item.enabled)
                    };
                    // Several matches, or none that can be chosen: darktable keeps the list
                    // open for more typing, but for a list that takes the text itself.
                    match chosen {
                        Some(item) => return Some((Answer::Chosen(item.id.clone()), true)),
                        None if open.request.typed && !open.filter.is_empty() => {
                            return Some((Answer::Typed(open.filter.clone()), true));
                        }
                        None => {}
                    }
                }
                Key::Backspace | Key::Delete => {
                    if open.filter.pop().is_some() {
                        retarget(entries, &open.filter, &mut open.path[0]);
                    }
                }
                Key::Escape | Key::Tab => return Some((Answer::Dismissed, true)),
                _ => {}
            },
            Event::Text(text) => {
                let before = open.filter.len();
                for c in text.chars().filter(|c| !c.is_control()) {
                    // A space starts nothing; the Space key chooses. A list that takes typed
                    // text keeps every character, matching an option or not.
                    if c == ' ' && open.filter.is_empty() {
                        continue;
                    }
                    if open.request.typed {
                        open.filter.push(c);
                    } else {
                        open.filter = filter::typed(entries, &open.filter, c);
                    }
                }
                if open.filter.len() != before {
                    retarget(entries, &open.filter, &mut open.path[0]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Moves a dropdown's `highlight` to the first option that matches `typed` and can be
/// chosen, unless it is on one.
fn retarget(entries: &[Entry], typed: &str, highlight: &mut Option<usize>) {
    let on_one = highlight
        .and_then(|at| entries.get(at))
        .is_some_and(|entry| filter::reachable(entry, typed));
    if !on_one && let Some(first) = filter::step(entries, typed, None, 1) {
        *highlight = Some(first);
    }
}

/// Whether the popup takes `event`: text typed, or a press of any key without Ctrl, Cmd
/// or Alt but the F-keys, so nothing under it acts on a letter typed to find a line, and
/// Enter with Alt alone, which chooses an item's alternate. A key with a modifier and the
/// F-keys stay the app's, and so does the text a press with Alt typed ([`take_keys`]).
fn is_ours(event: &Event) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            !(modifiers.ctrl || modifiers.command || modifiers.mac_cmd)
                && (!modifiers.alt || *key == Key::Enter)
                && !is_function_key(*key)
        }
        Event::Text(_) => true,
        _ => false,
    }
}

/// Whether a slider popup takes `event` (`docs/gui.md`, The slider popup): text and
/// pastes, and a key but the F-keys with no Ctrl, Cmd or Alt; the arrows with Shift or the
/// finer modifier (Ctrl, Option on the Mac) too, and Page Up and Down, Home and End but
/// with Ctrl or Cmd, which stay the app's.
fn slider_is_ours(event: &Event, os: OperatingSystem) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => match key {
            Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight => {
                key_scale(os, *modifiers).is_some()
            }
            Key::PageUp | Key::PageDown | Key::Home | Key::End => {
                key_scale(os, *modifiers).is_some() && !(modifiers.command || modifiers.ctrl)
            }
            _ => is_ours(event),
        },
        Event::Text(_) | Event::Paste(_) => true,
        _ => false,
    }
}

/// Whether `event`, left in the input by a slider popup, is a key press the app acts on.
fn is_app_key(event: &Event) -> bool {
    matches!(event, Event::Key { pressed: true, .. })
}

/// F1 to F35.
fn is_function_key(key: Key) -> bool {
    key.name()
        .strip_prefix('F')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// What the pointer did to the lines this frame.
#[derive(Default)]
struct Pointer {
    /// A line it moved over, by level and index.
    hovered: Option<(usize, usize)>,
    /// A line clicked, or a finger lifted on.
    clicked: Option<(usize, usize)>,
    /// A finger was lifted outside every level.
    lifted_outside: bool,
}

/// Draws each open level, the next to the side of the line it opens from.
#[expect(
    clippy::too_many_lines,
    reason = "one pass over the open levels: a level's size, place, filter line and lines"
)]
fn draw(ctx: &Context, id: Id, open: &mut Open) -> Pointer {
    let t = theme(ctx);
    let mut pointer = Pointer::default();
    let at = ctx.input(|i| i.pointer.hover_pos());
    let moved = at.is_some() && at != open.pointer;
    open.pointer = at;
    let lifted = lifted(ctx, open);
    let alt = ctx.input(|i| i.modifiers.alt);
    let screen = ctx.content_rect();
    let deepest = open.path.len() - 1;
    let mut rects = Vec::with_capacity(open.path.len());
    // The line the level being drawn opens from, its id and its level's rectangle.
    let mut parent: Option<(Rect, Id, Rect)> = None;
    for level in 0..open.path.len() {
        let entries = entries_of(
            top_of(&open.request.entries, &open.flat),
            &open.path[..level],
        );
        let submenu = level.checked_sub(1).and_then(|above| {
            let index = open.path[above]?;
            match entries_of(
                top_of(&open.request.entries, &open.flat),
                &open.path[..above],
            )
            .get(index)
            {
                Some(Entry::Submenu(submenu)) => Some(submenu),
                _ => None,
            }
        });
        let area_id = match submenu {
            Some(submenu) => id.with(("submenu", &submenu.id)),
            None => id.with("menu"),
        };
        // A submenu's name is its line's words.
        let name = match submenu {
            Some(submenu) if level == 1 => words(&submenu.text).0,
            Some(submenu) => submenu.text.clone(),
            None => open.request.name.clone(),
        };
        let dropdown = open.request.kind == Kind::Dropdown;
        // A list that takes typed text shows what is typed on a line over its options, a
        // searchable one its line always, with its hint while nothing is typed.
        let searchable = open.request.search.as_ref();
        let typed_line = if dropdown
            && level == 0
            && (searchable.is_some() || (open.request.typed && !open.filter.is_empty()))
        {
            t.sizes.menu_line
        } else {
            0.0
        };
        let mut layout = Layout::of(ctx, &t, entries, level == 0, dropdown);
        // The frame's border and margin round the lines.
        let edge = t.spacing.xs + t.shape.popup_hairline;
        let anchor = open.request.anchor;
        if dropdown {
            // At least as wide as what it hangs from.
            layout.width = layout.width.max(anchor.width() - 2.0 * edge);
        }
        // The line's text: what is typed, or the hint of a searchable one while nothing is.
        let line_text = match searchable {
            Some(search) if open.filter.is_empty() => search.hint.as_str(),
            _ => open.filter.as_str(),
        };
        if typed_line > 0.0 {
            // And as wide as the text typed, on its line where the options' words start.
            let typed = ctx.fonts_mut(|f| {
                let font = FontId::proportional(t.text.body);
                f.layout_no_wrap(line_text.to_owned(), font, t.colors.text)
                    .size()
                    .x
            });
            layout.width = layout.width.max(typed + 2.0 * t.spacing.m + layout.words());
        }
        // A searchable level taller than the window's room scrolls, under the filter line;
        // the other popups' levels are as tall as their lines.
        let room = screen.height() - 2.0 * (edge + t.spacing.m) - typed_line;
        let content: f32 = entries.iter().map(|e| line_height(ctx, &t, e)).sum();
        let scrolls = searchable.is_some() && content > room;
        let position = match parent {
            None if dropdown => {
                // Its end edge on the anchor's, under it, or over it where the window's
                // bottom would cut it.
                let size = vec2(
                    layout.width + 2.0 * edge,
                    if scrolls { room } else { content } + typed_line + 2.0 * edge,
                );
                let under = anchor.bottom() + t.spacing.xxs;
                let over = anchor.top() - t.spacing.xxs - size.y;
                let y = if under + size.y > screen.bottom() && over >= screen.top() {
                    over
                } else {
                    under
                };
                pos2(anchor.right() - size.x, y)
            }
            None => open.request.anchor.left_bottom() + vec2(0.0, t.spacing.xxs),
            Some((line, _, above)) => {
                let width = layout.width + 2.0 * edge;
                let end = above.right() - t.spacing.xxs;
                let x = if end + width <= screen.right() {
                    end
                } else {
                    above.left() + t.spacing.xxs - width
                };
                pos2(x, line.top() - edge)
            }
        };
        // The line shown chosen: where the pointer rests to close this level's submenu,
        // else the one chosen.
        let shown = open
            .hover
            .filter(|h| h.level == level && level < deepest)
            .map(|h| h.index)
            .or(open.path[level]);
        let mut area = Area::new(area_id)
            .order(Order::Foreground)
            .fixed_pos(position)
            .constrain(true)
            .role(Role::Menu)
            .accessible_name(name);
        if let Some((_, line_id, _)) = parent {
            area = area.accessibility_parent(line_id);
        }
        let mut lines = Vec::new();
        let response = area.show(ctx, |ui| {
            Frame::menu(ui.style())
                .corner_radius(t.shape.menu_radius)
                .inner_margin(t.spacing.xs)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    if typed_line > 0.0 {
                        let hint = open.filter.is_empty() && searchable.is_some();
                        typed_text(ui, &t, &layout, line_text, hint);
                    }
                    let groups = groups_of(entries);
                    let mut draw_lines = |ui: &mut Ui| {
                        for (index, entry) in entries.iter().enumerate() {
                            let open_below = level < deepest && open.path[level] == Some(index);
                            // The line keeps the item's id, so the focus stays on it as
                            // Option shows its alternate and hides it again.
                            let held = held(entry, alt);
                            let line = Line {
                                entry: &held,
                                id: line_id(id, entry, index),
                                chosen: shown == Some(index),
                                open: open_below,
                                top: level == 0,
                                underline: alt && level == 0,
                                filter: if dropdown { &open.filter } else { "" },
                                group: groups[index],
                            };
                            if let Some(response) = line.show(ui, &t, &layout) {
                                // Keys move the line shown chosen into view.
                                if open.scroll && shown == Some(index) {
                                    let at = ScrollAnimation::none();
                                    response.scroll_to_me_animation(None, at);
                                }
                                lines.push((index, response));
                            }
                        }
                    };
                    if scrolls {
                        let source = ScrollSource {
                            drag: DragScroll::Never,
                            ..ScrollSource::default()
                        };
                        ScrollArea::vertical()
                            .max_height(room)
                            .scroll_source(source)
                            .show(ui, |ui| draw_lines(ui));
                    } else {
                        draw_lines(ui);
                    }
                });
        });
        let rect = response.response.rect;
        rects.push(rect);
        parent = None;
        for (index, response) in lines {
            // A finger counts only on a line's visible part (`interact_rect`), never on
            // the part a scrolled list has moved out of view.
            let clicked = match lifted {
                Some(at) => response.interact_rect.contains(at),
                None => response.clicked(),
            };
            if clicked {
                pointer.clicked = Some((level, index));
            }
            // egui hovers nothing else while a press is down, so a finger's line is the one
            // under it.
            let under = if open.finger {
                at.is_some_and(|at| response.interact_rect.contains(at))
            } else {
                response.hovered()
            };
            if moved && under {
                pointer.hovered = Some((level, index));
            }
            if open.path[level] == Some(index) {
                parent = Some((response.rect, response.id, rect));
            }
        }
    }
    open.rects = rects;
    open.scroll = false;
    pointer.lifted_outside = lifted.is_some_and(|at| !open.covers(at));
    pointer
}

/// Draws a grid popup: its cells, and what the pointer did to them.
fn draw_grid(ctx: &Context, id: Id, open: &mut Open) -> Pointer {
    let at = ctx.input(|i| i.pointer.hover_pos());
    let moved = at.is_some() && at != open.pointer;
    open.pointer = at;
    let entries = &open.request.entries;
    let cell = |index: usize| entries.get(index).map_or(id, |e| line_id(id, e, index));
    let shown = grid::show(ctx, id, &open.request, open.path[0], moved, cell);
    let mut pointer = Pointer::default();
    if let Some(shown) = shown {
        open.rects = vec![shown.rect];
        pointer.hovered = shown.hovered.map(|index| (0, index));
        pointer.clicked = shown.clicked.map(|index| (0, index));
    }
    pointer
}

/// Where a finger that went down on a level of `open` was lifted this frame, which ends
/// its press.
fn lifted(ctx: &Context, open: &mut Open) -> Option<Pos2> {
    let (released, at) = ctx.input(|i| (i.pointer.any_released(), i.pointer.interact_pos()));
    let lifted = (open.finger && released).then_some(at).flatten();
    // A cancelled touch has no release: its press stays the finger's until the next one.
    if released {
        open.finger = false;
    }
    lifted
}

/// What the pointer did, applied: a line clicked, or one it rests on.
fn point(ctx: &Context, open: &mut Open, pointer: Pointer) -> Option<Closing> {
    let now = ctx.input(|i| i.time);
    let alt = alt_clicked(ctx);
    let deepest = open.path.len() - 1;
    if pointer.lifted_outside {
        return Some((Answer::Dismissed, true));
    }
    if let Some((level, index)) = pointer.clicked {
        match entries_of(
            top_of(&open.request.entries, &open.flat),
            &open.path[..level],
        )
        .get(index)
        {
            Some(Entry::Item(item)) if item.held(alt).enabled => {
                return Some((Answer::Chosen(item.held(alt).id.clone()), true));
            }
            Some(Entry::Submenu(_)) => {
                open.path.truncate(level + 1);
                open.path[level] = Some(index);
                open.path.push(None);
                open.hover = None;
            }
            _ => {}
        }
        return None;
    }
    if let Some((level, index)) = pointer.hovered {
        let entries = entries_of(
            top_of(&open.request.entries, &open.flat),
            &open.path[..level],
        );
        // A dropdown's highlight is where an option can be chosen: the pointer passes over
        // one that cannot be, which is shown as it is.
        if open.request.kind == Kind::Dropdown
            && matches!(entries.get(index), Some(Entry::Item(item)) if !item.enabled)
        {
            return None;
        }
        let submenu = matches!(entries.get(index), Some(Entry::Submenu(_)));
        let rest = Hover {
            level,
            index,
            since: now,
        };
        if level == deepest {
            open.path[level] = Some(index);
            // Moving along the line it rests on keeps the time it came to it.
            let same = open
                .hover
                .is_some_and(|h| (h.level, h.index) == (level, index));
            if !same {
                open.hover = submenu.then_some(rest);
            }
        } else if open.path[level] == Some(index) {
            // Back on the line whose submenu is open.
            open.hover = None;
        } else if open
            .hover
            .is_none_or(|h| (h.level, h.index) != (level, index))
        {
            open.hover = Some(rest);
        }
    }
    if let Some(hover) = open.hover {
        let waited = now - hover.since;
        if waited >= PAUSE {
            open.path.truncate(hover.level + 1);
            open.path[hover.level] = Some(hover.index);
            let entries = entries_of(
                top_of(&open.request.entries, &open.flat),
                &open.path[..hover.level],
            );
            if matches!(entries.get(hover.index), Some(Entry::Submenu(_))) {
                open.path.push(None);
            }
            open.hover = None;
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after_secs((PAUSE - waited) as f32);
        }
    }
    None
}

/// Puts the focus on the chosen line of the deepest level, or, in a submenu the pointer
/// opened, on the line it opened from.
fn focus(id: Id, ctx: &Context, open: &Open) {
    if open.request.kind == Kind::Slider {
        let track = slider::State::track_id(id);
        ctx.memory_mut(|m| {
            if m.focused() != Some(track) {
                m.request_focus(track);
            }
        });
        return;
    }
    let mut target = None;
    let mut entries = top_of(&open.request.entries, &open.flat);
    for chosen in &open.path {
        let Some((index, entry)) = chosen.and_then(|index| Some((index, entries.get(index)?)))
        else {
            break;
        };
        target = Some(line_id(id, entry, index));
        if let Entry::Submenu(submenu) = entry {
            entries = &submenu.entries;
        }
    }
    let Some(target) = target else {
        return;
    };
    ctx.memory_mut(|m| {
        if m.focused() != Some(target) {
            m.request_focus(target);
        }
    });
}

/// The entries of the first level of a popup: its request's, or the flat list of the
/// matches while text is typed in a searchable dropdown. Fields are taken apart so the
/// caller may change the rest of the popup while it reads them.
fn top_of<'a>(entries: &'a [Entry], flat: &'a Option<Vec<Entry>>) -> &'a [Entry] {
    flat.as_deref().unwrap_or(entries)
}

/// The entries of the level below the chosen submenus of `path`.
fn entries_of<'a>(top: &'a [Entry], path: &[Option<usize>]) -> &'a [Entry] {
    let mut entries = top;
    for chosen in path {
        match chosen.and_then(|index| entries.get(index)) {
            Some(Entry::Submenu(submenu)) => entries = &submenu.entries,
            _ => return &[],
        }
    }
    entries
}

/// Whether the keys and the pointer can reach `entry`: an item or a submenu, never a
/// separator or a heading.
fn reachable(entry: &Entry) -> bool {
    matches!(entry, Entry::Item(_) | Entry::Submenu(_))
}

/// The line `by` lines on from `from`, separators and headings skipped, wrapping round;
/// from none, the first going down and the last going up.
fn step(entries: &[Entry], from: Option<usize>, by: isize) -> Option<usize> {
    let lines: Vec<usize> = (0..entries.len())
        .filter(|&i| reachable(&entries[i]))
        .collect();
    let count = lines.len() as isize;
    if count == 0 {
        return None;
    }
    let at = match from.and_then(|from| lines.iter().position(|&i| i == from)) {
        Some(at) => (at as isize + by).rem_euclid(count),
        None if by > 0 => 0,
        None => count - 1,
    };
    Some(lines[at as usize])
}

/// The next line after `from`, wrapping round, whose words start with `letter`, in a
/// level at the `top` or not.
fn starting_with(entries: &[Entry], from: Option<usize>, letter: char, top: bool) -> Option<usize> {
    let wanted: String = letter.to_lowercase().collect();
    let start = from.map_or(0, |from| from + 1);
    (0..entries.len())
        .map(|i| (start + i) % entries.len())
        .find(|&i| {
            reachable(&entries[i])
                && shown(&entries[i], top)
                    .0
                    .to_lowercase()
                    .starts_with(&wanted)
        })
}

/// A line's words as shown, and its access key with the key's index among them. Only a
/// submenu at the `top` has one, marked by its `&`; every other line is shown as given.
fn shown(entry: &Entry, top: bool) -> (String, Option<(usize, char)>) {
    match entry {
        Entry::Submenu(submenu) if top => words(&submenu.text),
        Entry::Submenu(submenu) => (submenu.text.clone(), None),
        Entry::Item(item) => (item.text.clone(), None),
        Entry::Heading(text) | Entry::Group(text) => (text.clone(), None),
        Entry::Separator => (String::new(), None),
    }
}

/// Whether Alt (Option) was held for a click this frame: as the primary button was let go,
/// by its release's own modifiers, not the input's, which a change later in the frame
/// would have moved on; the input's where no release came, as a screen reader's click.
fn alt_clicked(ctx: &Context) -> bool {
    ctx.input(|i| {
        (i.events.iter().rev())
            .find_map(|event| match event {
                Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                    ..
                } => Some(modifiers.alt),
                _ => None,
            })
            .unwrap_or(i.modifiers.alt)
    })
}

/// `entry` as shown with Option (Alt) held or not, `alt`: an item's alternate in its place
/// while it is held.
fn held(entry: &Entry, alt: bool) -> Cow<'_, Entry> {
    match entry {
        Entry::Item(item) if alt && item.alternate.is_some() => {
            Cow::Owned(Entry::Item(item.held(true).clone()))
        }
        _ => Cow::Borrowed(entry),
    }
}

/// A line's widget id: the popup's with the entry's id, so the focus follows the entry. A
/// title, which takes no focus, is told apart by its place, so two of one text (a group of
/// the built-in presets and one of a person's own) never share an id.
fn line_id(popup: Id, entry: &Entry, index: usize) -> Id {
    match entry {
        Entry::Item(item) => popup.with(("item", &item.id)),
        Entry::Submenu(submenu) => popup.with(("submenu-line", &submenu.id)),
        Entry::Heading(text) => popup.with(("heading", text, index)),
        Entry::Group(text) => popup.with(("group", text, index)),
        Entry::Separator => popup.with("separator"),
    }
}

/// The title of the group each of `entries` is under, if it is: an item indented after a
/// [`Entry::Group`], up to the next line that is not indented.
fn groups_of(entries: &[Entry]) -> Vec<Option<&str>> {
    let mut group = None;
    (entries.iter())
        .map(|entry| {
            group = match entry {
                Entry::Group(title) => Some(title.as_str()),
                Entry::Item(Item { indent: 1.., .. }) => group,
                _ => None,
            };
            group
        })
        .collect()
}

/// The room `levels` levels of indentation take: `spacing.l` a level, as AppKit's menus
/// indent an item.
fn indent_width(t: &Theme, levels: u8) -> f32 {
    f32::from(levels) * t.spacing.l
}

/// A level's measures, from its widest words: the room a check mark takes when a line can
/// be checked, the room an icon takes when an item has one ([`Item::icon()`]), and its width,
/// for the words and the keys or a submenu's chevron.
struct Layout {
    check: f32,
    icon: f32,
    width: f32,
}

impl Layout {
    /// A dropdown's words are measured in SemiBold, which a match is drawn in, so its
    /// width stays as options match and stop matching.
    fn of(ctx: &Context, t: &Theme, entries: &[Entry], top: bool, dropdown: bool) -> Layout {
        let font = if dropdown {
            FontId::new(t.text.body, FontFamily::Name(fonts::SEMIBOLD.into()))
        } else {
            FontId::proportional(t.text.body)
        };
        let measure = |text: &str, font: FontId| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(text.to_owned(), font, t.colors.text)
                    .size()
                    .x
            })
        };
        let mut check = 0.0;
        let mut icon = 0.0;
        let mut words_width: f32 = 0.0;
        let mut end: f32 = 0.0;
        let mut heading: f32 = 0.0;
        for entry in entries {
            match entry {
                // An alternate takes the item's place, so the level is as wide as either.
                Entry::Item(item) => {
                    for item in std::iter::once(item).chain(item.alternate.as_deref()) {
                        if item.checked.is_some() {
                            check = Icon::Check.size() + t.spacing.s;
                        }
                        if item.icon.is_some() {
                            icon = t.sizes.icon_large + t.spacing.s;
                        }
                        let words = measure(&item.text, font.clone());
                        words_width = words_width.max(words + indent_width(t, item.indent));
                        if let Some(detail) = &item.detail {
                            words_width = words_width.max(measure(detail, key_font(t)));
                        }
                        if let Some(keys) = &item.shortcut {
                            end = end.max(measure(keys, key_font(t)));
                        }
                    }
                }
                Entry::Submenu(submenu) => {
                    let words = measure(&shown(entry, top).0, font.clone());
                    words_width = words_width.max(words + indent_width(t, submenu.indent));
                    end = end.max(Icon::Chevron.size());
                }
                Entry::Heading(text) => {
                    heading = heading.max(measure(text, heading_font(t)));
                }
                Entry::Group(text) => {
                    let job = group_label_text(t, text, f32::INFINITY, t.colors.text_secondary);
                    heading = heading.max(ctx.fonts_mut(|f| f.layout_job(job).size().x));
                }
                Entry::Separator => {}
            }
        }
        let gap = if end > 0.0 { t.spacing.xl } else { 0.0 };
        let lines = check + icon + words_width.ceil() + gap + end.ceil();
        // A heading's words start where the check mark does.
        let width = t.spacing.m + lines.max(heading.ceil()) + t.spacing.m;
        Layout { check, icon, width }
    }

    /// How far after the line's padding its words start, but for their indentation: after
    /// the check marks' room and the icons'.
    fn words(&self) -> f32 {
        self.check + self.icon
    }
}

/// What is typed in a list that takes typed text, on its line over the options, where
/// their words start, or `typed` the hint of a searchable one's line, `hint`: read as a
/// label, which the keys never focus and the pointer never chooses.
fn typed_text(ui: &mut Ui, t: &Theme, layout: &Layout, typed: &str, hint: bool) {
    let (id, rect) = ui.allocate_space(vec2(layout.width, t.sizes.menu_line));
    let painter = ui.painter();
    // A hint, the words of a searchable list's line while nothing is typed, is quieter.
    let colour = if hint {
        t.colors.text_secondary
    } else {
        t.colors.text
    };
    let galley =
        painter.layout_no_wrap(typed.to_owned(), FontId::proportional(t.text.body), colour);
    painter.galley(
        pos2(
            rect.left() + t.spacing.m + layout.words(),
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        colour,
    );
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, typed));
}

/// How tall a line of an item is: the theme's `menu_line`, and with a second line under its
/// words ([`Item::detail`](crate::popup::Item::detail())) the small text's height more.
fn line_height(ctx: &Context, t: &Theme, entry: &Entry) -> f32 {
    match entry {
        Entry::Item(item) if item.detail.is_some() => {
            t.sizes.menu_line + ctx.fonts_mut(|f| f.row_height(&key_font(t)))
        }
        _ => t.sizes.menu_line,
    }
}

/// The font of an item's keys, at its end, and of its second line.
fn key_font(t: &Theme) -> FontId {
    FontId::proportional(t.text.small)
}

/// A heading's line: a line high, so a dropdown's height stays its lines'; its words at the
/// line's start in the caption's size and `text_secondary`, as the mock's choices' names.
/// Read as a label, which the keys never focus and the pointer never chooses.
fn heading(ui: &mut Ui, t: &Theme, layout: &Layout, text: &str) {
    let (id, rect) = ui.allocate_space(vec2(layout.width, t.sizes.menu_line));
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(text.to_owned(), heading_font(t), t.colors.text_secondary);
    painter.galley(
        pos2(
            rect.left() + t.spacing.m,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        t.colors.text_secondary,
    );
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
}

/// A group's title line, where a heading's words start, in a group title's capitals
/// (`group_label_text`). Read as a heading, which the keys never focus and the pointer
/// never chooses.
fn group_title(ui: &mut Ui, t: &Theme, layout: &Layout, text: &str) {
    let (id, rect) = ui.allocate_space(vec2(layout.width, t.sizes.menu_line));
    let width = layout.width - 2.0 * t.spacing.m;
    let job = group_label_text(t, text, width, t.colors.text_secondary);
    let painter = ui.painter();
    let galley = painter.layout_job(job);
    painter.galley(
        pos2(
            rect.left() + t.spacing.m,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        t.colors.text_secondary,
    );
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
}

/// The font of a heading's words.
fn heading_font(t: &Theme) -> FontId {
    FontId::proportional(t.text.caption)
}

/// One line of a level.
struct Line<'a> {
    entry: &'a Entry,
    id: Id,
    /// Under the pointer or the keys.
    chosen: bool,
    /// A submenu whose level is open.
    open: bool,
    /// In the level at the top, where a submenu's `&` marks its access key.
    top: bool,
    /// Underline an access key: Alt is held, and the line is at the top.
    underline: bool,
    /// What is typed to filter a dropdown, empty when nothing is or it is not one.
    filter: &'a str,
    /// The title of the group the item is indented under ([`Entry::Group`]).
    group: Option<&'a str>,
}

impl Line<'_> {
    /// Draws it; its response, but for a separator.
    fn show(self, ui: &mut Ui, t: &Theme, layout: &Layout) -> Option<Response> {
        if let Entry::Separator = self.entry {
            let (id, rect) = ui.allocate_space(vec2(layout.width, t.spacing.m + t.spacing.xxs));
            ui.painter().hline(
                rect.x_range().shrink(t.spacing.m),
                rect.center().y,
                Stroke::new(t.shape.popup_hairline, t.colors.menu_edge),
            );
            // Read as a separator, which the keys never focus. Read-only: a menu's separator
            // never moves, as a splitter between panes can.
            ui.interact(rect, id, Sense::hover())
                .widget_info(|| WidgetInfo::new(Role::Splitter));
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_orientation(Orientation::Horizontal);
                node.set_read_only();
            });
            return None;
        }
        if let Entry::Heading(text) = self.entry {
            heading(ui, t, layout, text);
            return None;
        }
        if let Entry::Group(text) = self.entry {
            group_title(ui, t, layout, text);
            return None;
        }
        let height = line_height(ui.ctx(), t, self.entry);
        let (_, rect) = ui.allocate_space(vec2(layout.width, height));
        let response = ui.interact(rect, self.id, Sense::click());
        let (shortcut, checked, enabled) = match self.entry {
            Entry::Item(item) => (item.shortcut.as_deref(), item.checked, item.enabled),
            _ => (None, None, true),
        };
        let (radio, detail, icon) = match self.entry {
            Entry::Item(item) => (item.radio, item.detail.as_deref(), item.icon),
            _ => (false, None, None),
        };
        // The words' row, at the line's top; a second line under them in the rest.
        let words_row = Rect::from_min_size(rect.min, vec2(rect.width(), t.sizes.menu_line));
        let (shown, access_key) = shown(self.entry, self.top);
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if self.chosen {
                painter.rect_filled(rect, t.shape.radius_large, t.colors.menu_hover);
            }
            let (colour, secondary) = if !enabled {
                (t.colors.text_disabled, t.colors.text_disabled)
            } else if self.chosen {
                (t.colors.text_on_menu_hover, t.colors.text_on_menu_hover)
            } else {
                (t.colors.text, t.colors.text_secondary)
            };
            let mut x = rect.left() + t.spacing.m;
            let middle = words_row.center().y;
            if checked == Some(true) {
                // The leading mark is a step quieter than its words until the line is lit.
                let mark = if self.chosen { colour } else { secondary };
                paint_at(painter, Icon::Check, Icon::Check.size(), x, middle, mark);
            }
            // The check mark stays at the line's edge; the icon and the words are indented.
            x += layout.check;
            if let Entry::Item(Item { indent, .. }) | Entry::Submenu(Submenu { indent, .. }) =
                self.entry
            {
                x += indent_width(t, *indent);
            }
            if let Some(icon) = icon {
                // In the words' colour, dimmed and lit with them.
                paint_at(painter, icon, t.sizes.icon_large, x, middle, colour);
            }
            x += layout.icon;
            let key = access_key.filter(|_| self.underline);
            let job = if self.filter.is_empty() {
                underlined(&shown, key, t, colour)
            } else {
                filtered(&shown, self.filter, t, colour, enabled)
            };
            let galley = painter.layout_job(job);
            painter.galley(
                pos2(x, words_row.center().y - galley.size().y / 2.0),
                galley,
                colour,
            );
            if let Some(detail) = detail {
                let galley = painter.layout_no_wrap(detail.to_owned(), key_font(t), secondary);
                let at = pos2(x, words_row.bottom() - t.spacing.xxs);
                painter.galley(at, galley, secondary);
            }
            let end = rect.right() - t.spacing.m;
            if let Some(keys) = shortcut {
                let galley = painter.layout_no_wrap(keys.to_owned(), key_font(t), secondary);
                painter.galley(
                    pos2(
                        end - galley.size().x,
                        words_row.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    secondary,
                );
            } else if let Entry::Submenu(_) = self.entry {
                let size = Icon::Chevron.size();
                Icon::Chevron.paint(
                    painter,
                    Rect::from_center_size(
                        pos2(end - size / 2.0, rect.center().y),
                        vec2(size, size),
                    ),
                    secondary,
                );
            }
        }
        // Its accessible name where it has one, else its words, with its group's before
        // them where it is indented under one.
        let grouped;
        let name = match (self.entry, self.group) {
            (
                Entry::Item(Item {
                    accessible_name: Some(name),
                    ..
                }),
                _,
            ) => name,
            (Entry::Item(_), Some(group)) => {
                grouped = format!("{group}, {shown}");
                &grouped
            }
            _ => &shown,
        };
        response.widget_info(|| match checked {
            Some(on) if radio => WidgetInfo::selected(Role::MenuItemRadio, enabled, on, name),
            Some(on) => WidgetInfo::selected(Role::MenuItemCheckBox, enabled, on, name),
            None => WidgetInfo::labeled(Role::MenuItem, enabled, name),
        });
        if let Entry::Item(item) = self.entry
            && let Some(tip) = &item.tip
        {
            response.clone().tip(tip);
        }
        let submenu = matches!(self.entry, Entry::Submenu(_));
        // Its second line is its description to screen readers, its words its name.
        let detail = detail.map(str::to_owned);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            if let Some(detail) = detail {
                node.set_description(detail);
            }
            if submenu {
                node.set_has_popup(HasPopup::Menu);
                node.set_expanded(self.open);
            }
            if let Some(keys) = shortcut {
                node.set_keyboard_shortcut(keys);
            }
            if let Some((_, key)) = access_key {
                node.set_access_key(key.to_string());
            }
        });
        Some(response)
    }
}

/// Paints `icon` `side` points square in `colour`, its start at `x` and its middle at the
/// height `middle`: a line's check mark and its icon.
fn paint_at(painter: &Painter, icon: Icon, side: f32, x: f32, middle: f32, colour: Color32) {
    let rect = Rect::from_min_size(pos2(x, middle - side / 2.0), vec2(side, side));
    icon.paint(painter, rect, colour);
}

/// A dropdown's `text` while `typed` filters it, as darktable draws it: the characters that
/// match in SemiBold and the rest as it is, and an option that matches nothing at half
/// strength. A disabled option is never a match, so it is drawn as it is, dim already.
fn filtered(text: &str, typed: &str, t: &Theme, colour: Color32, enabled: bool) -> LayoutJob {
    let font = FontId::proportional(t.text.body);
    let mut job = LayoutJob::default();
    let found = filter::find(text, typed).filter(|_| enabled);
    let Some(found) = found else {
        let colour = if enabled {
            colour.gamma_multiply(0.5)
        } else {
            colour
        };
        job.append(text, 0.0, TextFormat::simple(font, colour));
        return job;
    };
    let bold = FontId::new(t.text.body, FontFamily::Name(fonts::SEMIBOLD.into()));
    job.append(
        &text[..found.start],
        0.0,
        TextFormat::simple(font.clone(), colour),
    );
    job.append(&text[found.clone()], 0.0, TextFormat::simple(bold, colour));
    job.append(&text[found.end..], 0.0, TextFormat::simple(font, colour));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        vec![
            Item::new("open", "Open").into(),
            Entry::Separator,
            Item::new("export", "Export").enabled(false).into(),
            Submenu::new("recent", "Open Recent", vec![]).into(),
            Item::new("quit", "Quit").into(),
        ]
    }

    #[test]
    fn steps_skip_separators_and_wrap_round() {
        let entries = entries();
        assert_eq!(step(&entries, None, 1), Some(0));
        assert_eq!(step(&entries, None, -1), Some(4));
        assert_eq!(step(&entries, Some(0), 1), Some(2));
        assert_eq!(step(&entries, Some(2), -1), Some(0));
        assert_eq!(step(&entries, Some(4), 1), Some(0));
        assert_eq!(step(&[Entry::Separator], None, 1), None);
    }

    #[test]
    fn steps_and_letters_skip_headings() {
        let entries = vec![
            Entry::Heading("Applies".into()),
            Item::new("all", "All").into(),
            Entry::Heading("Also".into()),
            Item::new("parts", "Parts").into(),
        ];
        assert_eq!(step(&entries, None, 1), Some(1));
        assert_eq!(step(&entries, Some(1), 1), Some(3));
        assert_eq!(step(&entries, Some(3), 1), Some(1));
        assert_eq!(starting_with(&entries, Some(1), 'a', false), Some(1));
    }

    #[test]
    fn steps_and_letters_skip_group_titles() {
        let entries = vec![
            Item::new("plain", "Plain").into(),
            Entry::Group("Portraits".into()),
            Item::new("warm", "Warm").indented(1).into(),
            Entry::Group("Pastels".into()),
            Item::new("soft", "Soft").indented(1).into(),
        ];
        assert_eq!(step(&entries, None, 1), Some(0));
        assert_eq!(step(&entries, Some(0), 1), Some(2));
        assert_eq!(step(&entries, Some(2), 1), Some(4));
        assert_eq!(step(&entries, Some(4), -1), Some(2));
        assert_eq!(step(&entries, Some(2), -1), Some(0));
        assert_eq!(starting_with(&entries, Some(0), 'p', false), Some(0));
        assert_eq!(starting_with(&entries, Some(0), 'w', false), Some(2));
    }

    #[test]
    fn a_letter_finds_the_next_line_starting_with_it() {
        let entries = entries();
        assert_eq!(starting_with(&entries, Some(0), 'o', false), Some(3));
        assert_eq!(starting_with(&entries, Some(3), 'O', false), Some(0));
        assert_eq!(starting_with(&entries, None, 'e', false), Some(2));
        assert_eq!(starting_with(&entries, Some(0), 'z', false), None);
    }
}
