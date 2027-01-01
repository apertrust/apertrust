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

//! The active colour picker in the app (`docs/pickers.md`, decision 79): what the mirror
//! keeps of it, its marks over the photo and the commands the pointer and the keys send
//! there, the viewer bar's words, and the live region that reads a pick out.
//!
//! The session measures and applies every pick; the app sends `Command::PhotoMode` and
//! draws what `Event::Picker` says. What the app asked since the last reading shows at
//! once: a picker turned on or off, and the region a drag or a key sent, until a reading
//! includes it, so nothing waits for the GPU.
//!
//! - **On the photo** ([`on_photo`]): the active point or area as the design system's
//!   [`PickerMarks`] draw it, labelled with its tool's name, and the picker's icon beside
//!   the pointer ([`label`], [`badge`]), and darktable's pointer (`darkroom.c:3815-4140`): a press
//!   with a point moves it; with an area, a press within 6 points of a corner takes that
//!   corner, the opposite one held, and one elsewhere starts a new area 2 % of the photo's
//!   width each way of it, as tall on screen, the press held; Ctrl-click (Cmd-click on the
//!   Mac) switches point and area, and a right-click resets an area, as a finger's long
//!   press does in Touch mode. A drag's steps are `done: false` and its release `done:
//!   true`.
//! - **Keys,** while its node has the focus, which keeps them from the app's actions
//!   (`actions::Focus::keeps`): the arrows move the point or the area a frame pixel, Shift
//!   ten; Alt with them moves an area's right or bottom edge; Space switches point and
//!   area, Delete or Backspace resets, and Esc turns the picker off, the focus going back to
//!   its button. Each is a completed change.
//! - **To screen readers** a group named "Picker area, Exposure", its value the region in
//!   percent of the photo, Increment and Decrement moving it along x and the custom
//!   actions Move up and Move down along y; and a polite live region reading out what a
//!   pick changed, or the colour measured, once the picker has rested half a second
//!   ([`Said`]).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use apertrust_engine::picker::{DEFAULT_AREA, DEFAULT_POINT};
use apertrust_engine::session::{
    Command, ControlValue, PhotoModeCommand, PhotoModeRef, PickKeys, PickerReading, Region,
    ToolReading, Values,
};
use apertrust_tools::pick::{CurveMark, Declined, PRESSED, PickWarnings};
use apertrust_tools::{
    ControlKind, PickerKind, ProcessingDefinition, ProcessingTool, Row, Space, messages,
};
use apertrust_ui::components::{PickerAction, PickerMarks, PickerPlace, keep_keys};
use apertrust_ui::i18n::Args;
use apertrust_ui::overlay::{Labelled, Overlay, Point, Weight};
use apertrust_ui::pointer::{self, Pointer, Resize};
use apertrust_ui::touch::{self, Secondary};
use apertrust_ui::{Icon, Mode, Translator};
use eframe::egui::{
    self, Color32, Key, Modifiers, Pos2, Rect, Role, Sense, Vec2, WidgetInfo, pos2, vec2,
};
use egui::accesskit::{Action, ActionData, CustomAction};

use crate::settings::ToolSettings;

/// What the app knows of the active picker: the session's latest reading, and what the
/// app asked since that no reading shows yet.
#[derive(Debug, Default)]
pub struct Mirror {
    /// The session's latest reading; `None` while no picker is on.
    reading: Option<PickerReading>,
    /// The picker the app turned on, with whether it measures an area, or off (`None`), by
    /// its command's number, until a reading or an end through it says so or it is refused.
    asked: Option<(u64, Option<(PhotoModeRef, bool)>)>,
    /// The region the app sent last, by its command's number, until a reading includes it.
    sent: Option<(u64, Region)>,
    /// Each picker's last point and area this session, as the session keeps them across
    /// photos: where `Switch` goes, shown before its reading arrives.
    places: BTreeMap<PhotoModeRef, Places>,
}

/// A picker's last point and area, each with the command it is through.
#[derive(Debug, Default, Clone, Copy)]
struct Places {
    point: Option<(u64, Region)>,
    area: Option<(u64, Region)>,
}

impl Places {
    /// Keeps `region`, through the first `through` commands, unless its kind's place is
    /// through a later one already: a reading measured before a move never replaces it.
    fn keep(&mut self, through: u64, region: Region) {
        let place = match region {
            Region::Point(_) => &mut self.point,
            Region::Area(_) => &mut self.area,
        };
        if place.is_none_or(|(kept, _)| kept <= through) {
            *place = Some((through, region));
        }
    }
}

impl Mirror {
    /// The session's latest reading.
    pub fn reading(&self) -> Option<&PickerReading> {
        self.reading.as_ref()
    }

    /// The picker on, as the app shows it: the one it asked for, until the session answers,
    /// else the session's.
    pub fn active(&self) -> Option<PhotoModeRef> {
        match self.asked {
            Some((_, asked)) => asked.map(|(picker, _)| picker),
            None => self.reading.as_ref().map(|reading| reading.mode),
        }
    }

    /// The active picker's region as shown: the one the app sent until a reading includes
    /// it, else the session's; `None` until the picker's first reading.
    pub fn region(&self) -> Option<Region> {
        let active = self.active()?;
        if let Some((_, region)) = self.sent {
            return Some(region);
        }
        let reading = self.reading.as_ref()?;
        (reading.mode == active).then_some(reading.region)
    }

    /// Whether the active picker measures an area: its region's kind, or before its first
    /// reading the kind it was turned on as.
    pub fn area(&self) -> Option<bool> {
        match (self.region(), self.asked) {
            (Some(region), _) => Some(matches!(region, Region::Area(_))),
            (None, Some((_, Some((_, area))))) => Some(area),
            _ => None,
        }
    }

    /// The command numbered `number` turned `picker` on, measuring an area where its flag
    /// says, or the picker off (`None`).
    pub fn asked(&mut self, number: u64, picker: Option<(PhotoModeRef, bool)>) {
        self.asked = Some((number, picker));
        self.sent = None;
    }

    /// The command numbered `number` moved the active picker to `region`.
    pub fn sent(&mut self, number: u64, region: Region) {
        self.sent = Some((number, region));
        if let Some(picker) = self.active() {
            self.places.entry(picker).or_default().keep(number, region);
        }
    }

    /// Where `Switch` takes the active picker, at `region`: its other kind's last place
    /// this session, else darktable's default for it.
    pub fn switched(&self, region: Region) -> Region {
        let places = (self.active()).and_then(|picker| self.places.get(&picker).copied());
        let places = places.unwrap_or_default();
        match region {
            Region::Point(_) => places.area.map_or(DEFAULT_AREA, |(_, area)| area),
            Region::Area(_) => places.point.map_or(DEFAULT_POINT, |(_, point)| point),
        }
    }

    /// The session's `Event::Picker`, through the first `through` commands: what the app
    /// asked by one of them is answered, a picker turned on included where the session
    /// turned it off again before its first reading, as a change of its tool does.
    pub fn apply(&mut self, through: u64, reading: Option<PickerReading>) {
        let answered = |sent: Option<u64>| sent.is_some_and(|n| n <= through);
        if answered(self.asked.map(|(n, _)| n)) {
            self.asked = None;
        }
        if answered(self.sent.map(|(n, _)| n)) || reading.is_none() && self.asked.is_none() {
            self.sent = None;
        }
        if let Some(reading) = &reading {
            (self.places.entry(reading.mode).or_default()).keep(through, reading.region);
        }
        self.reading = reading;
    }

    /// The command numbered `number` was refused: what it asked stops showing.
    pub fn refused(&mut self, number: u64) {
        if self.asked.is_some_and(|(n, _)| n == number) {
            self.asked = None;
        }
        if self.sent.is_some_and(|(n, _)| n == number) {
            self.sent = None;
        }
    }

    /// The photo is left: its picker with it, as the session turns it off; each picker's
    /// places stay, as the session keeps them.
    pub fn forget(&mut self) {
        *self = Mirror {
            places: std::mem::take(&mut self.places),
            ..Mirror::default()
        };
    }
}

/// What the tools' picks showed on the photo: each tool's last pick's warnings, kept after
/// its picker turns off until the tool's values change from outside a pick
/// ([`Picked::sent`]) or the photo closes, as darktable's `gui_update` zeroes what a pick
/// showed (decision 88); and the tool's settings a pick measured, as a measure mode's
/// target, handed to the app's settings once.
#[derive(Debug, Default)]
pub struct Picked {
    /// Each tool's last pick's warnings, with the picker that gave them (decision 88).
    warnings: BTreeMap<&'static str, (&'static str, PickWarnings)>,
    /// The latest pick shown of the tool whose picker is on, its whole tool part: every
    /// reading after it carries it again, a reading of a moved region among them until the
    /// region's own arrives, so its warnings and the settings it measured are taken once.
    /// The statistics tell a pick of another area from it even where both show the same,
    /// as a clipping warning alone, so that one is taken as new after the warnings were
    /// cleared.
    seen: Option<(&'static str, ToolReading)>,
    /// The last command that took every tool's warnings away, by its number.
    cleared: u64,
    /// The last command that took one tool's warnings away, by its number, by tool.
    cleared_tool: BTreeMap<String, u64>,
    /// The last command that cleared a tool's measured settings, its reference, by its
    /// number, by tool (decision 88).
    cleared_settings: BTreeMap<String, u64>,
}

