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

//! Crop's last aspect (`docs/tools/crop.md`, The last aspect): the terms an Aspect option
//! or a typed ratio last chose, kept in `tools.crop.aspect_first_term` and
//! `aspect_second_term` across photos as darktable keeps them in its darktablerc, by
//! their magnitudes, so the flip is never
//! remembered (`crop.c:1031-1032`). A crop at −1:−1, a new one, is shown at them, and its
//! first write starts with them, as darktable's `gui_update` writes them in before any
//! callback runs (`crop.c:1135-1139`). They start at 1:0, the original image, and the
//! header's reset sets them back to it, where darktable's start at 0:0, Freehand, and its
//! `gui_reset` sets that (`crop.c:1126-1127`), but where `--conf` sets them, which holds
//! for the run (decision 43). The engine reads no settings (decision 43): the app sends them
//! as the crop's own writes.

use std::borrow::Cow;

use apertrust_engine::session::photo_modes::Mark;
use apertrust_engine::session::{
    Command, ControlValue, PhotoModeRef, StepSource, ToolState, Values,
};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::crop::frame::UNSET;
pub(crate) use apertrust_tools::processing::crop::{ASPECT, CROP, ORIGINAL};
use apertrust_tools::processing::crop::{ASPECTS, Crop, FLIP, MODE, REMEMBERED, on_photo, ratio};
use apertrust_tools::{Controls, ProcessingTool};

use crate::actions;
use crate::mirror::Mirror;
use crate::mirror::pending::{Pending, values};
use crate::settings::ToolSettings;

/// The terms remembered, `aspect_first_term` then `aspect_second_term`.
pub(crate) fn remembered(settings: &ToolSettings) -> [f32; 2] {
    let mut terms = ORIGINAL.map(|term| term as f32);
    for (term, value) in REMEMBERED.into_iter().zip(&mut terms) {
        if let Some(ControlValue::Number(remembered)) = settings.get(CROP, term) {
            *value = *remembered;
        }
    }
    terms
}

/// Remembers `terms` by their magnitudes, as darktable's `abs`.
pub(crate) fn remember(settings: &mut ToolSettings, terms: [i32; 2]) {
    for (term, value) in REMEMBERED.into_iter().zip(terms) {
        let value = ControlValue::Number(value.unsigned_abs() as f32);
        settings.set(CROP, term, value);
    }
}

/// The terms the Aspect option `option` writes.
pub(crate) fn option(option: &str) -> Option<[i32; 2]> {
    ASPECTS
        .iter()
        .find(|(id, _)| *id == option)
        .map(|(_, terms)| *terms)
}

/// The values a field typed in `state`'s tool works from while it is off: its defaults,
/// what its fields show (decision 32), but Crop's terms, the aspect its Aspect row shows.
pub(crate) fn off(state: &ToolState) -> Controls {
    let mut off = Controls::new();
    for shown in &state.controls {
        let kept = state.tool == CROP && REMEMBERED.contains(&shown.control);
        let value = if kept { &shown.value } else { &shown.default };
        off.set(shown.control, value.clone());
    }
    off
}

/// Whether `values` shows Crop at −1:−1.
fn unset(values: &Values) -> bool {
    let state = values.tools.iter().find(|state| state.tool == CROP);
    state.is_some_and(|state| ratio(&self::values(state)) == UNSET)
}

/// `values`, `tool`'s, with the remembered terms in place of −1:−1 where `tool` is Crop.
pub(crate) fn in_place(tool: &str, values: &mut Controls, settings: &ToolSettings) {
    if tool == CROP && ratio(values) == UNSET {
        for (term, value) in REMEMBERED.into_iter().zip(remembered(settings)) {
            values.set(term, ControlValue::Number(value));
        }
    }
}

