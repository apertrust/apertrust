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

//! The photo modes' commands (decisions 79 and 124) and the cursors that choose them
//! (decision 104; `docs/cursors.md`): a picker's command sent and shown at once, the photo
//! mode on turned off, and what the cursors' readiness reads of the photo and the cursor
//! chosen ask of the photo modes each frame. The cursors' own state is the shell's.

use std::path::Path;
use std::time::Instant;

use apertrust_engine::session::photo_modes::PhotoGesture;
use apertrust_engine::session::{
    Command, ControlValue, PhotoModeCommand, PhotoModeKind, PhotoModeRef, PickKeys,
};
use apertrust_tools::processing::rotate_and_perspective::{
    FREEHAND_ROTATION, ROTATE_AND_PERSPECTIVE, ROTATION,
};
use apertrust_tools::{AdjustDef, messages};
use apertrust_ui::components::PickerAction;
use apertrust_ui::pointer::{self, Pointer};
use apertrust_ui::translator;
use eframe::egui;

use crate::photo_modes::{self, adjust, reading};
use crate::tool_panel::Change;
use crate::{App, controls_opening, crop, cursors, pickers, view_only_words};

/// Where the Guides are drawn ([`App::guides_drawn`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GuidesAt {
    /// Over the whole photo.
    Photo,
    /// Inside the frame of the Adjust photo mode on, as Crop's.
    Frame,
}

impl App {
    /// Sends a colour picker's command (decision 79) and shows what it asks at once: a
    /// picker turned on, with the focus moved to the photo, or the photo mode on off, and a
    /// region moved; the
    /// live region waits for the reading of a command that applies one, and the save
    /// state, for a command that completes a change, for the values its pick reports.
    pub(crate) fn send_picker(&mut self, command: PhotoModeCommand, ctx: &egui::Context) -> u64 {
        // The person's own `Off`, from the picker's button or its keys on the photo, is
        // said by nothing more (decision 104).
        let off = command == PhotoModeCommand::Off;
        let showing = pickers::Showing::of(&command, self.mirror.tools());
        // A tool's pick is a change on the edit, which the session answers with a
        // write, or the edit reported held where it wrote nothing; the Colour picker's
        // writes nothing.
        let completes = pickers::completes_edit(&command, self.mirror.pickers.active());
        let number = self.session.send(Command::PhotoMode(command.clone()));
        let tools = self.mirror.tools();
        self.mirror.photo_modes.sent(number, &command, tools);
        if off {
            self.shell
                .cursors
                .mode
                .ending(number, cursors::Ended::Asked);
        }
        let mirror = &mut self.mirror;
        if completes {
            mirror.saving.sent(number, true, Instant::now());
        }
        showing.sent(
            number,
            &mut mirror.pickers,
            &mut self.picker_said,
            &mirror.values,
            ctx,
        );
        number
    }

    /// Turns the Adjust photo mode `mode` on (decision 124), from its button or its cursor,
    /// shown at once: an `On` with nothing of a picker's, the picker on, if any, shown off
    /// with it, as the session turns it off.
    pub(crate) fn send_adjust(&mut self, mode: PhotoModeRef) -> u64 {
        let command = PhotoModeCommand::On {
            mode,
            area: false,
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: None,
        };
        let number = self.session.send(Command::PhotoMode(command.clone()));
        let tools = self.mirror.tools();
        self.mirror.photo_modes.sent(number, &command, tools);
        if self.mirror.pickers.active().is_some() {
            self.mirror.pickers.asked(number, None);
        }
        number
    }