impl Picked {
    pub const fn new() -> Picked {
        Picked {
            warnings: BTreeMap::new(),
            seen: None,
            cleared: 0,
            cleared_tool: BTreeMap::new(),
            cleared_settings: BTreeMap::new(),
        }
    }

    /// The session's `Event::Picker`: the tool's warnings kept, and the tool with the
    /// settings its pick measured, where the pick comes for the first time. A pick measured
    /// before a command that took the tool's warnings away, still on its way as that command
    /// was sent, shows none, as darktable's `gui_update` leaves them zeroed until the next
    /// pick; one measured before a command that cleared the settings it measures hands
    /// none of them back ([`Picked::settings_cleared`]).
    pub fn apply(
        &mut self,
        reading: Option<&PickerReading>,
    ) -> Option<(&'static str, Vec<(&'static str, ControlValue)>)> {
        let Some(reading) = reading else {
            // Off: the next `On` applies a reading of its own.
            self.seen = None;
            return None;
        };
        let PhotoModeRef::Tool { tool, mode: picker } = reading.mode else {
            return None;
        };
        let part = reading.tool.as_ref()?;
        let shown = part.picked.as_ref()?;
        let seen = (tool, part.clone());
        if self.seen.as_ref() == Some(&seen) {
            return None;
        }
        let settings_cleared = self.cleared_settings.get(tool).copied().unwrap_or(0);
        let refused = !shown.settings.is_empty() && reading.through < settings_cleared;
        // A pick whose settings a clear refused is not taken as seen, so a later one with
        // the same values, measured after the clear, hands them back.
        if !refused {
            self.seen = Some(seen);
        }
        let cleared =
            (self.cleared_tool.get(tool).copied()).map_or(self.cleared, |n| n.max(self.cleared));
        // A pick of the picker that gave the warnings shown, with none of its own, takes
        // them away rather than leave older ones.
        if reading.through >= cleared {
            if shown.warnings != PickWarnings::default() {
                self.warnings.insert(tool, (picker, shown.warnings));
            } else if self.warnings.get(tool).is_some_and(|(by, _)| *by == picker) {
                self.warnings.remove(tool);
            }
        }
        (!shown.settings.is_empty() && !refused).then(|| (tool, shown.settings.clone()))
    }

    /// The command numbered `number`, `tool`'s `Settings`, cleared settings its picks
    /// measure, as Clear Reference clears Exposure's reference (decision 88): a pick
    /// measured before it, still on its way, hands none of them back ([`Picked::apply`]).
    pub fn settings_cleared(&mut self, tool: &str, number: u64) {
        self.cleared_settings.insert(tool.to_owned(), number);
    }

    /// Where the latest pick of `tool`, its picker on, put the tone it read on one of its
    /// curves (`Shown::curve`), as Curves' Point and Area mark it on their tab's curve.
    pub fn curve(&self, tool: &str) -> Option<CurveMark> {
        let (by, part) = self.seen.as_ref()?;
        (*by == tool)
            .then_some(part.picked.as_ref()?.curve)
            .flatten()
    }

    /// The warnings of `tool`'s last pick (decision 88).
    pub fn warnings(&self, tool: &str) -> Option<&PickWarnings> {
        self.warnings.get(tool).map(|(_, warnings)| warnings)
    }

    /// The photo is left: its warnings with it.
    pub fn forget(&mut self) {
        *self = Picked::new();
    }

    /// The warnings `command` takes away as it changes tools' values from outside a pick,
    /// as darktable's `gui_update` zeroes `spot_RGB` and what a pick showed with it
    /// (`exposure.c:707-710`): `Some(None)` every tool's, for undo, redo, a move through
    /// history, the edit's reset, and Compress, Truncate and Discard History, after which
    /// darktable reloads the history and so its modules' `gui_update` too
    /// (`dt_dev_history_truncate`, `src/develop/develop.c:1860`);
    /// `Some(Some(tool))` one tool's, for its reset and for its whole values set, as a
    /// preset sets them; a `Step`'s, what its commands take, every tool's where they take
    /// more than one tool's; `None` for any other command.
    #[deny(
        clippy::wildcard_enum_match_arm,
        reason = "each command classified by name (decision 119)"
    )]
    pub fn clears(command: &Command) -> Option<Option<String>> {
        match command {
            Command::Undo
            | Command::Redo
            | Command::GoTo { .. }
            | Command::Reset
            | Command::Compress { .. }
            | Command::Truncate { .. }
            | Command::DiscardHistory => Some(None),
            Command::ResetTool { tool } | Command::SetTool { tool, .. } => Some(Some(tool.clone())),
            Command::Step { commands, .. } => {
                let mut cleared = commands.iter().filter_map(Picked::clears);
                let first = cleared.next()?;
                match cleared.all(|other| other == first) {
                    true => Some(first),
                    false => Some(None),
                }
            }
            Command::Open(_)
            | Command::Close
            | Command::Resize { .. }
            | Command::View(_)
            | Command::SetControl { .. }
            | Command::SetControls { .. }
            | Command::Compute { .. }
            | Command::ResetControl { .. }
            | Command::Enable { .. }
            | Command::CancelGesture { .. }
            | Command::Keep { .. }
            | Command::ApplyPreset { .. }
            | Command::Set { .. }
            | Command::Rate { .. }
            | Command::SetMetadata { .. }
            | Command::RenameCopy { .. }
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
            | Command::Test(_) => None,
        }
    }

    /// The command numbered `number` was sent, taking away the warnings `clears` says
    /// ([`Picked::clears`]): a pick measured before it shows none ([`Picked::apply`]).
    pub fn sent(&mut self, number: u64, clears: Option<Option<String>>) {
        match clears {
            Some(None) => {
                self.warnings.clear();
                self.cleared = number;
            }
            Some(Some(tool)) => {
                self.warnings.remove(tool.as_str());
                self.cleared_tool.insert(tool, number);
            }
            None => {}
        }
    }
}

/// The region a picker command moves the active picker to, if it moves it.
pub fn moved_to(command: &PhotoModeCommand) -> Option<Region> {
    match *command {
        PhotoModeCommand::Point { at, .. } => Some(Region::Point(at)),
        PhotoModeCommand::Area { from, to, .. } => Some(Region::Area([
            from[0].min(to[0]),
            from[1].min(to[1]),
            from[0].max(to[0]),
            from[1].max(to[1]),
        ])),
        _ => None,
    }
}

/// What a press on `picker`'s button sends, `keys` held: `On`, with the settings its
/// tool's pickers read as the app keeps them, `settings`, and the channel tab it reads
/// ([`channel`]), or `Off` for the picker on, since `On` for it would start it again
/// (`docs/pickers.md`, Against darktable).
pub fn pressed(
    picker: PhotoModeRef,
    action: PickerAction,
    keys: PickKeys,
    settings: Vec<(&'static str, ControlValue)>,
    channel: Option<&'static str>,
) -> PhotoModeCommand {
    match action {
        PickerAction::On { area } => PhotoModeCommand::On {
            mode: picker,
            area,
            keys,
            settings,
            channel,
        },
        PickerAction::Off => PhotoModeCommand::Off,
    }
}

/// The channel tab `picker` reads while its tool shows its tab `tab`, counted from 0: the
/// tab's id for a picker that reads the tab's tone (`Space::Tone`), as Curves' Point and
/// Area read at each tab's instance; none for any other, or a tool among `tools` that has
/// no such picker or tab.
pub fn channel(
    tools: &[&dyn ProcessingTool],
    picker: PhotoModeRef,
    tab: usize,
) -> Option<&'static str> {
    let PhotoModeRef::Tool { tool, mode } = picker else {
        return None;
    };
    let definition = tools
        .iter()
        .find(|t| t.definition().tool.id == tool)?
        .definition();
    let declared = definition.pickers.iter().find(|p| p.id == mode)?;
    (declared.space == Space::Tone).then(|| definition.tool.tabs.get(tab)?.id)?
}

/// The whole photo, which a one-shot picker's button reads ([`once`]).
pub const WHOLE: Region = Region::Area([0.0, 0.0, 1.0, 1.0]);

