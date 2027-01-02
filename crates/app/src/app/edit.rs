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

//! The photo's edit as the app changes it: what a tool section, a registry action or a
//! rocker asks, sent to the session and shown at once until a report includes it, the save
//! state waiting for the write; a rating's command; and the Metadata tool's drafts sent
//! before a command that leaves their photos.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use apertrust_engine::session::{Command, PhotoModeCommand, PhotoModeRef, StepSource, Values};
use apertrust_tools::{Controls, ProcessingTool};
use apertrust_ui::components::PickerAction;
use apertrust_ui::translator;
use eframe::egui;

use crate::mirror::PhotoState;
use crate::mirror::pending::Pending;
use crate::tool_panel::Change;
use crate::{App, auto_adjust, crop, cursors, photo_modes, pickers, tool_panel};

impl App {
    /// Sends `writes`, several of `tool`'s controls, as one change whose follow writes run
    /// once over them all ([`Command::SetControls`]), as darktable's aspect callback sets
    /// both terms before it applies the aspect, and shows each at once, kept, until a report
    /// includes it.
    fn set_controls(&mut self, tool: &'static str, writes: &Controls, ctx: &egui::Context) {
        self.set_tools_controls(vec![(tool, writes.clone())], ctx);
    }

    /// Sends `writes`, each several of a tool's controls, as one change: one tool's as its
    /// [`Command::SetControls`], several tools' as one `Step` of them, a step of each tool
    /// in one batch, as an action and the tools that follow it write (decision 27); each
    /// shown at once, kept, until a report includes it.
    fn set_tools_controls(&mut self, writes: Vec<(&'static str, Controls)>, ctx: &egui::Context) {
        let writes: Vec<_> = (writes.into_iter())
            .filter(|(_, controls)| !controls.is_empty())
            .collect();
        let mut commands: Vec<Command> = (writes.iter())
            .map(|(tool, controls)| Command::SetControls {
                tool: (*tool).to_owned(),
                values: (controls.iter())
                    .map(|(control, value)| (control.to_owned(), value.clone()))
                    .collect(),
            })
            .collect();
        let command = match commands.len() {
            0 => return,
            1 => commands.remove(0),
            _ => Command::Step {
                source: StepSource::You,
                note: None,
                commands,
            },
        };
        let number = self.send_edit(command, ctx);
        for (tool, controls) in &writes {
            let values = (controls.iter())
                .map(|(control, value)| (control, value.clone()))
                .collect();
            self.pend(number, Pending::Controls { tool, values });
        }
    }

    /// Sends a change of the edit's values ([`sent`]) and shows it at once until a report
    /// includes it.
    fn send_change(&mut self, change: Change, ctx: &egui::Context) {
        // The tool as shown before a gesture's first change is what its cancel puts back.
        match &change {
            Change::Set {
                tool,
                control,
                done: false,
                ..
            } => self.mirror.gesture_continues(tool, control),
            _ => self.mirror.gesture_ends(),
        }
        let Some((command, shown)) = sent(change) else {
            return;
        };
        let number = self.send_edit(command, ctx);
        for pending in shown {
            self.pend(number, pending);
        }
    }

    /// Shows `pending`, sent as command `number`, until a report includes it
    /// ([`Mirror::pend`]).
    ///
    /// [`Mirror::pend`]: crate::mirror::Mirror::pend
    pub(crate) fn pend(&mut self, number: u64, pending: Pending) {
        self.mirror.pend(number, pending);
    }

    /// Sends what a tool section asks of the session, shown at once until a report
    /// includes it, or applies what it asks of the section's own state. A photo open for
    /// viewing only takes no change of its edit, whose controls and resets are drawn
    /// disabled, nor a tool's picker turned on.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of change a section asks, most a line or a call"
    )]
    pub(crate) fn change(&mut self, change: Change, ctx: &egui::Context) {
        let edits = matches!(
            change,
            Change::Set { .. }
                | Change::Cancel { .. }
                | Change::Reset { .. }
                | Change::Keep { .. }
                | Change::ResetTool { .. }
                | Change::Enable { .. }
                | Change::ApplyPreset { .. }
                | Change::Typed { .. }
                | Change::Field { .. }
                | Change::Action { .. }
                | Change::Compute { .. }
                | Change::Step(_)
                | Change::Preset { .. }
                | Change::PhotoMode {
                    action: PickerAction::On { .. },
                    ..
                }
                | Change::Once { .. }
                | Change::AutoAdjust { .. }
        );
        // Only the open photo's values, once they have arrived, can be changed: not the
        // defaults drawn with no photo or while one opens, nor a photo open for viewing
        // only.
        if edits && !self.mirror.takes_edits() {
            return;
        }
        // No focused tool: a tool's picker on turns off as another tool's control changes
        // or its own section closes (decision 104), before that change.
        let open = |tool: &str| {
            let mut tools = self.mirror.tools().iter().map(|t| &t.definition().tool);
            tools
                .find(|declared| declared.id == tool)
                .is_some_and(|declared| self.shell.section_open(declared))
        };
        if let Some(why) = cursors::ended_by(&change, self.mirror.pickers.active(), open) {
            self.photo_mode_off(why, ctx);
        }
        // A row's refusal of typed text, or a field's of a typed value, lasts until another
        // change, or until the focus leaves the row ([`App::tools_panel`]).
        if !matches!(change, Change::Typed { .. } | Change::Field { .. }) {
            self.panels.forget_refusal();
        }
        match change {
            // Crop's reset sets the last aspect to the original image, its default, where
            // darktable's `gui_reset` sets Freehand, but where `--conf` sets it for the run.
            Change::ResetTool { tool: crop::CROP } => {
                crop::remember(&mut self.shell.tool_settings, crop::ORIGINAL);
                self.send_change(change, ctx);
            }
            // A slider popup's cancel: the tool goes back to how it was shown before the
            // gesture, until a report includes the cancel; no gesture under way sends nothing.
            Change::Cancel { tool } => {
                if let Some(before) = self.mirror.gesture_cancelled(tool) {
                    let command = Command::CancelGesture {
                        tool: tool.to_owned(),
                    };
                    let number = self.send_edit(command, ctx);
                    self.pend(number, Pending::Cancelled { tool, before });
                }
            }
            change @ (Change::Set { .. }
            | Change::Reset { .. }
            | Change::Keep { .. }
            | Change::ResetTool { .. }
            | Change::Step(_)) => self.send_change(change, ctx),
            // A rocker's click, said politely as it is sent (decision 115).
            Change::Enable { .. } => {
                self.shell.say_change(&change, ctx);
                self.send_change(change, ctx);
            }
            // Nothing to show before the session reports it: the option's values are the
            // photo's, which only the session knows.
            Change::ApplyPreset {
                tool,
                preset,
                option,
            } => {
                if (tool, preset) == (crop::CROP, crop::ASPECT)
                    && let Some(terms) = crop::option(&option)
                {
                    crop::remember(&mut self.shell.tool_settings, terms);
                }
                let command = Command::ApplyPreset {
                    tool: tool.to_owned(),
                    preset: preset.to_owned(),
                    option,
                };
                self.send_edit(command, ctx);
            }
            // darktable's button, run on the values shown: each control it writes, one
            // change, shown at once as a slider's is.
            Change::Action {
                tool,
                action,
                values,
            } => self.run_action(tool, action, &values, ctx),
            // A lens list row's list opened: its names asked for, the answer kept for the
            // row. Nothing is changed, so nothing is shown before it comes.
            Change::AskNames { tool, control } => {
                let command = Command::TextChoices {
                    tool: tool.to_owned(),
                    control: control.to_owned(),
                    typed: None,
                };
                let number = self.session.send(command);
                self.panels.names.asked(tool, control, number);
            }
            // Worked out by the session from the reading it holds, one change.
            Change::Compute { tool, compute } => {
                let command = Command::Compute {
                    tool: tool.to_owned(),
                    compute: compute.to_owned(),
                };
                let number = self.send_edit(command, ctx);
                // Only a tool that declares readouts has a reading to wait for.
                let reads = (self.mirror.tools().iter())
                    .find(|declared| declared.definition().tool.id == tool)
                    .is_some_and(|declared| !declared.definition().readouts.is_empty());
                if reads {
                    let before = self.mirror.saving.reported_tool(tool).cloned();
                    self.mirror.readouts.computing(number, tool, before);
                }
            }
            // Text typed in a preset row that takes it: what the tool parses it into, sent
            // as one change, its follow writes once over all; refused, the row shows why
            // until another change.
            Change::Typed { tool, preset, text } => self.typed(tool, preset, &text, ctx),
            // A value typed in a worked field: what the tool writes for it, sent as one
            // change, its follow writes once over all; refused, the field shows why until
            // another change.
            Change::Field { tool, field, value } => self.field(tool, field, value, ctx),
            Change::Toggle { tool, shift } => {
                let mut tools = self
                    .mirror
                    .tools()
                    .iter()
                    .map(|tool| &tool.definition().tool);
                match tools.find(|declared| declared.id == tool) {
                    Some(declared) => self.shell.toggle_section(declared, shift),
                    // Only a section the mirror's tools drew asks; any other is a bug.
                    None => tracing::warn!(target: "control", "no tool {tool} to open or close"),
                }
            }
            Change::Group { tool, group } => self.shell.toggle_group(tool, group),
            Change::More { tool, open } => self.shell.set_group_open(tool, crate::more::OPEN, open),
            Change::ShowAs { tool, shown } => self.shell.set_shown_as(tool, shown),
            Change::Wheel { .. } => self.panels.apply(&change),
            // A picker on that reads the tab shown reads the new one's from its next pick.
            Change::Tab { tool, tab } => {
                self.panels.apply(&change);
                let on = self.mirror.pickers.active();
                if let Some(on) =
                    on.filter(|on| matches!(on, PhotoModeRef::Tool { tool: t, .. } if *t == tool))
                    && let Some(channel) = pickers::channel(self.mirror.tools(), on, tab)
                {
                    let command = PhotoModeCommand::Channel {
                        channel: Some(channel),
                    };
                    self.send_picker(command, ctx);
                }
            }
            // An item of the tool's ⋯, run where it can run then, as its keys run it.
            Change::Run(id) => self.run_actions([id], ctx, &[]),
            Change::Show { tool } => self.shell.reveal(tool, ctx),
            Change::View { tool, view } => self.show_view(tool, view, ctx),
            Change::Preset { tool, item } => self.preset(tool, item, ctx),
            Change::PhotoMode {
                tool,
                picker,
                action,
                keys,
            } => {
                let mode = PhotoModeRef::Tool { tool, mode: picker };
                // An Adjust photo mode's `On` carries nothing of a picker's (decision 124);
                // its `Off` is any photo mode's.
                if matches!(action, PickerAction::On { .. })
                    && photo_modes::adjusts(self.mirror.tools(), mode)
                {
                    self.send_adjust(mode);
                    // Crop's frame chosen, by either door, shows its tool, whose page
                    // follows the frame (`docs/tools/crop.md`, On the photo).
                    if mode == crop::FRAME {
                        self.shell.reveal(tool, ctx);
                    }
                } else {
                    let settings = self.shell.tool_settings.of(tool);
                    let tab = self.panels.tab(tool);
                    let channel = pickers::channel(self.mirror.tools(), mode, tab);
                    let command = pickers::pressed(mode, action, keys, settings, channel);
                    self.send_picker(command, ctx);
                }
            }
            // One reading of the whole photo, applied, the picker never left on.
            Change::Once { tool, picker, keys } => {
                let mode = PhotoModeRef::Tool { tool, mode: picker };
                let settings = self.shell.tool_settings.of(tool);
                let tab = self.panels.tab(tool);
                let channel = pickers::channel(self.mirror.tools(), mode, tab);
                self.send_picker(pickers::once(mode, keys, settings, channel), ctx);
            }
            // The tool's auto adjust, one change of source Auto (decision 143).
            Change::AutoAdjust { tool } => {
                let command = auto_adjust::command(&[tool], &self.shell.tool_settings);
                self.send_edit(command, ctx);
            }
            // A utility's is routed to it as its section is drawn (`utility::route_settings`),
            // never to the tools' settings: one here is a bug, dropped.
            Change::Setting { tool, setting, .. }
                if apertrust_tools::utility::utility(tool).is_some() =>
            {
                debug_assert!(false, "{tool}'s setting {setting} reached the app");
                tracing::warn!(target: "settings", "{tool}: {setting} dropped, not routed to it");
            }
            // Kept as the user moves it; the session takes those its pickers read as the
            // gesture ends, and applies the tool's latest reading again by them, as
            // darktable's settings callback does (`exposure.c:1170-1175`). One no picker
            // reads, as Crop's Show guides, is the app's alone.
            Change::Setting {
                tool,
                setting,
                value,
                done,
            } => {
                self.shell.tool_settings.set(tool, setting, value);
                let settings = self.shell.tool_settings.of(tool);
                if done && settings.iter().any(|(read, _)| *read == setting) {
                    self.send_picker(PhotoModeCommand::Settings { tool, settings }, ctx);
                }
            }
            // Both go together (decision 88); a picker toward it turns off in the session.
            Change::ClearReference {
                tool,
                values,
                photo,
            } => {
                (self.shell.tool_settings).clear_reference(tool, (values, photo));
                let settings = self.shell.tool_settings.of(tool);
                let active = self.mirror.pickers.active();
                let ending = cursors::cleared_by(self.mirror.tools(), tool, &settings, active);
                let number = self.send_picker(PhotoModeCommand::Settings { tool, settings }, ctx);
                if let Some(why) = ending {
                    self.shell.cursors.mode.ending(number, why);
                }
                // A pick measured before it hands no reference back over the clear.
                self.mirror.picked.settings_cleared(tool, number);
            }
        }
    }

    /// darktable's button `action` of `tool`, run on `values`, the values shown: the
    /// controls it writes, and those of the tools that follow it, sent as one change whose
    /// follow writes run once over each tool's, shown at once as a slider's is.
    fn run_action(
        &mut self,
        tool: &'static str,
        action: &'static str,
        values: &Controls,
        ctx: &egui::Context,
    ) {
        let PhotoState::Open(photo) = &self.mirror.photo else {
            return;
        };
        let mut values = values.clone();
        crop::in_place(tool, &mut values, &self.shell.tool_settings);
        // The facts it reads come from the publishing tools as the mirror shows them, and
        // the tools that follow it work from theirs, so a button and its registry action,
        // which both come here, write the same.
        let writes = tool_panel::line_rows::action_writes(
            self.mirror.tools(),
            &self.mirror.values.tools,
            tool,
            action,
            &values,
            &photo.image,
            self.view_only(),
        );
        self.set_tools_controls(writes, ctx);
    }

    /// `text`, typed in `tool`'s preset row `preset`: what the tool parses it into, sent as
    /// one change whose follow writes run once over every control it writes; refused, the
    /// row shows why until another change, or until the focus leaves the row, which has it
    /// as the list closes.
    fn typed(&mut self, tool: &'static str, preset: &'static str, text: &str, ctx: &egui::Context) {
        let image = self.mirror.tool_image(tool);
        let found = (self.mirror.tools().iter()).find(|found| found.definition().tool.id == tool);
        let parsed =
            found.map(|found| catch_unwind(AssertUnwindSafe(|| found.typed(preset, text, &image))));
        match parsed {
            Some(Ok(Ok(controls))) => {
                // Accepted, it ends the refusal the row showed.
                self.panels.forget_refusal();
                if (tool, preset) == (crop::CROP, crop::ASPECT) {
                    let terms = apertrust_tools::processing::crop::ratio(&controls);
                    crop::remember(&mut self.shell.tool_settings, terms);
                }
                self.set_controls(tool, &controls, ctx);
            }
            Some(Ok(Err(why))) => {
                let focused = ctx.memory(|memory| memory.focused());
                self.panels.refuse(tool, preset, why, focused);
            }
            // The tool's code never takes the UI thread down.
            Some(Err(_)) | None => {}
        }
    }

    /// `value`, typed in `tool`'s worked field `field`: the controls the tool's `field`
    /// writes for it on the values shown, sent as one change whose follow writes run once
    /// over them all;
    /// refused, the field shows why until another change, or until the focus moves on from
    /// the widget that had it as the value came.
    fn field(&mut self, tool: &'static str, field: &'static str, value: f32, ctx: &egui::Context) {
        let image = self.mirror.tool_image(tool);
        let state = (self.mirror.values.tools.iter()).find(|state| state.tool == tool);
        let kept = (state.filter(|state| !state.enabled)).map(crate::mirror::pending::values);
        let mut values = match state {
            Some(state) if !state.enabled => crop::off(state),
            Some(state) => crate::mirror::pending::values(state),
            None => Controls::default(),
        };
        crop::in_place(tool, &mut values, &self.shell.tool_settings);
        let written = (self.tool(tool)).map(|found| {
            catch_unwind(AssertUnwindSafe(|| {
                found.field(field, value, &values, &image)
            }))
        });
        match written {
            Some(Ok(Ok(mut controls))) => {
                // An off tool's value works from its defaults: those it leaves unwritten
                // go with it where the tool keeps others, so the result is what the
                // field showed, never mixed with the values kept.
                if let Some(kept) = &kept {
                    for (control, value) in values.iter() {
                        if controls.get(control).is_none() && kept.get(control) != Some(value) {
                            controls.set(control, value.clone());
                        }
                    }
                }
                // Accepted, it ends the refusal the field showed.
                self.panels.forget_refusal();
                self.set_controls(tool, &controls, ctx);
            }
            Some(Ok(Err(why))) => {
                let focused = ctx.memory(|memory| memory.focused());
                self.panels.refuse_worked(tool, field, why, focused);
            }
            // The tool's code never takes the UI thread down.
            Some(Err(_)) | None => {}
        }
    }

    /// Why `command` ends the Adjust photo mode on, where it does ([`cursors::left_by`]).
    fn left_by(&self, command: &Command) -> Option<cursors::Ended> {
        let on = self.mirror.photo_modes.active()?;
        let PhotoModeRef::Tool { tool, .. } = on else {
            return None;
        };
        photo_modes::adjusts(self.mirror.tools(), on)
            .then(|| cursors::left_by(command, tool))
            .flatten()
    }

    /// The processing tool `id`, among the mirror's.
    pub(crate) fn tool(&self, id: &str) -> Option<&'static dyn ProcessingTool> {
        (self.mirror.tools().iter())
            .find(|tool| tool.definition().tool.id == id)
            .copied()
    }

    /// Sends a command that changes the edit: the Toolbar's save state waits for the
    /// session to report a write that includes it, one that completes a change at once. An
    /// Adjust photo mode on ends first where `command` writes another tool
    /// ([`cursors::left_by`]).
    pub(crate) fn send_edit(&mut self, command: Command, ctx: &egui::Context) -> u64 {
        if let Some(why) = self.left_by(&command) {
            self.photo_mode_off(why, ctx);
        }
        // A new crop's first write starts with the last aspect chosen, shown at once.
        let settings = &self.shell.tool_settings;
        let (command, terms) = crop::starting(command, &self.mirror.values, settings);
        // Why a tool's picker on turns off in the session, said as it does.
        let ending = match self.mirror.pickers.active() {
            Some(PhotoModeRef::Tool { tool, .. }) => cursors::ending_of(&command, tool),
            _ => None,
        };
        let completes = completes(&command);
        let clears = pickers::Picked::clears(&command);
        // Which of the frames to come blend in (decision 177).
        let kind = self.blend.sent.sending(&command);
        let number = self.session.send(command);
        self.blend.sent.sent(number, kind);
        if let Some(why) = ending {
            self.shell.cursors.mode.ending(number, why);
        }
        self.mirror.picked.sent(number, clears);
        self.mirror.saving.sent(number, completes, Instant::now());
        self.interim.sent(number, Instant::now());
        for pending in terms {
            self.pend(number, pending);
        }
        number
    }

    /// Sends a rating's `command`, its change laid over the open photo's rating until a
    /// report includes it, so a toggle pressed again before then goes back
    /// ([`Mirror::rating_sent`]).
    ///
    /// [`Mirror::rating_sent`]: crate::mirror::Mirror::rating_sent
    pub(crate) fn send_rating(&mut self, command: Command) {
        let number = self.session.send(command.clone());
        self.mirror.rating_sent(&command, number);
    }

    /// Runs `tool`'s own action `action` as pressing its button does (decision 91): on the
    /// tool's values the mirror holds, through the same change, the controls it writes one
    /// change and one history step.
    pub(crate) fn tool_action(
        &mut self,
        tool: &'static str,
        action: &'static str,
        ctx: &egui::Context,
    ) {
        let change = tool_action_change(&self.mirror.values, tool, action);
        self.change(change, ctx);
    }

    /// Turns `tool`, not always on, on or off from its `tool-<tool>-enable` (decision 115), as
    /// its rocker does: the same change from the on state the mirror shows, its pending
    /// changes included, said politely and one history step.
    pub(crate) fn enable(&mut self, tool: &'static str, ctx: &egui::Context) {
        if let Some(change) = enable_change(&self.mirror.values, tool) {
            self.change(change, ctx);
        }
    }

    /// Whether the photo open is open for viewing only: a newer Apertrust wrote its edit,
    /// which the session never changes (decision 43).
    pub(crate) fn view_only(&self) -> bool {
        matches!(&self.mirror.photo, PhotoState::Open(photo) if photo.view_only.is_some())
    }

    /// Each Metadata field's draft ended with no press, sent to the photos it began on while
    /// they are still the session's (decision 110), before a command that leaves them: a
    /// batch is refused while the next photo opens.
    pub(crate) fn send_drafts(&mut self, ctx: &egui::Context) {
        self.send_drafts_of(ctx, false, false);
    }

    /// [`App::send_drafts`] as the Metadata tab is left, or a collapsed sheet draws no page,
    /// the photo staying: Copy's draft goes too, as `RenameCopy`, where the photo it began
    /// on is still the one open.
    pub(crate) fn send_tab_drafts(&mut self, ctx: &egui::Context) {
        self.send_drafts_of(ctx, true, false);
    }

    /// [`App::send_drafts`] as Quit, Close Window or the window's close begins: a draft's
    /// batch on several photos is noted in the jobs, for Quit to wait for it as for the
    /// edit's write, never asking about it nor stopping it.
    pub(crate) fn send_quit_drafts(&mut self, ctx: &egui::Context) {
        self.send_drafts_of(ctx, false, true);
    }

    fn send_drafts_of(&mut self, ctx: &egui::Context, staying: bool, quitting: bool) {
        let staying = staying.then_some(&self.mirror);
        for command in self.metadata.drafts(ctx, &translator(ctx), staying) {
            let batch = matches!(&command, Command::SetMetadata { photos, .. } if photos.len() > 1);
            let sent = command.clone();
            let number = self.send_edit(command, ctx);
            if quitting && batch {
                self.mirror.jobs.draft_sent(number);
            }
            self.metadata.command_sent(&sent, number);
        }
    }
}