    /// The Adjust photo mode on, as the app shows it, where it takes a press on the photo
    /// or reads the photo under the pointer (decisions 124 and 139): the photo mode a press
    /// on the photo, or the Viewer round it, goes to.
    pub(crate) fn adjusting(&self) -> Option<&'static AdjustDef> {
        let on = self.mirror.photo_modes.on()?;
        (on.kind == PhotoModeKind::Adjust)
            .then(|| photo_modes::adjust(self.mirror.tools(), on.mode))
            .flatten()
            .filter(|adjust| adjust::takes_any(adjust) || adjust.reads.is_some())
    }

    /// The icon of the cursor of the Adjust photo mode on where a drag over the photo
    /// rotates it, Freehand rotation's: its pointer there (decision 130).
    pub(crate) fn rotating_icon(&self) -> Option<apertrust_ui::Icon> {
        let adjust = self
            .adjusting()
            .filter(|adjust| adjust.id == FREEHAND_ROTATION)?;
        let cursor = cursors::cursor_of(self.mirror.photo_modes.on()?.mode)?;
        let entry = cursors::registry().entry(cursor)?;
        debug_assert_eq!(entry.mode, Some(adjust.id));
        Some(cursors::icon(entry.def.icon))
    }

    /// The Adjust photo mode on where it reads (decision 139), whose presses fix a place
    /// and whose scroll, where it takes it, is the photo's.
    pub(crate) fn reading(&self) -> Option<&'static AdjustDef> {
        self.adjusting().filter(|adjust| adjust.reads.is_some())
    }

    /// Where the Toolbar's guides go: `None` over the whole photo, else inside the frame of
    /// the Adjust photo mode on that names a setting for them (`AdjustDef::guides`),
    /// `Some(true)` where that setting or the Toolbar's Guides are on.
    pub(crate) fn guides_in_frame(&self) -> Option<bool> {
        let name = self.adjusting()?.guides?;
        let PhotoModeRef::Tool { tool, .. } = self.mirror.photo_modes.on()?.mode else {
            return None;
        };
        let setting = self.shell.tool_settings.get(tool, name);
        Some(self.shell.guides || matches!(setting, Some(ControlValue::Bool(true))))
    }

    /// Whether the level grid shows over the photo (decision 182): while the Adjust photo
    /// mode on declares it (`AdjustDef::level_grid`), Freehand rotation's, for as long as it
    /// is on, and while Rotate and Perspective's Rotation slider is dragged, by the pointer,
    /// by touch or in its popup, until the drag's release or cancel. A key step or a typed
    /// value is no drag, and no other slider's drag shows it.
    pub(crate) fn level_grid(&self) -> bool {
        self.adjusting().is_some_and(|adjust| adjust.level_grid)
            || self.mirror.gesture_on() == Some((ROTATE_AND_PERSPECTIVE, ROTATION))
    }

    /// Where the Toolbar's Guides are drawn now: over the whole photo, inside the frame of
    /// the Adjust photo mode on ([`Self::guides_in_frame`]), or nowhere, with Guides off or
    /// while the level grid shows, which is drawn alone (decision 182).
    pub(crate) fn guides_drawn(&self) -> Option<GuidesAt> {
        if self.level_grid() {
            return None;
        }
        match self.guides_in_frame() {
            None => self.shell.guides.then_some(GuidesAt::Photo),
            Some(true) => Some(GuidesAt::Frame),
            Some(false) => None,
        }
    }

    /// The kind of the photo mode on that takes a press on the photo, which the cursor
    /// chosen leaves it ([`cursors::Mode::press`]): a picker, from either door, or an Adjust
    /// photo mode that takes a gesture.
    pub(crate) fn taking(&self) -> Option<PhotoModeKind> {
        if self.mirror.pickers.active().is_some() {
            Some(PhotoModeKind::Pick)
        } else {
            self.adjusting().map(|_| PhotoModeKind::Adjust)
        }
    }

    /// Sends `step`, a gesture on the photo for the Adjust photo mode on (decision 124),
    /// done at its release, which completes a change the session saves. A new crop's first
    /// gesture on its frame starts with the last aspect chosen, in the same change
    /// ([`crop::before_gesture`]); a drag elsewhere, which the frame shown takes nothing
    /// of, sends nothing, `None`, since the session would read it against the whole
    /// photo; a right-click resets the frame from anywhere.
    pub(crate) fn send_gesture(&mut self, step: &adjust::Step) -> Option<u64> {
        let adjust::Step {
            gesture,
            first,
            done,
            framed,
        } = *step;
        let settings = &self.shell.tool_settings;
        let active = self.mirror.photo_modes.active();
        let new_crop = crop::before_gesture(active, &self.mirror.values, settings);
        if new_crop.is_some() && !framed {
            return None;
        }
        if first && let Some((terms, shown)) = new_crop {
            let number = self.session.send(terms);
            self.mirror.saving.sent(number, false, Instant::now());
            for pending in shown {
                self.pend(number, pending);
            }
        }
        let command = PhotoModeCommand::Gesture { gesture, done };
        let number = self.session.send(Command::PhotoMode(command));
        self.mirror.saving.sent(number, done, Instant::now());
        Some(number)
    }

    /// Sends each of `steps`, gestures on the photo for the Adjust photo mode on, and notes
    /// them for what its live region says ([`adjust::Said`]).
    pub(crate) fn send_steps(&mut self, steps: impl IntoIterator<Item = adjust::Step>) {
        for step in steps {
            let Some(number) = self.send_gesture(&step) else {
                continue;
            };
            if let Some(mode) = self.mirror.photo_modes.active() {
                (self.adjust_said).sent(number, &step, mode, &self.mirror.values);
            }
        }
    }

    /// What the Adjust photo mode's live region says of the gestures let go, as the values
    /// they changed arrive, at `at` in the Viewer.
    pub(crate) fn say_adjusted(&mut self, ui: &mut egui::Ui, at: egui::Pos2) {
        let words = translator(ui.ctx());
        let image = self.mirror.photo.image();
        let tools = self.mirror.tools();
        (self.adjust_said).update(&self.mirror.values, tools, &image, &words);
        adjust::live_region(ui, at, self.adjust_said.text());
    }

    /// The reading Adjust photo mode `adjust` on, over the photo area `area` that `response`
    /// reads, the whole photo's rectangle on the screen `photo`, `pixels` of the frame's
    /// scale: the pointer, the point a click fixes, the scroll the Viewer took from the
    /// input (`scrolled`) and the keys, each sent to the session, its marks drawn with the
    /// system pointer hidden where its cursor is, and its live region (decision 139). The
    /// session's places are sent once it has told the photo mode on with its readings.
    pub(crate) fn reading_on_photo(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        area: egui::Rect,
        photo: egui::Rect,
        pixels: [u32; 2],
        scrolled: &[PhotoGesture],
    ) {
        let ctx = ui.ctx().clone();
        let panning = matches!(
            self.shell.cursors.mode.press(self.taking()),
            cursors::Press::Pan
        );
        let on = reading::Reading {
            area,
            photo,
            reading: self.mirror.photo_modes.reading(),
            marks: self.mirror.photo_modes.marks(),
            panning,
        };
        let told = on.reading.is_some();
        let done = if told {
            reading::on_photo(ui, response, &on)
        } else {
            reading::Done::default()
        };
        // The pointer a mark of the fact asks to hide.
        let pointer_at = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|_| response.hovered());
        if reading::cursor_drawn(&on, pointer_at) {
            pointer::request(&ctx, Pointer::Hidden);
        }
        let words = translator(&ctx);
        let zoom = photo.width() / pixels[0].max(1) as f32;
        let painter = ui.painter_at(area);
        let overlay = apertrust_ui::overlay::Overlay::new(&painter, photo, zoom);
        let focused = ctx.memory(|m| m.has_focus(reading::fixed_id()));
        let tone = pointer_at.filter(|_| reading::cursor_drawn(&on, pointer_at));
        reading::paint(&overlay, photo, on.marks, tone, focused, &words);
        adjust::name_marks(ui, area, photo, on.marks);
        for command in done.commands {
            self.session.send(Command::PhotoMode(command));
        }
        if told {
            let gestures = scrolled.iter().copied().chain(done.scrolls);
            self.send_steps(gestures.map(|gesture| adjust::Step {
                gesture,
                first: true,
                done: true,
                framed: true,
            }));
        }
        self.say_adjusted(ui, area.left_bottom());
    }

    /// Keeps what the cursors' readiness reads of the photo up to date for this frame
    /// (decision 104): why no pick can be made, the photo still opening or open for
    /// viewing only, as a tool's picker button says, the photo open, and the pickers and
    /// the cursors' actions their tools refuse on the values shown, with why, as their
    /// buttons say (decision 27).
    pub(crate) fn follow_cursors(&mut self, ctx: &egui::Context) {
        let words = translator(ctx);
        let why = controls_opening(&self.mirror, &words);
        self.shell.cursors.pick_why = why.or_else(|| view_only_words(&self.mirror, &words));
        self.shell.cursors.pick_photo = self.mirror.photo.asked().map(Path::to_owned);
        let mut tools = self.mirror.values.tools.iter();
        self.shell.cursors.pick_hidden = tools.find(|state| state.hidden).map(|state| state.tool);
        let mut refused = Vec::new();
        for state in &self.mirror.values.tools {
            let Some(tool) =
                (self.mirror.tools().iter()).find(|t| t.definition().tool.id == state.tool)
            else {
                continue;
            };
            let definition = tool.definition();
            let pickers = definition.pickers.iter().map(|picker| picker.id);
            let actions = (definition.tool.cursors.iter()).filter_map(|own| own.does.action());
            for id in pickers.chain(actions) {
                let reported = (state.actions.iter()).find(|action| action.id == id);
                if reported.is_none_or(|action| action.available) {
                    continue;
                }
                let why = (state.unavailable.iter()).find(|why| why.id == id);
                let why = match why {
                    Some(why) => words.text(&messages::unavailable(state.tool, why.why)),
                    None => words.text("preset-option-unavailable"),
                };
                refused.push((state.tool, id, why));
            }
        }
        self.shell.cursors.refused = refused;
        // The states of the tools that declare items for a group's list, as their panels
        // show them: Crop's at the last aspect where it is at -1:-1.
        let mut states = Vec::new();
        for tool in self.mirror.tools() {
            let id = tool.definition().tool.id;
            if tool.definition().tool.well.is_empty() {
                continue;
            }
            if let Some(state) = self.mirror.values.tools.iter().find(|s| s.tool == id) {
                let image = self.mirror.tool_image(id);
                let settings = &self.shell.tool_settings;
                states.push(crate::crop::shown(state, settings, &image).into_owned());
            }
        }
        self.shell.cursors.item_states = states;
    }

    /// Answers a line or an item of a cursor group's list (decision 161): what it runs, by
    /// the path the tool's panel or key takes (an option of a preset row as the row's choice
    /// does, an action as its key does; the line checked writes nothing), then the cursor it
    /// chooses, by the path the cursor's face takes (`Shell::choose_cursor`, so its photo
    /// mode turns on as the face's press does). The option goes first, so the photo mode's
    /// `On` is the last of the choice's commands, as the face's is; the option is one change,
    /// one history step. As the same control in the panel, it ends a picker or photo mode
    /// another tool has on.
    /// A disabled line never comes here, the list emitting none, and an item is disabled
    /// wherever its cursor is not ready (`cursors::ready`), so an option is never written
    /// while its cursor stays unchosen.
    pub(crate) fn well_item(&mut self, pressed: cursors::items::Pressed, ctx: &egui::Context) {
        use crate::tool_panel::Change;
        match pressed.run {
            Some(cursors::items::Run::Preset {
                tool,
                preset,
                option,
            }) => {
                let option = option.to_owned();
                self.change(
                    Change::ApplyPreset {
                        tool,
                        preset,
                        option,
                    },
                    ctx,
                );
            }
            Some(cursors::items::Run::Action { tool, action }) => {
                self.tool_action(tool, action, ctx);
            }
            None => {}
        }
        self.shell.choose_cursor(pressed.cursor, ctx);
    }

    /// The chosen action's cursor, `press`, over the photo area `area`, the whole photo's
    /// rectangle on the screen `photo`, `pixels` of the frame's scale (decision 161): each
    /// click on the photo runs its tool's action once, as the action's button in the tool's
    /// panel does ([`App::tool_action`]), a press `down_on` the photo's slot alone, nothing
    /// else over it taking the click and no popup closing on it; a drag past the click's
    /// threshold runs nothing. Where it cannot act now, a click does nothing. The pointer
    /// over the photo is its icon, or says it cannot act, while the press is still a
    /// click.
    pub(crate) fn action_cursor_on_photo(
        &mut self,
        ui: &mut egui::Ui,
        press: cursors::Press,
        (area, photo, pixels): (egui::Rect, egui::Rect, [u32; 2]),
        down_on: bool,
        hovered: bool,
    ) {
        let cursors::Press::Action {
            tool,
            action,
            cursor,
        } = press
        else {
            return;
        };
        let ctx = ui.ctx().clone();
        let ready = self.shell.cursor_ready(cursor, &ctx).is_ok();
        // A press that only closes a popup, as the frame drew it before or after the photo,
        // is the popup's.
        let dismisses =
            apertrust_ui::popup::any_open(&ctx) || apertrust_ui::popup::closed_by_press(&ctx);
        let down_on = down_on && !dismisses;
        let clicked = cursors::on_photo::clicked(ui, area, down_on);
        let pos = ui.input(|i| i.pointer.hover_pos());
        let over = (hovered || cursors::on_photo::pressing(&ctx)) && ui.rect_contains_pointer(area);
        if let (Some(pos), true) = (pos, over)
            && let Some(entry) = cursors::registry().entry(cursor)
        {
            let zoom = photo.width() / pixels[0].max(1) as f32;
            let painter = ui.painter_at(area);
            let overlay = apertrust_ui::overlay::Overlay::new(&painter, photo, zoom);
            let icon = cursors::icon(entry.def.icon);
            let touch = apertrust_ui::mode(&ctx) == apertrust_ui::Mode::Touch;
            cursors::on_photo::pointer(&ctx, &overlay, icon, pos, area, ready, touch);
        }
        if clicked && ready {
            self.tool_action(tool, action, &ctx);
        }
    }

    /// Does what the person's choice of a cursor this frame asks of the photo modes
    /// (decisions 104 and 124): a cursor other than the photo mode on's, Select by Esc among
    /// them, turns it off; a photo mode's cursor turns it on as its button does, a picker's
    /// the same `On` from the area the picker holds, the well choosing the cursor as the
    /// photo mode turns on.
    pub(crate) fn follow_chosen_cursor(&mut self, ctx: &egui::Context) {
        let active = self.mirror.photo_modes.active();
        if self.shell.cursors.mode.ends(active) {
            self.photo_mode_off(cursors::Ended::Asked, ctx);
        }
        if let Some(PhotoModeRef::Tool { tool, mode: picker }) =
            self.shell.cursors.mode.asked_mode(active)
        {
            let action = PickerAction::On { area: true };
            let keys = PickKeys::default();
            let change = Change::PhotoMode {
                tool,
                picker,
                action,
                keys,
            };
            self.change(change, ctx);
        }
    }

    /// The chosen cursor's face pressed again: a photo mode's cursor turns its photo mode
    /// off, as a second press on its button does (`docs/cursors.md`, The well).
    pub(crate) fn cursor_again(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        if self
            .shell
            .cursors
            .mode
            .again(cursor, self.mirror.photo_modes.active())
        {
            self.photo_mode_off(cursors::Ended::Asked, ctx);
        }
    }

    /// Turns the photo mode on off, of any kind, screen readers hearing `why` as it does.
    pub(crate) fn photo_mode_off(&mut self, why: cursors::Ended, ctx: &egui::Context) {
        let number = self.send_picker(PhotoModeCommand::Off, ctx);
        self.shell.cursors.mode.ending(number, why);
    }
}