/// What a press on the one-shot picker `picker`'s button sends, `keys` held: `Once` over
/// the whole photo, with the settings its tool's pickers read as the app keeps them,
/// `settings`, and the channel tab it reads while its tool shows its tab `tab`
/// ([`channel`]), as `On` would send them; never `On`, so the picker is never left on
/// (`docs/pickers.md`, A one-shot pick).
pub fn once(
    picker: PhotoModeRef,
    keys: PickKeys,
    settings: Vec<(&'static str, ControlValue)>,
    channel: Option<&'static str>,
) -> PhotoModeCommand {
    PhotoModeCommand::Once {
        mode: picker,
        region: WHOLE,
        keys,
        settings,
        channel,
    }
}

/// What the app shows of a picker command at once, until the session answers: a picker
/// turned on, measuring the kind it asks, or off; a region moved; and, for a command that
/// applies a reading, a pick for the live region to wait for.
#[derive(Debug)]
pub struct Showing {
    asked: Option<Option<(PhotoModeRef, bool)>>,
    moved: Option<Region>,
    /// `Switch` or `Reset`, which move the picker where the mirror knows.
    kind: Option<PhotoModeCommand>,
    applies: bool,
}

impl Showing {
    /// What `command` shows, its picker among `tools`.
    pub fn of(command: &PhotoModeCommand, tools: &[&dyn ProcessingTool]) -> Showing {
        let asked = match *command {
            PhotoModeCommand::On {
                mode: picker, area, ..
            } => {
                let kind = declared(tools, picker).map(|(_, declared)| declared.kind);
                let area = kind.map_or(area, |kind| measures_area(kind, area));
                Some(Some((picker, area)))
            }
            PhotoModeCommand::Off => Some(None),
            _ => None,
        };
        let kind = matches!(command, PhotoModeCommand::Switch | PhotoModeCommand::Reset);
        Showing {
            asked,
            moved: moved_to(command),
            kind: kind.then(|| command.clone()),
            applies: applies(command),
        }
    }

    /// Shows it, the command sent as `number`, in `mirror`, with `said` waiting for its
    /// pick against `values`; a picker turned on moves the focus to the photo.
    pub fn sent(
        self,
        number: u64,
        mirror: &mut Mirror,
        said: &mut Said,
        values: &Values,
        ctx: &egui::Context,
    ) {
        if let Some(asked) = self.asked {
            mirror.asked(number, asked);
            if asked.is_some() {
                focus_photo(ctx);
            }
        }
        let before = mirror.region();
        let moved = match (&self.kind, before) {
            (Some(command), Some(region)) => Some(follow(command, region, mirror.switched(region))),
            _ => self.moved,
        };
        if let Some(region) = moved {
            mirror.sent(number, region);
        }
        if self.applies
            && let Some(picker) = mirror.active()
        {
            // A move to where the picker is brings no reading: it rests the picker, its
            // reading still the one the last move awaits.
            if self.moved.is_some() && moved == before {
                said.rested(Instant::now());
            } else {
                said.moved(number, Instant::now(), picker, values);
            }
        }
    }
}

/// Where `command` moves a picker at `region`, `switched` where `Switch` takes it: a move
/// to its place, `Switch` to its other kind's, `Reset` to its kind's default.
pub fn follow(command: &PhotoModeCommand, region: Region, switched: Region) -> Region {
    match command {
        PhotoModeCommand::Switch => switched,
        PhotoModeCommand::Reset => match region {
            Region::Point(_) => DEFAULT_POINT,
            Region::Area(_) => DEFAULT_AREA,
        },
        command => moved_to(command).unwrap_or(region),
    }
}

/// Whether the session applies a tool picker's reading after `command`
/// (`docs/pickers.md`, What a pick writes): what the live region waits for.
pub fn applies(command: &PhotoModeCommand) -> bool {
    matches!(
        command,
        PhotoModeCommand::On { .. }
            | PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
    )
}

/// Whether `command` completes a change where its pick writes, as the session saves it:
/// `On`, `Once`, `Switch`, `Reset`, and a move's release (`docs/pickers.md`, What a pick
/// writes).
pub fn completes(command: &PhotoModeCommand) -> bool {
    matches!(
        command,
        PhotoModeCommand::On { .. }
            | PhotoModeCommand::Once { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
            | PhotoModeCommand::Point { done: true, .. }
            | PhotoModeCommand::Area { done: true, .. }
    )
}

/// Whether `command`, sent while `active` is the picker on, completes a change on the edit,
/// which the session answers with a write or the edit reported held: a tool picker's
/// command that [`completes`] one, and `Settings`, which applies its tool's latest reading
/// again whether its picker is on or not; never the Colour picker's, which writes nothing.
pub fn completes_edit(command: &PhotoModeCommand, active: Option<PhotoModeRef>) -> bool {
    let picker = match command {
        PhotoModeCommand::Settings { .. } => return true,
        PhotoModeCommand::On { mode: picker, .. } | PhotoModeCommand::Once { mode: picker, .. } => {
            Some(*picker)
        }
        _ => active,
    };
    matches!(picker, Some(PhotoModeRef::Tool { .. })) && completes(command)
}

/// Whether a picker of `kind` turned on with `area` measures an area: one kind, that
/// kind; both, an area where asked.
pub fn measures_area(kind: PickerKind, area: bool) -> bool {
    match kind {
        PickerKind::Area => true,
        PickerKind::Point => false,
        PickerKind::PointArea => area,
    }
}

/// The keys held as a pick reads them: Ctrl, or Cmd on the Mac, and Shift.
pub fn pick_keys(modifiers: Modifiers) -> PickKeys {
    PickKeys {
        command: modifiers.command || modifiers.ctrl || modifiers.mac_cmd,
        shift: modifiers.shift,
    }
}

/// Whether a press with `modifiers` is darktable's Ctrl-click on the photo, which compares
/// the whole mask: Ctrl alone, or on the Mac (`mac`) Cmd alone, Control-click being the
/// Mac's right-click ([`mac_right_click`]).
fn command_alone(modifiers: Modifiers, mac: bool) -> bool {
    let command = if mac {
        modifiers.mac_cmd && !modifiers.ctrl
    } else {
        modifiers.command || modifiers.ctrl
    };
    command && !modifiers.shift && !modifiers.alt
}

/// Whether a primary press with `modifiers` is the Mac's right-click, Control-click with
/// no Cmd, as everywhere in the app (`docs/gui.md`, Popups).
pub fn mac_right_click(modifiers: Modifiers, mac: bool) -> bool {
    mac && modifiers.ctrl && !modifiers.mac_cmd
}

/// A tool's picker and its definition, among `tools`.
fn declared<'m>(
    tools: &'m [&'m dyn ProcessingTool],
    picker: PhotoModeRef,
) -> Option<(&'m ProcessingDefinition, &'static apertrust_tools::Picker)> {
    let PhotoModeRef::Tool { tool, mode: picker } = picker else {
        return None;
    };
    let found = tools.iter().find(|m| m.definition().tool.id == tool)?;
    let definition = found.definition();
    Some((definition, definition.picker(picker)?))
}

/// A picker's name (`docs/pickers.md`, On the photo): its control's full name where it sits
/// in a slider's end, "Global hue", else its own words.
pub fn name(words: &Translator, definition: &ProcessingDefinition, picker: &str) -> String {
    let tool = definition.tool.id;
    let quad = definition.rows().find_map(|row| match row {
        Row::Slider(slider) if row.pickers().eq([picker]) => Some(slider),
        _ => None,
    });
    let id = match quad {
        Some(slider) => match slider.label {
            Some(own) => messages::row_words(tool, slider.control, own)[1].clone(),
            None => messages::full(tool, slider.control),
        },
        None => messages::picker(tool, picker)[0].clone(),
    };
    words.text(&id)
}

/// The label naming `picker`'s tool on its area or point (`docs/pickers.md`, On the photo):
/// the tool's title, or where the tool declares more than one picker, each turned on from
/// a button, a quad or a preset row's option, the title and the picker's [`name`],
/// "Exposure · Reference" (`picker-area-label`); the title alone where the name, as shown,
/// repeats it, as Exposure's own picker's does.
pub fn label(words: &Translator, definition: &ProcessingDefinition, picker: &str) -> String {
    let title = words.text(&messages::title(definition.tool.id));
    let name = name(words, definition, picker);
    if definition.pickers.len() < 2 || name == title {
        return title;
    }
    let mut args = Args::new();
    args.set("tool", title);
    args.set("picker", name);
    words.text_with("picker-area-label", Some(&args))
}

/// The pointer's badge for `picker` (`docs/pickers.md`, On the photo): the icon of its
/// cursor in the Toolbar's well, White Balance's `pick-white-balance` or Exposure's
/// `pick-exposure`, else the pipette.
pub fn badge(definition: &ProcessingDefinition, picker: &str) -> Icon {
    (definition.tool.cursors.iter())
        .find(|cursor| cursor.does.mode() == Some(picker))
        .map_or(Icon::Pick, |cursor| {
            crate::cursors::icon(cursor.cursor.icon)
        })
}

/// A picker's words that say what a pick will do, by the option the setting its words
/// follow holds (`Picker::words_by`, decision 88), as the app keeps it in `settings`, else
/// that setting's default: `part` `promise`, its tooltip, or `hint`, the viewer bar's
/// name of it, "Make an area middle grey". Each of the tool's number settings is the
/// message's variable of its id, in the language's numbers to the setting's decimals,
/// none shown after the point where it is whole, "Make an area L 92 %"; a reference's L
/// the same, to one decimal, and its photo the name of its file
/// (`$reference_photo`, "Match an area to IMG_2041 (L 62 %)"), or "this photo" where it
/// is the `open` one. `None` for a picker whose words follow no setting.
pub fn by_setting(
    words: &Translator,
    definition: &ProcessingDefinition,
    picker: &apertrust_tools::Picker,
    settings: &ToolSettings,
    open: Option<&std::path::Path>,
    part: &str,
) -> Option<String> {
    let tool = definition.tool.id;
    let setting = picker.words_by?;
    let options = definition.choice_setting(setting)?;
    let rows: Vec<&apertrust_tools::SettingRow> = (definition.rows())
        .filter_map(|row| match row {
            Row::Setting(row) => Some(row),
            _ => None,
        })
        .collect();
    let value = |row: &apertrust_tools::SettingRow| {
        settings
            .get(tool, row.id)
            .cloned()
            .unwrap_or_else(|| row.default())
    };
    let chosen = rows
        .iter()
        .find(|row| row.id == setting)
        .map(|row| value(row));
    let option = match chosen {
        Some(ControlValue::Choice(at)) => options.get(at as usize),
        _ => None,
    }
    .or(options.first())?;
    let mut args = Args::new();
    for row in &rows {
        if let ControlValue::Number(number) = value(row) {
            let scale = 10f64.powi(i32::from(row.decimals));
            let rounded = (f64::from(number) * scale).round() / scale;
            args.set(row.id, rounded);
        }
    }
    let mut named = true;
    let mut this_photo = false;
    let mut set = true;
    for row in definition.rows() {
        if let Row::Reference { values, photo, .. } = row {
            for value in *values {
                match settings.get(tool, value) {
                    Some(ControlValue::Number(n)) => {
                        args.set(*value, (f64::from(*n) * 10.0).round() / 10.0);
                    }
                    _ => set = false,
                }
            }
            match settings.text(tool, photo) {
                Some(path) => {
                    this_photo = open.is_some_and(|open| open == std::path::Path::new(path));
                    args.set(*photo, photo_name(path));
                }
                None => named = false,
            }
        }
    }
    // A reference whose photo is not known, as one `--conf` gives, says only its L; one
    // measured on the open photo says so.
    let shows_reference = messages::reference_options(definition, picker).contains(option);
    // A reference not yet set has no words of its own: the picker's reason says to set one.
    if shows_reference && !set {
        return None;
    }
    let id = if shows_reference && !named {
        messages::picker_option_no_photo(tool, picker.id, part, option)
    } else if shows_reference && this_photo {
        messages::picker_option_this_photo(tool, picker.id, part, option)
    } else {
        messages::picker_option(tool, picker.id, part, option)
    };
    Some(words.text_with(&id, Some(&args)))
}