/// The command a tool section's change of the edit's values sends, and what the app
/// shows of it until a report includes it: `SetControl`, `ResetControl`, `Keep`,
/// `ResetTool` or `Enable`, or several of them as one `Step { source: You }` (decision 78),
/// each shown as alone; none for any other change.
pub(crate) fn sent(change: Change) -> Option<(Command, Vec<Pending>)> {
    Some(match change {
        Change::Set {
            tool,
            control,
            value,
            done,
        } => (
            Command::SetControl {
                tool: tool.to_owned(),
                control: control.to_owned(),
                value: value.clone(),
                done,
            },
            vec![Pending::Control {
                tool,
                control,
                value,
            }],
        ),
        Change::Reset { tool, control } => (
            Command::ResetControl {
                tool: tool.to_owned(),
                control: control.to_owned(),
            },
            vec![Pending::Reset { tool, control }],
        ),
        Change::Keep {
            tool,
            control,
            kept,
        } => (
            Command::Keep {
                tool: tool.to_owned(),
                control: control.to_owned(),
                kept,
            },
            vec![Pending::Keep {
                tool,
                control,
                kept,
            }],
        ),
        Change::ResetTool { tool } => (
            Command::ResetTool {
                tool: tool.to_owned(),
            },
            vec![Pending::ResetTool { tool }],
        ),
        Change::Enable { tool, on } => (
            Command::Enable {
                tool: tool.to_owned(),
                on,
            },
            vec![Pending::Enable { tool, on }],
        ),
        Change::Step(changes) => {
            let (commands, shown): (Vec<_>, Vec<_>) = changes.into_iter().filter_map(sent).unzip();
            let step = Command::Step {
                source: StepSource::You,
                note: None,
                commands,
            };
            (step, shown.concat())
        }
        _ => return None,
    })
}

