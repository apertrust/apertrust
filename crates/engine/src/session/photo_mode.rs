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

//! The photo modes in the session (decision 124; `docs/session-protocol.md`, Photo modes):
//! the one on, whatever its kind, view state never in the edit. A picker's state is the
//! pickers' (`session/pickers.rs`); an Adjust photo mode's, a tool's controls on the photo,
//! is kept here, across photos and with no photo open, and only `Off` and another `On` end
//! it. Its operation and view go to the live frame's plans alone as
//! `ImageContext::photo_mode` ([`Open::live_image`]), never an export's, a thumbnail's or a
//! still's. [`Event::PhotoMode`] tells which is on as it changes.

use std::borrow::Cow;

use apertrust_plugin::{ImageContext, PhotoModeView};
use apertrust_tools::AdjustDef;

use super::pickers::PickerEffect;
use super::{Engine, Event, Open, SessionError};
use crate::edit;
use crate::picker::{PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef};

/// The photo modes' state beyond the pickers', which the session keeps for its life.
#[derive(Default)]
pub(super) struct PhotoModes {
    /// The Adjust photo mode on, by its tool's id and its declaration; never while a
    /// picker is on.
    adjust: Option<(&'static str, &'static AdjustDef)>,
    /// The photo mode [`Event::PhotoMode`] last told.
    told: Option<PhotoModeOn>,
}

impl Engine {
    /// [`super::Command::PhotoMode`]: an Adjust photo mode's `On` and `Off` here, and a
    /// picker's commands the pickers', a picker turning on ending the Adjust photo mode
    /// on. A picker's moves while an Adjust photo mode is on, and a one-shot pick naming
    /// one, are refused ([`SessionError::NotPick`]); a channel tab then does nothing, as
    /// with no picker on, since the app sends it as the tab changes.
    pub(super) fn photo_mode(
        &mut self,
        command: PhotoModeCommand,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        let adjusting = self.photo_modes.adjust.is_some();
        match &command {
            PhotoModeCommand::On {
                mode: PhotoModeRef::Tool { tool, mode },
                area,
                settings,
                channel,
                ..
            } => {
                if let Some(declared) = self.adjust_declared(tool, mode) {
                    if *area || !settings.is_empty() || channel.is_some() {
                        return Err(SessionError::NotPick);
                    }
                    return Ok(self.adjust_on(Some(declared), events));
                }
            }
            PhotoModeCommand::Once {
                mode: PhotoModeRef::Tool { tool, mode },
                ..
            } if self.adjust_declared(tool, mode).is_some() => {
                return Err(SessionError::NotPick);
            }
            PhotoModeCommand::Off if adjusting => return Ok(self.adjust_on(None, events)),
            PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
                if adjusting =>
            {
                return Err(SessionError::NotPick);
            }
            PhotoModeCommand::On { .. }
            | PhotoModeCommand::Once { .. }
            | PhotoModeCommand::Off
            | PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
            | PhotoModeCommand::Settings { .. }
            | PhotoModeCommand::Channel { .. } => {}
        }
        self.picker(command, events)
    }

    /// `tool`'s Adjust photo mode `mode`, with its tool's id as the session holds it; none
    /// where the tool lacks one so called, its picker's or none at all.
    fn adjust_declared(
        &self,
        tool: &str,
        mode: &str,
    ) -> Option<(&'static str, &'static AdjustDef)> {
        let found = edit::tool(&self.tools, tool).ok()?;
        let definition = found.definition();
        Some((definition.tool.id, definition.adjust_mode(mode)?))
    }

    /// `adjust` the Adjust photo mode on, or none, a picker on turned off first: the
    /// values and the frame again where its view changes the live frame.
    fn adjust_on(
        &mut self,
        adjust: Option<(&'static str, &'static AdjustDef)>,
        events: &mut Vec<Event>,
    ) -> PickerEffect {
        if adjust.is_some() {
            self.picker_off(events);
        }
        let changed = self.set_adjust(adjust);
        PickerEffect {
            values: changed,
            render: changed,
            ..PickerEffect::default()
        }
    }

    /// `adjust` the Adjust photo mode on, or none, as `On` and `Off` set it and a picker
    /// turning on ends it. Returns whether the open photo's live frame changes: the
    /// operation of the view given before or now is in its shown edit.
    pub(super) fn set_adjust(
        &mut self,
        adjust: Option<(&'static str, &'static AdjustDef)>,
    ) -> bool {
        self.photo_modes.adjust = adjust;
        let view = self.photo_mode_view();
        let Some(open) = &mut self.open else {
            return false;
        };
        let before = std::mem::replace(&mut open.photo_mode, view);
        if before == open.photo_mode {
            return false;
        }
        let shown = edit::instances(&open.shown(), self.operations, &self.tools, &open.image);
        let either =
            |id: &str| (before.iter().chain(&open.photo_mode)).any(|view| view.operation == id);
        (shown.instances.iter()).any(|instance| either(instance.operation.manifest().id))
    }

    /// The Adjust photo mode on's operation and view, as its declaration gives them, for
    /// the live frame's plans; none where none is on.
    pub(super) fn photo_mode_view(&self) -> Option<PhotoModeView> {
        let (_, adjust) = self.photo_modes.adjust?;
        Some(PhotoModeView {
            operation: adjust.operation.to_owned(),
            view: adjust.view.map(str::to_owned),
        })
    }

    /// The photo mode on, of either kind: a picker turned on by `On`, a one-shot pick's
    /// being no photo mode of the person's; or the Adjust photo mode.
    fn photo_mode_on(&self) -> Option<PhotoModeOn> {
        if let Some(mode) = self.pickers.on_picker() {
            return Some(PhotoModeOn {
                mode,
                kind: PhotoModeKind::Pick,
            });
        }
        let (tool, adjust) = self.photo_modes.adjust?;
        Some(PhotoModeOn {
            mode: PhotoModeRef::Tool {
                tool,
                mode: adjust.id,
            },
            kind: PhotoModeKind::Adjust,
        })
    }

    /// [`Event::PhotoMode`] where the photo mode on differs from the one last told, through
    /// every command applied: after each command, and as the turn ends, whatever turned it
    /// on or off.
    pub(super) fn tell_photo_mode(&mut self, events: &mut Vec<Event>) {
        let on = self.photo_mode_on();
        if on != self.photo_modes.told {
            self.photo_modes.told = on;
            events.push(Event::PhotoMode {
                through: self.applied,
                on,
            });
        }
    }

    /// [`Event::PhotoMode`] whatever was told last, as a panicked turn's events are lost.
    pub(super) fn photo_mode_told_again(&mut self, events: &mut Vec<Event>) {
        let on = self.photo_mode_on();
        self.photo_modes.told = on;
        events.push(Event::PhotoMode {
            through: self.applied,
            on,
        });
    }
}

impl Open {
    /// The image context the live frame is planned with ([`live`]).
    pub(super) fn live_image(&self) -> Cow<'_, ImageContext> {
        live(&self.image, self.photo_mode.as_ref())
    }
}

/// The image context the live frame is planned with: the photo's `image`, with the Adjust
/// photo mode on's operation and view as `photo_mode`; the photo's own where none is on. Of
/// the open photo's fields alone, so a render can borrow them beside its others.
pub(super) fn live<'a>(
    image: &'a ImageContext,
    photo_mode: Option<&PhotoModeView>,
) -> Cow<'a, ImageContext> {
    match photo_mode {
        None => Cow::Borrowed(image),
        Some(view) => Cow::Owned(ImageContext {
            photo_mode: Some(view.clone()),
            ..image.clone()
        }),
    }
}