/// The words of `picker`'s last pick's `warnings`, each line with its tooltip, a declined
/// pick's first, then the clipped one (decision 88, `Row::PickWarnings`): the control it
/// set the picker's first write, the end it was held at written with its unit in the
/// language's numbers, the Ls whole. None for a picker of no tool's or one that writes
/// nothing.
pub fn pick_warning_words(
    words: &Translator,
    definition: &ProcessingDefinition,
    picker: &apertrust_tools::Picker,
    warnings: &PickWarnings,
) -> Vec<(String, String)> {
    let tool = definition.tool.id;
    let Some(&control) = picker.writes.first() else {
        return Vec::new();
    };
    let unit = definition.control(control).and_then(|found| found.unit);
    let with_unit = |value: f32, decimals: usize| {
        let number = words.format_number(f64::from(value), decimals, true);
        match unit {
            Some(unit) => {
                let mut args = Args::new();
                args.set("value", number);
                words.text_with(&messages::unit_value(unit), Some(&args))
            }
            None => number,
        }
    };
    let lightness = |l: f32| words.format_number(f64::from(l), 0, false);
    let [
        clipped,
        clipped_tip,
        short,
        short_tip,
        dark,
        dark_tip,
        black_target,
        black_target_tip,
    ] = messages::PICK_WARNINGS;
    let mut lines = Vec::new();
    if let Some(declined) = warnings.declined {
        let (text, tip) = match declined {
            Declined::DarkArea => (dark, dark_tip),
            Declined::BlackTarget => (black_target, black_target_tip),
        };
        let mut args = Args::new();
        args.set("control", words.text(&messages::label(tool, control)));
        lines.push((words.text_with(text, Some(&args)), words.text(tip)));
    }
    if warnings.clipped {
        lines.push((words.text(clipped), words.text(clipped_tip)));
    }
    if let Some(held) = &warnings.short {
        let mut args = Args::new();
        args.set("control", words.text(&messages::label(tool, control)));
        args.set("value", with_unit(held.exposure, 0));
        args.set("reached", lightness(held.reached));
        args.set("target", lightness(held.target));
        let mut tip = words.text_with(short_tip, Some(&args));
        if held.black {
            tip.push('\n');
            tip.push_str(&words.text(&messages::short_black(tool, picker.id)));
        }
        lines.push((words.text_with(short, Some(&args)), tip));
    }
    lines
}

/// The name a reference's photo shows by, "IMG_2041": its file's name without its
/// extension, as Collections shows a photo, whatever folder it is in.
pub fn photo_name(path: &str) -> String {
    let path = std::path::Path::new(path);
    path.file_stem().or(path.file_name()).map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Whether the photos references were measured on are still there (decision 88): each
/// path asked on a thread of its own, never the interface's, so a slow share never holds
/// a frame, and a path still being asked is not asked again. The app asks for every
/// reference as each photo opens and for one as it is set.
#[derive(Debug)]
pub struct ReferencePhotos {
    gone: std::collections::BTreeSet<String>,
    asking: std::collections::BTreeSet<String>,
    answer: std::sync::mpsc::Sender<(String, bool)>,
    answers: std::sync::mpsc::Receiver<(String, bool)>,
    /// The open whose photo the references were last asked after for.
    asked_for: Option<u64>,
}

impl ReferencePhotos {
    pub fn new() -> ReferencePhotos {
        let (answer, answers) = std::sync::mpsc::channel();
        ReferencePhotos {
            gone: Default::default(),
            asking: Default::default(),
            answer,
            answers,
            asked_for: None,
        }
    }

    /// Whether `open`, the number of the open of the photo shown, is new since the last
    /// time this said so: the references are to be asked after again.
    pub fn photo_opened(&mut self, open: Option<u64>) -> bool {
        let new = open.is_some() && open != self.asked_for;
        if new {
            self.asked_for = open;
        }
        new
    }

    /// Asks whether `path` is there, on a thread of its own, unless it is being asked.
    pub fn check(&mut self, path: String, ctx: &egui::Context) {
        if !self.asking.insert(path.clone()) {
            return;
        }
        let answer = self.answer.clone();
        // The answer drawn as it comes, not at the next input.
        let ctx = ctx.clone();
        let asked = std::thread::Builder::new()
            .name("reference check".into())
            .spawn(move || {
                let there = std::path::Path::new(&path).try_exists().unwrap_or(true);
                let _ = answer.send((path, there));
                ctx.request_repaint();
            });
        if let Err(e) = asked {
            tracing::warn!(target: "settings", "reference not checked: no thread: {e}");
        }
    }

    /// Marks the answers that have come, without waiting for the others. Returns whether
    /// any changed what is marked.
    pub fn take(&mut self) -> bool {
        let mut changed = false;
        while let Ok((path, there)) = self.answers.try_recv() {
            self.asking.remove(&path);
            changed |= if there {
                self.gone.remove(&path)
            } else {
                self.gone.insert(path)
            };
        }
        changed
    }

    /// Whether the photo at `path` was found gone.
    pub fn gone(&self, path: &str) -> bool {
        self.gone.contains(path)
    }
}

/// What the viewer bar's words say to use a picker with: a pointer, in Standard, its
/// switch's modifier as the Mac (`mac`) or another system spells it, or a finger, in Touch
/// mode, tap, long-press and Done, with no modifier (decision 94).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    Pointer { mac: bool },
    Finger,
}

impl Hands {
    /// The hands of the interface's `mode`, on the Mac where `mac` says.
    pub fn of(mode: Mode, mac: bool) -> Hands {
        match mode {
            Mode::Standard => Hands::Pointer { mac },
            Mode::Touch => Hands::Finger,
        }
    }
}

/// The viewer bar's words while `picker` is on, measuring an area where `area` says
/// (`docs/pickers.md`, On the photo): which picker it is, the tool's title and the
/// picker's name, or what a pick will do where its words follow a setting ([`by_setting`],
/// "Exposure · Make an area middle grey"), and how to use it by the kinds it declares, in
/// `hands`' words, a pointer's with a switch's modifier for a picker with both, or a
/// finger's. `open` is the photo that is open, which a reference measured on it names as
/// this photo. `None` for the Colour picker's, whose words come with its tool.
pub fn bar_words(
    words: &Translator,
    tools: &[&dyn ProcessingTool],
    settings: &ToolSettings,
    open: Option<&std::path::Path>,
    picker: PhotoModeRef,
    area: bool,
    hands: Hands,
) -> Option<(String, String)> {
    let (definition, declared) = declared(tools, picker)?;
    let mut args = Args::new();
    args.set("tool", words.text(&messages::title(definition.tool.id)));
    // What a pick will do, where the picker's words follow a setting; a reference row's
    // picker's own words over the photo.
    let reference = (definition.rows())
        .any(|row| matches!(row, Row::Reference { picker, .. } if *picker == declared.id));
    let hint = by_setting(words, definition, declared, settings, open, "hint").or_else(|| {
        reference.then(|| words.text(&messages::picker_hint(definition.tool.id, declared.id)))
    });
    args.set(
        "picker",
        hint.unwrap_or_else(|| name(words, definition, declared.id)),
    );
    let name = words.text_with("picker-bar-name", Some(&args));
    let mut args = Args::new();
    if let Hands::Pointer { mac } = hands {
        args.set("command", if mac { "Cmd" } else { "Ctrl" });
    }
    // Touch mode's words are each Standard message's with `-touch`, the picker's own
    // sentence its `-what-touch` (decision 105).
    let touch = hands == Hands::Finger;
    let id = |standard: &str| {
        if touch {
            format!("{standard}-touch")
        } else {
            standard.to_owned()
        }
    };
    let what = || {
        let [.., what, what_touch] = messages::picker(definition.tool.id, declared.id);
        words.text(if touch { &what_touch } else { &what })
    };
    // A picker that takes one kind keeps it; one with both switches until 105.5.
    let how = match declared.kind {
        PickerKind::Area => words.text(&id("picker-bar-area")),
        PickerKind::Point => {
            args.set("what", what());
            words.text_with(&id("picker-bar-point"), Some(&args))
        }
        PickerKind::PointArea if area => words.text_with(&id("picker-bar-both-area"), Some(&args)),
        PickerKind::PointArea => {
            args.set("what", what());
            words.text_with(&id("picker-bar-both-point"), Some(&args))
        }
    };
    Some((name, how))
}