/// Whether `command` completes a change, which saves the edit at once: a gesture's change
/// is saved with the one that ends it and `Set` with the next, and a `Step` completes one
/// when it holds any command but a gesture's change. Not the engine's history's
/// `completes`, which says whether a command makes a step: a move through the history, a
/// style, a copied edit or Try again saves the edit with none.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command classified by name (decision 119)"
)]
pub(crate) fn completes(command: &Command) -> bool {
    let goes_on = |command: &Command| matches!(command, Command::SetControl { done: false, .. });
    match command {
        Command::SetControl { done, .. } => *done,
        Command::Set { .. } => false,
        Command::Step { commands, .. } => !commands.iter().all(goes_on),
        Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::SetControls { .. }
        | Command::Compute { .. }
        | Command::ResetControl { .. }
        | Command::ResetTool { .. }
        | Command::SetTool { .. }
        | Command::Enable { .. }
        | Command::CancelGesture { .. }
        | Command::Keep { .. }
        | Command::ApplyPreset { .. }
        | Command::Reset
        | Command::Undo
        | Command::Redo
        | Command::Rate { .. }
        | Command::SetMetadata { .. }
        | Command::RenameCopy { .. }
        | Command::GoTo { .. }
        | Command::Compress { .. }
        | Command::Truncate { .. }
        | Command::DiscardHistory
        | Command::ApplyStyle { .. }
        | Command::ApplyEdit { .. }
        | Command::ClearStyle { .. }
        | Command::UndoBatch { .. }
        | Command::Hide { .. }
        | Command::ShowView(_)
        | Command::RetrySave
        | Command::FreeMemory
        | Command::Scopes(_)
        | Command::Readouts(_)
        | Command::WarpInterpolator(_)
        | Command::LowerSlowDrags(_)
        | Command::MoveGeometryDrags(_)
        | Command::ToneMapper(_)
        | Command::PhotoMode(_)
        | Command::AutoAdjust { .. }
        | Command::CancelJob { .. }
        | Command::RetryJob { .. }
        | Command::Export { .. }
        | Command::PreviewExport { .. }
        | Command::Summarise { .. }
        | Command::TextChoices { .. }
        | Command::DownloadUpdate { .. }
        | Command::Library(_)
        | Command::Selection(_)
        | Command::Cache(_)
        | Command::Test(_) => true,
    }
}

/// What `tool`'s own action `action` asks of the session, run from the registry (decision
/// 91): the change pressing its button makes, on the tool's controls in `values`.
pub(crate) fn tool_action_change(
    values: &Values,
    tool: &'static str,
    action: &'static str,
) -> Change {
    let mut controls = apertrust_tools::Controls::new();
    let state = values.tools.iter().find(|state| state.tool == tool);
    for shown in state.iter().flat_map(|state| &state.controls) {
        controls.set(shown.control, shown.value.clone());
    }
    Change::Action {
        tool,
        action,
        values: controls,
    }
}

/// What `tool`'s `tool-<tool>-enable` asks of the session (decision 115): the change its
/// rocker's click makes from the on state in `values`, the tool turned on where it is off
/// and off where it is on; none for a tool always on for the photo.
pub(crate) fn enable_change(values: &Values, tool: &'static str) -> Option<Change> {
    let state = values.tools.iter().find(|state| state.tool == tool)?;
    (!state.always_on).then_some(Change::Enable {
        tool,
        on: !state.enabled,
    })
}