/// `state` as the page shows it: Crop at −1:−1 at the remembered terms, its Aspect row's
/// option or Custom, the flip's availability and state and Size worked out for them on
/// `image`, as the session reports them for those terms, but Size while Crop is off, its
/// defaults' window the session reports, a DNG's user crop or else the whole stage, since
/// an off tool does nothing; any other state as it is.
pub(crate) fn shown<'a>(
    state: &'a ToolState,
    settings: &ToolSettings,
    image: &ImageContext,
) -> Cow<'a, ToolState> {
    let mut values = values(state);
    if state.tool != CROP || ratio(&values) != UNSET {
        return Cow::Borrowed(state);
    }
    in_place(CROP, &mut values, settings);
    let image = &*image.with_stage(state.stage);
    let mut shown = state.clone();
    for control in &mut shown.controls {
        if let Some(value) = (REMEMBERED.contains(&control.control))
            .then(|| values.get(control.control))
            .flatten()
        {
            control.value = value.clone();
        }
    }
    for preset in (shown.presets.iter_mut()).filter(|preset| preset.preset == ASPECT) {
        preset.matching = Crop.matching(ASPECT, &values, image);
        preset.custom = match preset.matching {
            Some(_) => None,
            None => Crop.custom(ASPECT, &values, image).map(|args| {
                let args = args.into_iter();
                args.map(|(name, value)| (name.to_owned(), value)).collect()
            }),
        };
    }
    for action in (shown.actions.iter_mut()).filter(|action| action.id == FLIP) {
        action.available = Crop.available(FLIP, &values, image);
        action.on = Crop.action_on(FLIP, &values, image);
    }
    if state.enabled {
        for worked in &mut shown.worked {
            worked.value = Crop.worked(worked.id, &values, image);
        }
    }
    Cow::Owned(shown)
}

/// [`actions::tool_action_bits`] for `tools`, Crop's from its state as the page shows it
/// ([`shown`]), so its flip's key runs where its button does.
pub(crate) fn action_bits(
    tools: &[ToolState],
    settings: &ToolSettings,
    image: &ImageContext,
) -> u64 {
    let bits = actions::tool_action_bits(tools);
    let Some(state) = tools.iter().find(|state| state.tool == CROP) else {
        return bits;
    };
    let Cow::Owned(shown) = shown(state, settings, image) else {
        return bits;
    };
    // Crop's own bits hang on its state alone.
    let reported = actions::tool_action_bits(std::slice::from_ref(state));
    bits & !reported | actions::tool_action_bits(std::slice::from_ref(&shown))
}

/// `command` with the remembered terms written first where it writes Crop shown at −1:−1
/// in `values`, in the same change: added to a `SetControls` that lacks them, as the
/// flip's and Size's, the frame they work out standing; else each a gesture's
/// `SetControl` before it in one `Step`, so a slider's drag goes on as one change. An
/// Aspect option, which writes both, a control's reset, which writes nothing, as
/// darktable's reset at the default changes nothing, a reset of the tool and a tool
/// turned off start with nothing. With the terms it wrote, to show until a report includes them.
pub(crate) fn starting(
    command: Command,
    values: &Values,
    settings: &ToolSettings,
) -> (Command, Vec<Pending>) {
    if !unset(values) || !writes(&command) {
        return (command, Vec::new());
    }
    let terms = REMEMBERED
        .into_iter()
        .zip(remembered(settings).map(ControlValue::Number));
    let shown = terms_shown(settings);
    let first = || terms_written(settings);
    // `writes` has classified it: what is left is how each kind takes the terms.
    let command = match command {
        Command::SetControls { tool, mut values } => {
            for (term, value) in terms.clone().rev() {
                if !values.iter().any(|(control, _)| control == term) {
                    values.insert(0, (term.to_owned(), value));
                }
            }
            Command::SetControls { tool, values }
        }
        Command::Step {
            source,
            note,
            mut commands,
        } => {
            // Before the first command that writes Crop, so a batch keeps its tools' order.
            let at = commands.iter().position(writes).unwrap_or_default();
            commands.splice(at..at, first());
            Command::Step {
                source,
                note,
                commands,
            }
        }
        command => Command::Step {
            source: StepSource::You,
            note: None,
            commands: first().into_iter().chain([command]).collect(),
        },
    };
    (command, shown)
}

/// The remembered terms written, each a gesture's `SetControl`, so the change goes on.
fn terms_written(settings: &ToolSettings) -> Vec<Command> {
    (REMEMBERED.into_iter())
        .zip(remembered(settings).map(ControlValue::Number))
        .map(|(control, value)| Command::SetControl {
            tool: CROP.to_owned(),
            control: control.to_owned(),
            value,
            done: false,
        })
        .collect()
}

/// The remembered terms, as [`starting`] writes them, to show until a report includes them.
fn terms_shown(settings: &ToolSettings) -> Vec<Pending> {
    (REMEMBERED.into_iter())
        .zip(remembered(settings).map(ControlValue::Number))
        .map(|(control, value)| Pending::Control {
            tool: CROP,
            control,
            value,
        })
        .collect()
}