/// The id of the picker's node on the photo, whatever draws it.
pub fn photo_id() -> egui::Id {
    egui::Id::unique("picker on the photo")
}

/// Asks the picker's node on the photo to take the keyboard's focus as it next shows: a
/// picker turned on moves the focus to the photo, as darktable gives the centre view the
/// focus (`lib.c:1590`).
pub fn focus_photo(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(photo_id().with("focus"), true);
        d.remove::<(PhotoModeRef, u64)>(photo_id().with("give back"));
    });
}

/// How many egui passes after Esc the picker's button may take the focus back, counted by
/// `Context::cumulative_pass_nr`, not frames shown: a frame may run more than one pass,
/// as when egui asks to discard one. The next pass, or the one after where the first
/// drew the button before the picker turned off; later the focus never jumps to it.
const GIVE_BACK: u64 = 2;

/// Asks `picker`'s button to take the focus back as it is next drawn, within [`GIVE_BACK`]
/// frames: Esc on the photo.
fn give_back(ctx: &egui::Context, picker: PhotoModeRef) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(photo_id().with("give back"), (picker, pass)));
}

/// Whether `picker`'s button takes the focus back now, which it then has.
pub fn takes_back(ctx: &egui::Context, picker: PhotoModeRef) -> bool {
    let id = photo_id().with("give back");
    let Some((asked, at)) = ctx.data(|d| d.get_temp::<(PhotoModeRef, u64)>(id)) else {
        return false;
    };
    let late = ctx.cumulative_pass_nr() > at + GIVE_BACK;
    if late || asked == picker {
        ctx.data_mut(|d| d.remove::<(PhotoModeRef, u64)>(id));
    }
    asked == picker && !late
}

/// The active picker over the photo this frame.
pub struct OnPhoto<'a> {
    pub picker: PhotoModeRef,
    /// The kinds it declares, both for the Colour picker's: one kind it keeps on the photo,
    /// both it switches (decision 105).
    pub kind: PickerKind,
    /// The photo area, the part of the photo shown, which takes the pointer and cuts the
    /// marks: the whole photo's rectangle at Fit.
    pub area: Rect,
    /// The whole photo's rectangle on the screen at the zoom, larger than the area where
    /// the photo overflows it, which the marks are placed on (`docs/gui.md`, On-photo
    /// overlays).
    pub photo: Rect,
    /// The whole photo's size in points at Fit, `photo`'s there: a click's area keeps its
    /// size at Fit on the screen at every zoom (decision 105).
    pub fitted: Vec2,
    /// The whole photo's size in pixels of the frame's scale, so a frame pixel spans
    /// `photo`'s width over its first.
    pub pixels: [u32; 2],
    /// Where the picker is, as shown ([`Mirror::region`]).
    pub region: Region,
    /// Where `Switch` takes it ([`Mirror::switched`]).
    pub switched: Region,
    /// What its point sampled, as the screen shows it.
    pub colour: Color32,
    /// Its name, as the viewer bar gives it ([`name`]).
    pub name: &'a str,
    /// The label naming its tool by its area or point ([`label`]); none drawn while empty.
    pub label: &'a str,
    /// Its icon beside the pointer ([`badge`]).
    pub badge: Icon,
    /// Whether A is held, which pans over the picker (darktable's force-pan): its
    /// marks stay and its node keeps the focus, but a press is the pan's, and a drag under
    /// way ends where it was.
    pub panning: bool,
}

/// What a press of the picker on the photo moves, between the press and the release.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// The point follows the pointer; `last` is where it was sent last.
    Point { last: [f32; 2] },
    /// The area runs from `held`, the corner or the press that stays, to the pointer;
    /// `last` is what was sent last, which the release sends again as done.
    Area {
        held: [f32; 2],
        last: Option<([f32; 2], [f32; 2])>,
        /// Whether it began on a corner of the area shown, which it resizes, and not
        /// elsewhere, where it draws a new area.
        corner: bool,
    },
}

/// A press on the photo with its drag, between the press and the release.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// Where it went down, on the screen.
    origin: Pos2,
    /// Whether the pointer has gone past [`CLICK`] from `origin`: a drag from then to the
    /// release, wherever it goes after; until then a click, and nothing follows it.
    dragging: bool,
    drag: Drag,
}

/// How near an area's edges, in points, a press takes their corner, strictly within it.
const CORNER: f32 = 6.0;

/// How far, in points on the screen, a press may move from where it went down and stay a
/// click (decision 105): egui's default `max_click_dist`, a drag only past it, but by
/// distance alone, never by egui's click time.
const CLICK: f32 = 6.0;

/// Whether a press that went down at `origin` is a drag with the pointer at `pos`: past
/// [`CLICK`] points from it, however long it has been held. An Adjust photo mode's press
/// too ([`mod@crate::photo_modes::adjust`]).
pub fn dragging(origin: Pos2, pos: Pos2) -> bool {
    origin.distance(pos) > CLICK
}

/// Whether a secondary press, `secondary`, resets the picker at `region`: on an area, from
/// the secondary button itself, and in Touch mode (`touch`) from a finger's long press too,
/// egui's `long_touched`, the secondary press there (decision 94); in Standard egui's long
/// press on a touch screen is no right-click (decision 105).
fn resets(secondary: bool, long_touched: bool, touch: bool, region: Region) -> bool {
    secondary && (touch || !long_touched) && matches!(region, Region::Area(_))
}

/// What the picker on the photo did this frame ([`on_photo`]).
#[derive(Debug, Default, PartialEq)]
pub struct PhotoPicked {
    /// The commands the pointer and the keys sent, in order.
    pub commands: Vec<PhotoModeCommand>,
    /// While a drag holds the pointer past the photo area's edge, how far past, in points:
    /// the view moves that far towards it each frame, as darktable's
    /// (`src/views/darkroom.c:3895-3902`).
    pub pan: Option<Vec2>,
    /// Where a key moved the mark past the photo area's edge, the mark's box grown by its
    /// reach, in the photo's coordinates: the view moves just enough to show it again
    /// (`docs/gui.md`, On-photo overlays, At every zoom).
    pub reveal: Option<Rect>,
}

/// Draws the picker's marks over the photo and returns what the pointer and the keys did
/// this frame. Its node takes the focus where asked ([`focus_photo`]); Esc's `Off` gives
/// it back to the picker's button. The pointer over it is the picker's icon, the crosshair
/// while a new area is drawn, and the diagonal resize pointer over or on an area's corner.
#[expect(
    clippy::too_many_lines,
    reason = "the picker's marks over the photo with their pointer and keys, in the order egui needs them"
)]
pub fn on_photo(ui: &mut egui::Ui, on: &OnPhoto) -> PhotoPicked {
    let ctx = ui.ctx().clone();
    let id = photo_id();
    // While A is held the pan takes the pointer, the node keeping its focus.
    let sense = if on.panning {
        Sense::focusable_noninteractive()
    } else {
        Sense::click_and_drag()
    };
    let response = ui.interact(on.area, id, sense);
    if ctx.data_mut(|d| d.remove_temp::<bool>(id.with("focus"))) == Some(true) {
        response.request_focus();
    }
    // The arrows and Esc are the picker's, never egui's moves of the focus.
    let keeps = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
        ..Default::default()
    };
    keep_keys(&ctx, id, keeps);
    let size = on.photo.size();
    let pixel = [
        1.0 / on.pixels[0].max(1) as f32,
        1.0 / on.pixels[1].max(1) as f32,
    ];
    // The pointer held inside the area, past which the view moves instead.
    let at = |pos: Pos2| {
        let p = (on.area.clamp(pos) - on.photo.min) / size;
        [p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0)]
    };
    let mut commands = Vec::new();

    // The pointer.
    let drag_id = id.with("drag");
    let mut drag: Option<Press> = ctx.data(|d| d.get_temp(drag_id));
    let (pressed, released, down, moved, pos, origin, modifiers) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.primary_down(),
            i.pointer.delta() != Vec2::ZERO,
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.modifiers,
        )
    });
    // A touch screen's pinch zooms the photo: a drag its first finger began ends where it
    // was, and the fingers pick nothing more until they lift.
    let pinching = ui.input(|i| i.multi_touch().is_some());
    let released = released || ((pinching || on.panning) && drag.is_some());
    let pinching = pinching || on.panning;
    // A drag lasts while the button is held: one whose release this never saw, as the
    // picker turned off under it, is over.
    if !(down || released) {
        drag = None;
    }
    let keys = pick_keys(modifiers);
    // The press where it was, a move after it in the same frame then followed.
    let pressed_at = origin
        .or(pos)
        .filter(|&at| pressed && !pinching && on.area.contains(at) && response.contains_pointer());
    if let Some(origin) = pressed_at {
        response.request_focus();
        let mac = ctx.os() == egui::os::OperatingSystem::Mac;
        drag =
            pressed_on(&mut commands, on, at(origin), origin, modifiers, mac).map(|drag| Press {
                origin,
                dragging: false,
                drag,
            });
    }
    let moved = moved && pressed_at.is_none_or(|origin| pos != Some(origin));
    // Held past the area's edge, the view moves under a still pointer: followed too, and
    // on the release, so it ends where the pointer is on the photo as now placed.
    let outside = pos.is_some_and(|pos| !on.area.contains(pos));
    let held_past = drag.is_some_and(|press| press.dragging) && (down || released) && outside;
    let moved = !pinching && (moved || held_past);
    // A click until the pointer goes past the threshold: what the press sent stays.
    if let (Some(press), Some(pos), true) = (drag, pos, moved)
        && (press.dragging || dragging(press.origin, pos))
    {
        let to = at(pos);
        let followed = match press.drag {
            Drag::Point { .. } => {
                commands.push(PhotoModeCommand::Point {
                    at: to,
                    done: false,
                    keys,
                });
                Drag::Point { last: to }
            }
            Drag::Area { held, corner, .. } => {
                let to = at_least_a_pixel(held, to, pixel);
                commands.push(PhotoModeCommand::Area {
                    from: held,
                    to,
                    done: false,
                    keys,
                });
                Drag::Area {
                    held,
                    last: Some((held, to)),
                    corner,
                }
            }
        };
        drag = Some(Press {
            dragging: true,
            drag: followed,
            ..press
        });
    }
    // In Touch mode a finger's long press is the secondary press, the right-click's
    // (decision 94): the press it holds ends there, an area reset in place of its release.
    let touch = apertrust_ui::mode(&ctx) == Mode::Touch;
    let secondary = touch::secondary_clicked(&response, Secondary::Own);
    let long = touch && response.long_touched();
    let reset = resets(secondary, response.long_touched(), touch, on.region);
    if (released || long)
        && let Some(ended) = drag.take()
        && !(long && reset)
    {
        match ended.drag {
            Drag::Point { last } => commands.push(PhotoModeCommand::Point {
                at: last,
                done: true,
                keys,
            }),
            Drag::Area {
                last: Some((from, to)),
                ..
            } => commands.push(PhotoModeCommand::Area {
                from,
                to,
                done: true,
                keys,
            }),
            // A corner taken and let go where it was moves nothing.
            Drag::Area { last: None, .. } => {}
        }
    }
    if reset {
        commands.push(PhotoModeCommand::Reset);
    }
    // The picker's own icon as the pointer, the corner's diagonal resize pointer over a corner
    // a press would take and while it is dragged, and the crosshair while a new area is
    // drawn. In Touch mode a finger has no pointer to carry the icon, so the overlay draws
    // it.
    let area_dragged = drag.is_some_and(|press| matches!(press.drag, Drag::Area { .. }));
    let env = pointer::env(&ctx);
    let mut badge_in_pointer = false;
    if let Some(resize) = resizing(on, drag, pos, response.hovered()) {
        pointer::request(&ctx, Pointer::Resize(resize));
    } else if !on.panning && (response.hovered() || drag.is_some()) {
        let drawing = drag.is_some_and(|press| press.dragging && area_dragged);
        let pointer = if touch || drawing {
            Pointer::Precise { badge: None }
        } else {
            Pointer::Picker(on.badge)
        };
        badge_in_pointer = pointer::request(&ctx, pointer).badge_in_pointer;
    }
    // The keys and screen readers' actions, while the node has the focus.
    let (mut region, mut switched) = (on.region, on.switched);
    let mut keyed = false;
    for command in &commands {
        (region, switched) = followed(command, region, switched);
    }
    if response.has_focus() {
        let pressed = ui.input_mut(|i| {
            let mut taken = Vec::new();
            i.events.retain(|event| match *event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if picker_key(key, modifiers).is_some() => {
                    taken.extend(picker_key(key, modifiers));
                    false
                }
                _ => true,
            });
            taken
        });
        for key in pressed {
            let Some(command) = key_command(key, on.kind, region, pixel) else {
                continue;
            };
            if command == PhotoModeCommand::Off {
                give_back(&ctx, on.picker);
            } else {
                keyed = true;
            }
            // Keyboard changes end a pointer gesture at its old region.
            drag = None;
            (region, switched) = followed(&command, region, switched);
            commands.push(command);
        }
    }
    let requests = ui.input(|i| {
        let along = |action| i.num_accesskit_action_requests(id, action);
        let custom = |which: i32| {
            i.accesskit_action_requests(id, Action::CustomAction)
                .filter(|r| r.data == Some(ActionData::CustomAction(which)))
                .count()
        };
        [
            (Step::Right, along(Action::Increment)),
            (Step::Left, along(Action::Decrement)),
            (Step::Up, custom(MOVE_UP)),
            (Step::Down, custom(MOVE_DOWN)),
        ]
    });
    for (step, count) in requests {
        for _ in 0..count {
            let command = key_command(PickerKey::Move(step, 1.0), on.kind, region, pixel);
            if let Some(command) = command {
                drag = None;
                keyed = true;
                (region, switched) = followed(&command, region, switched);
                commands.push(command);
            }
        }
    }

    ctx.data_mut(|d| match drag {
        Some(drag) => {
            d.insert_temp(drag_id, drag);
        }
        None => d.remove::<Press>(drag_id),
    });
    // A drag past the area's edge, once past the threshold.
    let pan = (drag.is_some_and(|press| press.dragging) && down)
        .then_some(pos)
        .flatten()
        .map(|pos| pos - on.area.clamp(pos))
        .filter(|past| *past != Vec2::ZERO);

    // The marks, at what was sent this frame.
    let place = match region {
        Region::Point(at) => PickerPlace::Point {
            at: pos2(at[0], at[1]),
            colour: on.colour,
        },
        Region::Area(area) => PickerPlace::Area(Rect::from_min_max(
            pos2(area[0], area[1]),
            pos2(area[2], area[3]),
        )),
    };
    let zoom = on.photo.width() / on.pixels[0].max(1) as f32;
    let painter = ui.painter_at(on.area);
    let overlay = Overlay::new(&painter, on.photo, zoom);
    PickerMarks::new(place)
        .focused(response.has_focus())
        .paint(&overlay);
    paint_label(&overlay, on, place, response.has_focus());
    // None while A held gives the pointer to the pan, and where the pointer's image
    // carries the badge.
    let pointer = pos.filter(|_| !on.panning && !badge_in_pointer && response.contains_pointer());
    let size = env.fallback_badge(ctx.pixels_per_point());
    paint_badge(&overlay, on, pointer, area_dragged, size);
    let reveal = keyed.then(|| revealed(on, region, &overlay)).flatten();

    // To screen readers.
    let words = apertrust_ui::translator(&ctx);
    let mut args = Args::new();
    args.set("picker", on.name);
    let (kind, value) = match region {
        Region::Point([x, y]) => {
            args.set("x", percent(&words, x));
            args.set("y", percent(&words, y));
            ("picker-photo-point", "picker-photo-at-point")
        }
        Region::Area([left, top, right, bottom]) => {
            args.set("left", percent(&words, left));
            args.set("top", percent(&words, top));
            args.set("right", percent(&words, right));
            args.set("bottom", percent(&words, bottom));
            ("picker-photo-area", "picker-photo-at-area")
        }
    };
    let label = words.text_with(kind, Some(&args));
    let value = words.text_with(value, Some(&args));
    let [up, down] = ["picker-photo-up", "picker-photo-down"].map(|id| words.text(id));
    response.widget_info(|| WidgetInfo::labeled(Role::Group, true, &label));
    ctx.accesskit_node_builder(id, |node| {
        node.set_value(value);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
        node.set_custom_actions([
            CustomAction {
                id: MOVE_UP,
                description: up,
            },
            CustomAction {
                id: MOVE_DOWN,
                description: down,
            },
        ]);
    });
    PhotoPicked {
        commands,
        pan,
        reveal,
    }
}

/// The label naming the picker's tool by its area or point at `place`, `focused` while its
/// node has the keyboard's focus, inside the photo area (`docs/pickers.md`, On the photo):
/// decorative, no target, and nothing while the mark is wholly out of view.
fn paint_label(overlay: &Overlay, on: &OnPhoto, place: PickerPlace, focused: bool) {
    if on.label.is_empty() {
        return;
    }
    let mark = match place {
        PickerPlace::Area(area) => Labelled::Area { area, focused },
        PickerPlace::Point { at, .. } => Labelled::Point(at),
    };
    overlay.mark_label(mark, on.label, on.area);
}

/// The overlay's badge, the fallback where the pointer's image does not carry it: the
/// picker's icon `size` points square, as far from `pointer` across and down, while it is
/// over the photo area, hidden while an area is `dragged`, the label then saying whose it
/// is (`docs/pickers.md`, On the photo). Drawn, not a system pointer, so it trails the
/// pointer by a frame.
fn paint_badge(overlay: &Overlay, on: &OnPhoto, pointer: Option<Pos2>, dragged: bool, size: f32) {
    if let Some(pointer) = pointer.filter(|&at| !dragged && on.area.contains(at)) {
        overlay.badge(on.badge, pointer, on.area, size, size);
    }
}

/// The box the mark at `region` needs in view, its reach round it on the `overlay`, in the
/// photo's coordinates, where it leaves the photo area: None while it is all in view.
fn revealed(on: &OnPhoto, region: Region, overlay: &Overlay) -> Option<Rect> {
    let mark = match region {
        Region::Point([x, y]) => to_screen(on.photo, [x, y, x, y]),
        Region::Area(area) => to_screen(on.photo, area),
    };
    let needed = mark.expand(overlay.reach(Point::Active, Weight::Normal));
    let size = on.photo.size();
    let photo = |at: Pos2| ((at - on.photo.min) / size).to_pos2();
    (!on.area.contains_rect(needed))
        .then(|| Rect::from_min_max(photo(needed.min), photo(needed.max)))
}