/// The change a new crop's first gesture on the photo starts with, where `mode` is Crop's
/// frame and `values` shows Crop at −1:−1: the remembered terms, a gesture's writes, so the
/// drag after them goes on as one change from the last aspect chosen; with the terms, to
/// show until a report includes them. None for another photo mode, or a crop with terms.
pub(crate) fn before_gesture(
    mode: Option<PhotoModeRef>,
    values: &Values,
    settings: &ToolSettings,
) -> Option<(Command, Vec<Pending>)> {
    if mode != Some(FRAME) || !unset(values) {
        return None;
    }
    let step = Command::Step {
        source: StepSource::You,
        note: None,
        commands: terms_written(settings),
    };
    Some((step, terms_shown(settings)))
}

/// The marks of `mirror`'s photo mode on, as the Viewer shows them: Crop's frame, where it
/// is on, while Crop is at −1:−1 at the remembered terms, and while the terms a new crop's
/// first change starts with ([`starting`], [`before_gesture`]) are pending ahead of the
/// session's marks at the terms shown, each as the terms' writes and follow writes leave
/// it, term after term: so the frame a new crop's first drag starts from is the one shown,
/// its press read against it, and stays until the session's marks follow; any other marks
/// as they are, a geometry drag's placement's while it moves the frame shown ahead of them
/// (decision 181). Crop is the last operation that moves pixels, so its frame's shares are
/// the photo's as the viewport shows it.
pub(crate) fn shown_marks<'m>(mirror: &'m Mirror, settings: &ToolSettings) -> Cow<'m, [Mark]> {
    let photo_modes = &mirror.photo_modes;
    let marks = photo_modes.marks_placed(mirror.placed());
    let state = mirror.values.tools.iter().find(|state| state.tool == CROP);
    let through = photo_modes.through();
    let terms_ahead = mirror.pending.iter().any(|(number, pending)| {
        let term = matches!(pending, Pending::Control { tool: CROP, control, .. }
            if REMEMBERED.contains(control));
        term && through.is_none_or(|through| *number > through)
    });
    let unset = unset(&mirror.values);
    let new = unset || terms_ahead;
    let (Some(state), true, true) = (state, photo_modes.active() == Some(FRAME), new) else {
        return Cow::Borrowed(marks);
    };
    let image = mirror.photo.image();
    let image = &*image.with_stage(state.stage);
    let mut controls = self::values(state);
    for (term, value) in REMEMBERED.into_iter().zip(remembered(settings)) {
        // Pending, the terms shown are those sent, a flip's turned among them.
        if unset {
            controls.set(term, ControlValue::Number(value));
        }
        for (control, write) in Crop.follow(term, &controls, image).iter() {
            controls.set(control, write.clone());
        }
    }
    Cow::Owned(on_photo::marks(Some(&controls), image))
}

/// Crop's Adjust photo mode, its frame on the photo (`docs/tools/crop.md`, On the photo).
pub(crate) const FRAME: PhotoModeRef = PhotoModeRef::Tool {
    tool: CROP,
    mode: MODE,
};

/// Whether `command` writes one of Crop's controls or turns it on, itself or within a
/// `Step`: what a crop at −1:−1 starts at the remembered terms with. A control's reset
/// writes nothing, as darktable's reset at the default changes nothing.
#[deny(
    clippy::wildcard_enum_match_arm,
    reason = "each command classified by name (decision 119)"
)]
fn writes(command: &Command) -> bool {
    match command {
        Command::SetControl { tool, .. }
        | Command::SetControls { tool, .. }
        | Command::Compute { tool, .. } => tool == CROP,
        Command::Enable { tool, on } => *on && tool == CROP,
        Command::Step { commands, .. } => commands.iter().any(writes),
        Command::ResetControl { .. }
        | Command::ResetTool { .. }
        | Command::SetTool { .. }
        | Command::CancelGesture { .. }
        | Command::Keep { .. }
        | Command::ApplyPreset { .. }
        | Command::Reset
        | Command::Open(_)
        | Command::Close
        | Command::Resize { .. }
        | Command::View(_)
        | Command::FreeMemory
        | Command::Set { .. }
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
        | Command::Test(_) => false,
    }
}