/// What a press at `at`, in the photo's coordinates, `pos` on the screen, with `modifiers`
/// held, on the Mac where `mac`, sends into `commands`, and the drag it starts: Ctrl alone
/// (Cmd on the Mac) switches point and area on a picker that takes both, and is a plain
/// press carrying `command` on one that takes one kind (decision 105); the Mac's
/// Control-click is a right-click, resetting an area; with a point, the point moves there; with an area, a press within
/// [`CORNER`] points of its nearest edge on each axis takes that corner, the opposite one
/// held, as darktable's (`darkroom.c:4050-4062`), and one elsewhere starts a new area round
/// it, the click's area, of the size on screen it has at Fit, where it is
/// [`Region::pressed`]'s (decision 105).
fn pressed_on(
    commands: &mut Vec<PhotoModeCommand>,
    on: &OnPhoto,
    at: [f32; 2],
    pos: Pos2,
    modifiers: Modifiers,
    mac: bool,
) -> Option<Drag> {
    let keys = pick_keys(modifiers);
    if mac_right_click(modifiers, mac) {
        if matches!(on.region, Region::Area(_)) {
            commands.push(PhotoModeCommand::Reset);
        }
        return None;
    }
    if on.kind == PickerKind::PointArea && command_alone(modifiers, mac) {
        commands.push(PhotoModeCommand::Switch);
        return None;
    }
    let area = match on.region {
        Region::Point(_) => {
            commands.push(PhotoModeCommand::Point {
                at,
                done: false,
                keys,
            });
            return Some(Drag::Point { last: at });
        }
        Region::Area(area) => area,
    };
    let rect = to_screen(on.photo, area);
    // The nearest edge on each axis, darktable's `MIN(dx0, dx1) < hx`; the corner held is
    // the opposite one.
    let (left, right) = ((pos.x - rect.left()).abs(), (pos.x - rect.right()).abs());
    let (top, bottom) = ((pos.y - rect.top()).abs(), (pos.y - rect.bottom()).abs());
    if left.min(right) < CORNER && top.min(bottom) < CORNER {
        let held = [
            if left < right { area[2] } else { area[0] },
            if top < bottom { area[3] } else { area[1] },
        ];
        return Some(Drag::Area {
            held,
            last: None,
            corner: true,
        });
    }
    // As tall on screen as it is wide, as the session's one-shot pick makes it, and as
    // wide on screen as at Fit, where `scale` is exactly 1, so the area is `pressed`'s
    // there to the bit.
    let size = on.photo.size();
    let aspect = size.x / size.y.max(1.0);
    let scale = on.fitted.x / size.x.max(1.0);
    let half = [PRESSED * scale, PRESSED * aspect * scale];
    let [left, top, right, bottom] = Region::around(at, half);
    let (from, to) = ([left, top], [right, bottom]);
    commands.push(PhotoModeCommand::Area {
        from,
        to,
        done: false,
        keys,
    });
    Some(Drag::Area {
        held: at,
        last: Some((from, to)),
        corner: false,
    })
}

/// Whether a press at `pos` would take a corner of the area on the photo, strictly within
/// [`CORNER`] of an edge on each axis, as [`pressed_on`] takes it.
fn on_corner(on: &OnPhoto, pos: Pos2) -> bool {
    let Region::Area(area) = on.region else {
        return false;
    };
    let rect = to_screen(on.photo, area);
    let near = |a: f32, b: f32, at: f32| (at - a).abs().min((at - b).abs()) < CORNER;
    near(rect.left(), rect.right(), pos.x) && near(rect.top(), rect.bottom(), pos.y)
}

/// The resize pointer of the corner the pointer is on or drags, if any: while a corner is
/// dragged, the one that moves, the side of the held corner that it is on; else,
/// where the pointer `hovered` the photo with no A held and no press under way over a corner
/// a press would take, that corner of the area shown, as the quadrant of its centre the
/// pointer is in.
fn resizing(on: &OnPhoto, drag: Option<Press>, pos: Option<Pos2>, hovered: bool) -> Option<Resize> {
    let at_photo = |at: [f32; 2]| to_screen(on.photo, [at[0], at[1], at[0], at[1]]).min;
    if let Some(Press {
        drag: Drag::Area {
            held,
            last,
            corner: true,
        },
        ..
    }) = drag
    {
        // Where the corner is: where it was sent last, kept inside the photo and off the
        // held corner, else at the pointer.
        let at = last.map(|(_, to)| at_photo(to)).or(pos)?;
        let held = at_photo(held);
        return Some(diagonal(at.x < held.x, at.y < held.y));
    }
    // A new area drawn has the pointer at its own corner: that is no corner to take.
    let Region::Area(area) = on.region else {
        return None;
    };
    let pos = pos.filter(|&pos| drag.is_none() && !on.panning && hovered && on_corner(on, pos))?;
    let centre = to_screen(on.photo, area).center();
    Some(diagonal(pos.x < centre.x, pos.y < centre.y))
}

/// The diagonal resize pointer of the corner on the west or the east side, the north or the
/// south, as `west` and `north` say.
fn diagonal(west: bool, north: bool) -> Resize {
    match (north, west) {
        (true, true) => Resize::NorthWest,
        (true, false) => Resize::NorthEast,
        (false, false) => Resize::SouthEast,
        (false, true) => Resize::SouthWest,
    }
}

/// The picker's place after `command`, at `region` with `switched` its other kind's, and
/// its other kind's then: a switch trades them.
fn followed(command: &PhotoModeCommand, region: Region, switched: Region) -> (Region, Region) {
    let next = follow(command, region, switched);
    if *command == PhotoModeCommand::Switch {
        (next, region)
    } else {
        (next, switched)
    }
}

/// The custom actions' ids: Move up and Move down.
const MOVE_UP: i32 = 0;
const MOVE_DOWN: i32 = 1;

/// A direction a key moves the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Left,
    Right,
    Up,
    Down,
}

/// What a key does to the picker on the photo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PickerKey {
    /// The point or the whole area, by this many frame pixels.
    Move(Step, f32),
    /// An area's right or bottom edge, by this many frame pixels.
    Resize(Step, f32),
    Switch,
    Reset,
    Off,
}

/// The picker's key `key` with `modifiers` is, if any: the arrows alone or with Shift,
/// with Alt and maybe Shift, Space, Delete, Backspace and Esc alone.
fn picker_key(key: Key, modifiers: Modifiers) -> Option<PickerKey> {
    let command = modifiers.command || modifiers.ctrl || modifiers.mac_cmd;
    if command {
        return None;
    }
    let step = match key {
        Key::ArrowLeft => Some(Step::Left),
        Key::ArrowRight => Some(Step::Right),
        Key::ArrowUp => Some(Step::Up),
        Key::ArrowDown => Some(Step::Down),
        _ => None,
    };
    let by = if modifiers.shift { 10.0 } else { 1.0 };
    if let Some(step) = step {
        return Some(if modifiers.alt {
            PickerKey::Resize(step, by)
        } else {
            PickerKey::Move(step, by)
        });
    }
    if modifiers.shift || modifiers.alt {
        return None;
    }
    match key {
        Key::Space => Some(PickerKey::Switch),
        Key::Delete | Key::Backspace => Some(PickerKey::Reset),
        Key::Escape => Some(PickerKey::Off),
        _ => None,
    }
}

/// The command `key` sends with the picker of `kind` at `region`, a frame pixel `pixel` of
/// the photo on each axis: a move or a resize held inside the photo, an area at least a
/// pixel each way. A resize of a point sends nothing, and so does a switch of a picker that
/// takes one kind (decision 105).
fn key_command(
    key: PickerKey,
    kind: PickerKind,
    region: Region,
    pixel: [f32; 2],
) -> Option<PhotoModeCommand> {
    let keys = PickKeys::default();
    let delta = |step: Step, by: f32| match step {
        Step::Left => [-by * pixel[0], 0.0],
        Step::Right => [by * pixel[0], 0.0],
        Step::Up => [0.0, -by * pixel[1]],
        Step::Down => [0.0, by * pixel[1]],
    };
    Some(match (key, region) {
        (PickerKey::Move(step, by), Region::Point(at)) => {
            let [dx, dy] = delta(step, by);
            PhotoModeCommand::Point {
                at: [(at[0] + dx).clamp(0.0, 1.0), (at[1] + dy).clamp(0.0, 1.0)],
                done: true,
                keys,
            }
        }
        (PickerKey::Move(step, by), Region::Area([left, top, right, bottom])) => {
            let [dx, dy] = delta(step, by);
            // The whole area, held inside the photo at its size.
            let dx = dx.clamp(-left, 1.0 - right);
            let dy = dy.clamp(-top, 1.0 - bottom);
            PhotoModeCommand::Area {
                from: [left + dx, top + dy],
                to: [right + dx, bottom + dy],
                done: true,
                keys,
            }
        }
        (PickerKey::Resize(step, by), Region::Area([left, top, right, bottom])) => {
            let [dx, dy] = delta(step, by);
            let right = (right + dx).clamp((left + pixel[0]).min(1.0), 1.0);
            let bottom = (bottom + dy).clamp((top + pixel[1]).min(1.0), 1.0);
            PhotoModeCommand::Area {
                from: [left, top],
                to: [right, bottom],
                done: true,
                keys,
            }
        }
        (PickerKey::Resize(..), Region::Point(_)) => return None,
        (PickerKey::Switch, _) if kind == PickerKind::PointArea => PhotoModeCommand::Switch,
        (PickerKey::Switch, _) => return None,
        (PickerKey::Reset, _) => PhotoModeCommand::Reset,
        (PickerKey::Off, _) => PhotoModeCommand::Off,
    })
}

/// `to`, moved where needed to be at least a frame pixel from `from` on each axis, inside
/// the photo.
pub fn at_least_a_pixel(from: [f32; 2], to: [f32; 2], pixel: [f32; 2]) -> [f32; 2] {
    let apart = |a: f32, b: f32, least: f32| {
        if (b - a).abs() >= least {
            b
        } else if b >= a && a + least <= 1.0 || a - least < 0.0 {
            a + least
        } else {
            a - least
        }
    };
    [
        apart(from[0], to[0], pixel[0]),
        apart(from[1], to[1], pixel[1]),
    ]
}

/// An area in the photo's coordinates, left, top, right and bottom, on the screen.
fn to_screen(photo: Rect, [left, top, right, bottom]: [f32; 4]) -> Rect {
    let at = |x: f32, y: f32| photo.min + vec2(x * photo.width(), y * photo.height());
    Rect::from_min_max(at(left, top), at(right, bottom))
}

/// A share of the photo, 0 to 1, as a whole percentage in the language's numbers.
fn percent(words: &Translator, share: f32) -> String {
    words.format_number(f64::from(share) * 100.0, 0, false)
}

/// The colour a reading's frame part measured, its mean as the screen shows it; clear
/// where it measured none.
pub fn sampled(reading: Option<&PickerReading>) -> Color32 {
    let Some([r, g, b]) = reading.and_then(|r| r.frame).map(|frame| frame.rgb[0]) else {
        return Color32::TRANSPARENT;
    };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(byte(r), byte(g), byte(b))
}

/// How long the pointer or the keys rest before a pick is read out.
pub const RESTS: Duration = Duration::from_millis(500);

/// What the live region reads out of a pick (`docs/pickers.md`, Accessibility): once a
/// reading includes the last command that moved or pressed the picker and the picker has
/// rested [`RESTS`], each control the pick changed with its value, from the values that
/// follow, or where it changed none the colour the frame measured.
#[derive(Debug, Default)]
pub struct Said {
    /// The picker its pick and its words are about.
    picker: Option<PhotoModeRef>,
    rest: Option<Rest>,
    text: String,
}

/// A pick waiting to be read out.
#[derive(Debug)]
struct Rest {
    /// When the picker last moved, and by which command.
    at: Instant,
    number: u64,
    /// The picker's tool's values when its gesture began.
    before: Vec<(&'static str, ControlValue)>,
}

impl Said {
    /// What the live region says now.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The picker on is `active`, as the mirror shows it: another, or none, as it turns off
    /// or the photo is left, forgets the pick waiting and what was said.
    pub fn follow(&mut self, active: Option<PhotoModeRef>) {
        if active != self.picker {
            *self = Said {
                picker: active,
                ..Said::default()
            };
        }
    }

    /// The command numbered `number`, which applies a reading, was sent at `now` for
    /// `picker`, the values shown being `values`: the moves of one gesture are read out
    /// once, against the values before its first.
    pub fn moved(&mut self, number: u64, now: Instant, picker: PhotoModeRef, values: &Values) {
        self.follow(Some(picker));
        let before = match self.rest.take() {
            Some(rest) => rest.before,
            None => tool_values(picker, values),
        };
        self.rest = Some(Rest {
            at: now,
            number,
            before,
        });
    }

    /// The picker rested again at `now` with nothing new to measure: the pick waiting, if
    /// any, waits from then, for the reading it already awaits.
    pub fn rested(&mut self, now: Instant) {
        if let Some(rest) = &mut self.rest {
            rest.at = now;
        }
    }

    /// Reads the pick out where it is due at `now`, from `reading` and the values shown;
    /// returns how long until it is due, for a frame then.
    pub fn update(
        &mut self,
        now: Instant,
        reading: Option<&PickerReading>,
        values: &Values,
        tools: &[&dyn ProcessingTool],
        words: &Translator,
    ) -> Option<Duration> {
        let rest = self.rest.as_ref()?;
        let due = rest.at + RESTS;
        if now < due {
            return Some(due - now);
        }
        let reading = reading.filter(|r| r.through >= rest.number)?;
        let rest = self.rest.take()?;
        self.text = said(reading, &rest.before, values, tools, words);
        None
    }
}

/// The controls of `picker`'s tool, as `values` show them.
pub fn tool_values(picker: PhotoModeRef, values: &Values) -> Vec<(&'static str, ControlValue)> {
    let PhotoModeRef::Tool { tool, .. } = picker else {
        return Vec::new();
    };
    values
        .tools
        .iter()
        .find(|state| state.tool == tool)
        .map(|state| {
            state
                .controls
                .iter()
                .map(|c| (c.control, c.value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// What `reading` read out says: for a picker with a pick warnings row, its warnings first,
/// then each control its pick wrote that differs from `before`, with its value, joined by
/// ". " (decision 88); with no warning, the changed controls joined by ", "; with neither,
/// the frame's mean colour.
pub fn said(
    reading: &PickerReading,
    before: &[(&'static str, ControlValue)],
    values: &Values,
    tools: &[&dyn ProcessingTool],
    words: &Translator,
) -> String {
    let now = tool_values(reading.mode, values);
    let declared = declared(tools, reading.mode);
    let changed: Vec<String> = declared
        .map(|(definition, declared)| {
            let writes = declared.writes.iter().copied();
            changed_words(words, definition, writes, before, &now)
        })
        .unwrap_or_default();
    // A picker with a pick warnings row says its warnings first (decision 88).
    let mut lines = Vec::new();
    if let Some((definition, declared)) = declared {
        let has_row = (definition.rows())
            .any(|row| matches!(row, Row::PickWarnings { picker } if *picker == declared.id));
        let picked = reading.tool.as_ref().and_then(|tool| tool.picked.as_ref());
        if has_row && let Some(shown) = picked {
            let warned = pick_warning_words(words, definition, declared, &shown.warnings);
            lines.extend(warned.into_iter().map(|(text, _)| text));
        }
    }
    let warned = !lines.is_empty();
    lines.extend(changed);
    if !lines.is_empty() {
        return lines.join(if warned { ". " } else { ", " });
    }
    let Some(frame) = reading.frame else {
        return String::new();
    };
    let mut args = Args::new();
    for (name, v) in ["red", "green", "blue"].into_iter().zip(frame.rgb[0]) {
        let byte = (f64::from(v).clamp(0.0, 1.0) * 255.0).round();
        args.set(name, words.format_number(byte, 0, false));
    }
    words.text_with("picker-said-rgb", Some(&args))
}

/// The words of each of `controls`, of `definition`'s tool, whose value in `now` differs
/// from `before`: its label and its value as its row shows it, "Rotation +3.40°". A
/// picker's pick and an Adjust photo mode's gesture ([`mod@crate::photo_modes::adjust`])
/// say them.
pub fn changed_words(
    words: &Translator,
    definition: &ProcessingDefinition,
    controls: impl IntoIterator<Item = &'static str>,
    before: &[(&'static str, ControlValue)],
    now: &[(&'static str, ControlValue)],
) -> Vec<String> {
    (controls.into_iter())
        .filter_map(|control| {
            let value = &now.iter().find(|(c, _)| *c == control)?.1;
            let was = before.iter().find(|(c, _)| *c == control).map(|(_, v)| v);
            if was == Some(value) {
                return None;
            }
            let mut args = Args::new();
            let label = messages::label(definition.tool.id, control);
            args.set("control", words.text(&label));
            args.set("value", value_said(words, definition, control, value)?);
            Some(words.text_with("picker-said-control", Some(&args)))
        })
        .collect()
}

/// A control's value as its row shows it: a number with its row's decimals, signed where
/// its range spans zero, and its unit; an option by its words.
fn value_said(
    words: &Translator,
    definition: &ProcessingDefinition,
    control: &str,
    value: &ControlValue,
) -> Option<String> {
    let tool = definition.tool.id;
    let found = definition.control(control)?;
    match (found.kind, value) {
        (ControlKind::Number { min, max, .. }, ControlValue::Number(value)) => {
            let decimals = definition
                .rows()
                .find_map(|row| match row {
                    Row::Slider(slider) if slider.control == control => Some(slider.decimals),
                    _ => None,
                })
                .unwrap_or(2);
            let signed = min < 0.0 && max > 0.0;
            let number = words.format_number(f64::from(*value), usize::from(decimals), signed);
            Some(match found.unit {
                Some(unit) => {
                    let mut args = Args::new();
                    args.set("value", number);
                    words.text_with(&messages::unit_value(unit), Some(&args))
                }
                None => number,
            })
        }
        (ControlKind::Choice { options, .. }, ControlValue::Choice(index)) => {
            let option = options.get(*index as usize)?;
            Some(words.text(&messages::option(tool, control, option)))
        }
        _ => None,
    }
}

/// The polite live region at `at`, saying `text`: a status that takes no room.
pub fn live_region(ui: &mut egui::Ui, at: Pos2, text: &str) {
    apertrust_ui::components::announce(ui, photo_id().with("said"), at, text);
}

#[cfg(test)]
mod tests;
