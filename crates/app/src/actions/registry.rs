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

//! The actions: each one declared, the generated ones made, and their lookup by id.

use std::borrow::Cow;
use std::collections::HashMap;

use apertrust_engine::session::{Command, SelectionCommand};
use apertrust_tools::{ProcessingDefinition, ProcessingTool};
use apertrust_ui::components::{
    BrowserBarAction, BrowserPosition, SortKey, ThumbnailSize, ToolsPanelPosition,
};
use apertrust_ui::guides::{Guide, GuideFlip};
use apertrust_ui::{Background, Icon};
use eframe::egui::{Key, Modifiers, os::OperatingSystem};

use crate::help::Feedback;
use crate::rating::Rate;
use crate::zoom::{Direction, Scale, ZoomStep};

use super::shortcut::{bind, command, command_shift, plain};
use super::{
    ActionId, Binding, ClipWarning, Emit, Intent, JobItem, PLATFORMS, Placing, Platforms, Scope,
    SectionMove, Shortcut, State, StepItem, Trigger, View, conflict, intern, scopes,
};

/// An action, as the registry declares it.
pub struct Action {
    pub id: ActionId,
    /// Its name, a message id (`crates/ui/locales`), which the menus show.
    pub message: &'static str,
    /// Its default keys, the first one shown in tooltips.
    pub keys: Cow<'static, [Binding]>,
    pub scope: Scope,
    pub trigger: Trigger,
    /// Whether it can run in this state; one that can't is drawn disabled.
    pub available: fn(&State) -> bool,
    pub emits: Emit,
}

impl Action {
    /// Whether it is hidden ([`HIDDEN`]): run by its key alone, which cannot be changed.
    pub fn hidden(&self) -> bool {
        HIDDEN.contains(&self.id)
    }

    /// Whether it can run now. An action not built yet never can, nor a tool's own action
    /// its tool's rule does not allow now ([`State::tool_actions`]).
    pub fn can_run(&self, state: &State) -> bool {
        let allowed = match self.emits {
            Emit::Intent(Intent::ToolAction { tool, action }) => {
                tool_action_allowed(tool, action, state)
            }
            _ => true,
        };
        !matches!(self.emits, Emit::Later) && allowed && (self.available)(state)
    }

    /// Whether it can run where it is: it can run now, and its scope is active, so a view's
    /// action rests while a dialog is open, as its keys do. A menu item is enabled exactly
    /// then, and a choice runs only then.
    pub fn enabled(&self, state: &State) -> bool {
        self.can_run(state) && scopes(state).any(|scope| scope == self.scope)
    }

    /// For an action that turns something on or chooses one of a set, whether it is on or
    /// the one chosen in `state`, which its menu item shows by a check mark: Full Screen,
    /// and the Tools panel's tabs. None for a command.
    pub fn checked(&self, state: &State) -> Option<bool> {
        let intent = match &self.emits {
            Emit::Intent(intent) => intent,
            Emit::Command(_) | Emit::Later => return None,
        };
        match *intent {
            Intent::FullScreen
            | Intent::ToolbarLabels
            | Intent::TouchMode
            | Intent::ShowHiddenTools
            | Intent::Guides
            | Intent::Clipping(_)
            | Intent::ScopesClippingMarks => Some(state.checked.contains(self.id)),
            Intent::ShowAs(tool) => Some(
                show_as_tools()
                    .position(|shown| shown == tool)
                    .is_some_and(|at| state.shown_as_sliders & (1 << at) != 0),
            ),
            Intent::TemperatureScale(scale) => Some(state.temperature_scale == scale),
            Intent::Browser => Some(state.browser.shown),
            Intent::BrowserGrid => Some(state.grid),
            // A bottom sheet is always shown, hidden or not before.
            Intent::ToolsPanel => Some(state.panel_shown || state.sheet),
            // Zoom to Fit and Zoom to 100% alone, not their Shift forms.
            Intent::Zoom(_) if matches!(self.id, ActionId::ZOOM_FIT | ActionId::ZOOM_100) => {
                Some(state.checked.contains(self.id))
            }
            Intent::PanelTab(tab) => Some(state.panel_tab == tab && state.hidden_tab != Some(true)),
            Intent::HiddenTab => Some(state.hidden_tab == Some(true)),
            Intent::Workspace(_) => Some(state.workspace == self.id),
            Intent::BrowserBar(chosen) => Some(state.browser.holds(chosen)),
            Intent::ToolsPanelPosition(p) => Some(state.panel_position == p),
            Intent::Background(b) => Some(state.background == Some(b)),
            Intent::GuideType(guide) => Some(state.guide == guide),
            Intent::GuideFlip(flip) => Some(state.guide_flip == flip),
            Intent::Rate(rate) => state.rating.and_then(|r| rate.checked(r)),
            Intent::About
            | Intent::CheckForUpdates
            | Intent::Help(_)
            | Intent::Feedback(_)
            | Intent::Learn
            | Intent::GetSamples
            | Intent::Welcome
            | Intent::ShowLog
            | Intent::ShowJobs
            | Intent::Settings
            | Intent::CustomiseWorkspace
            | Intent::Open
            | Intent::OpenFolder
            | Intent::OpenRecent(_)
            | Intent::ClearRecent
            | Intent::Close
            | Intent::Import
            | Intent::Export
            | Intent::ExportAgain
            | Intent::Step { .. }
            | Intent::DiscardHistory
            | Intent::CompressHistory
            | Intent::CreateStyle
            | Intent::CopyEdit
            | Intent::ApplyEdit
            | Intent::View(_)
            | Intent::ExpandAllTools
            | Intent::CollapseAllTools
            | Intent::FindTool
            | Intent::ShowCollections
            | Intent::ScaleUp
            | Intent::ScaleDown
            | Intent::ScaleReset
            | Intent::NextRegion
            | Intent::PreviousRegion
            | Intent::Menu
            | Intent::ResetToolbar
            | Intent::CustomiseToolbar
            | Intent::ToolbarMoveLeft
            | Intent::ToolbarMoveRight
            | Intent::ToolbarRemove
            | Intent::ToolbarDone
            | Intent::CloseWindow
            | Intent::Quit
            | Intent::Restart
            | Intent::GuideLayout
            | Intent::Peek
            | Intent::PanHeld
            | Intent::Cursor(_)
            | Intent::Zoom(_)
            | Intent::Pan { .. }
            | Intent::ToolAction { .. }
            | Intent::Enable(_)
            | Intent::AutoAdjust(_)
            | Intent::AutoAdjustChecked
            | Intent::Section(_)
            | Intent::SectionHelp
            | Intent::HelpHere
            | Intent::HistoryStep(_)
            | Intent::Job(_) => None,
        }
    }
}

/// The interface's scale, egui's zoom factor: from half to three times the system's, in
/// tenths, as the settings schema has it.
pub const SCALES: std::ops::RangeInclusive<f32> = crate::settings::registry::SCALE.range();

/// The next scale up, or down when `up` is false.
pub fn step_scale(scale: f32, up: bool) -> f32 {
    let tenths = (scale * 10.0).round() + if up { 1.0 } else { -1.0 };
    (tenths / 10.0).clamp(*SCALES.start(), *SCALES.end())
}

/// Whether the photo's zoom can move: a photo open and live (decision 77).
fn zooms(state: &State) -> bool {
    state.photo && !state.waiting
}

/// One of the photo's zoom actions, in Photo.
const fn zoom(
    id: ActionId,
    message: &'static str,
    keys: &'static [Binding],
    trigger: Trigger,
    available: fn(&State) -> bool,
    emits: Emit,
) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(keys),
        scope: Scope::View(View::Edit),
        trigger,
        available,
        emits,
    }
}

/// Whether a zoomed photo's view can move: a photo live and zoomed past Fit.
fn pans(state: &State) -> bool {
    zooms(state) && state.zoomed
}

/// Alt with Shift: a pan action's whole view.
pub(super) const PAN_PAGE: Modifiers = Modifiers::ALT.plus(Modifiers::SHIFT);

/// One of the pan actions, in Photo, repeating while held.
const fn pan(
    id: ActionId,
    message: &'static str,
    keys: &'static [Binding],
    direction: Direction,
    page: bool,
) -> Action {
    zoom(
        id,
        message,
        keys,
        Trigger::Repeat,
        pans,
        Emit::Intent(Intent::Pan { direction, page }),
    )
}

fn always(_: &State) -> bool {
    true
}

fn never(_: &State) -> bool {
    false
}

/// Whether no modal dialog is open, for an action that opens a dialog.
/// Why the action `id` cannot run in `state`, as its menu item's tooltip says, where the
/// reason is one the person can act on: Open…, Open Folder…, Import… and Open Recent
/// without the person's files ([`files`]); Import… under a dialog or a sheet; Discard
/// History… where it would ask and the platform shows no alert; the Tools panel's positions
/// and the Browser's and the Tools panel's toggles where `--conf` sets them for this run,
/// [`SET_BY_CONF`], Grid's too where `--conf` hides the Browser, the Tools panel's while
/// it is a bottom sheet, and Reset Toolbar where it sets the workspace; Guides' types and
/// flips where `--conf` sets them, its flips too while the guide type is one darktable never
/// flips; the Temperature Scale's where `--conf` sets it; Toolbar Labels in Touch mode, which always shows the labels. The message's id, or
/// none.
pub fn why_unavailable(id: ActionId, state: &State) -> Option<&'static str> {
    if !files() && (READS_FILES.contains(&id) || ActionId::OPEN_RECENT.contains(&id)) {
        return Some(NO_FILES);
    }
    if id == ActionId::IMPORT && state.modal {
        return Some("action-import-modal");
    }
    if state.panel_position_given && ActionId::TOOLS_PANEL_POSITION.contains(&id) {
        return Some(SET_BY_CONF);
    }
    if state.browser_position_given && ActionId::BROWSER_POSITION.contains(&id) {
        return Some(SET_BY_CONF);
    }
    if state.browser_given && id == ActionId::BROWSER {
        return Some(SET_BY_CONF);
    }
    // Grid would show the Browser `--conf` hides.
    if state.browser_given && !state.browser.shown && id == ActionId::BROWSER_GRID {
        return Some(SET_BY_CONF);
    }
    if id == ActionId::TOOLS_PANEL {
        if state.panel_shown_given {
            return Some(SET_BY_CONF);
        }
        if state.sheet {
            return Some("action-tools-panel-sheet");
        }
    }
    // Nothing to open or to close in the tab shown (the fact says so alone).
    if id == ActionId::EXPAND_ALL_TOOLS && !state.can.contains(id) {
        return Some(ALL_OPEN);
    }
    if id == ActionId::COLLAPSE_ALL_TOOLS && !state.can.contains(id) {
        return Some(ALL_CLOSED);
    }
    if state.workspace_given && id == ActionId::RESET_TOOLBAR {
        return Some(SET_BY_CONF);
    }
    if state.guide_type_given && ActionId::GUIDE_TYPES.contains(&id) {
        return Some(SET_BY_CONF);
    }
    if state.temperature_scale_given && chooses_temperature_scale(id) {
        return Some(SET_BY_CONF);
    }
    if ActionId::GUIDE_FLIPS.contains(&id) {
        if state.guide_flip_given {
            return Some(SET_BY_CONF);
        }
        if !state.guide.flips() {
            return Some("guides-flip-unavailable");
        }
    }
    if id == ActionId::TOOLBAR_LABELS && state.mode.names_always_shown() {
        return Some("setting-toolbar-labels-touch");
    }
    if HELP.contains(&id) && !helps(state) {
        return Some(crate::help::NO_ALERT);
    }
    if let Some(why) = state.samples_why.filter(|_| id == ActionId::SAMPLE_PHOTOS) {
        return Some(why);
    }
    if let Some(why) = state
        .auto_adjust_why
        .filter(|_| id == ActionId::AUTO_ADJUST)
    {
        return Some(why);
    }
    if let Some(why) = state
        .compress_why
        .filter(|_| id == ActionId::COMPRESS_HISTORY)
    {
        return Some(why);
    }
    if id == ActionId::STEP_COMPRESS && compress_step_asks_blind(state) {
        return Some("history-step-compress-no-alert");
    }
    state
        .discard_why
        .filter(|_| id == ActionId::DISCARD_HISTORY)
}

/// Whether a History step's Compress up to Here would ask, steps following its step, where the
/// platform shows no alert, so it rests, saying why.
fn compress_step_asks_blind(state: &State) -> bool {
    state.no_alert && state.step.is_some_and(|step| step.truncate)
}

/// Whether Help can run where it is (decision 97): where the platform asks before it
/// opens the Apertrust Guide, or where it would not ask, as the shell's fact for
/// [`ActionId::GUIDE`] says (`help::runs`). Every place offering Help, an action or
/// an item, is enabled by it, else drawn disabled saying why ([`crate::help::NO_ALERT`]).
pub fn helps(state: &State) -> bool {
    state.can.contains(ActionId::GUIDE)
}

/// Whether Help in a menu can run: where Help can ([`helps`]) and no modal dialog is
/// open, as the menus rest under one. The menu's place, or its tool, is the menu's own.
pub fn help_runs(state: &State) -> bool {
    helps(state) && no_modal_dialog(state)
}

/// The actions that open the Apertrust Guide, which rest where Help cannot run
/// ([`helps`]).
const HELP: [ActionId; 6] = [
    ActionId::GUIDE,
    ActionId::REPORT_BUG,
    ActionId::SUGGEST_IDEA,
    ActionId::HELP,
    ActionId::SECTION_HELP,
    ActionId::LEARN,
];

/// Whether Open… and Open Folder… can run: where the person's files can be read
/// ([`files`]) and no modal dialog is open.
fn chooses(state: &State) -> bool {
    files() && no_modal_dialog(state)
}

/// Whether the app may read the person's files: everywhere but on Android until All files
/// access is allowed (decision 122; `platform::files_allowed`). Without it the actions that
/// open files rest, Open Recent's among them ([`READS_FILES`]), saying so ([`NO_FILES`]).
pub fn files() -> bool {
    crate::platform::files_allowed()
}

/// Asks for the person's files ([`files`]): Android's screen for All files access; nothing
/// elsewhere, where they can always be read (`platform::ask_files`).
pub fn ask_files() {
    crate::platform::ask_files();
}

/// The actions that open the person's files, beside Open Recent's, which rest without
/// them ([`files`]).
const READS_FILES: [ActionId; 4] = [
    ActionId::OPEN,
    ActionId::OPEN_FOLDER,
    ActionId::IMPORT,
    ActionId::SAMPLE_PHOTOS,
];

/// The message that says All files access is needed first, where it is not allowed
/// ([`files`]).
pub const NO_FILES: &str = "action-files-needed";

/// The message that says `--conf` sets a setting for this run, as a Settings row says it,
/// which names the flag (`utility::overridden`).
pub const SET_BY_CONF: &str = "settings-overridden";

/// What Expand All Tools and Collapse All Tools say where the tab has nothing to do.
pub const ALL_OPEN: &str = "tab-expand-all-none";
pub const ALL_CLOSED: &str = "tab-collapse-all-none";

/// What the action `id`'s item says in its tip in a tool's ⋯ (decision 93) and a History
/// step's menu (decision 91), as the pull-down's items do: why it cannot run where
/// something says ([`why_unavailable`]), else what it does, for History's items, or that
/// it comes later, for Copy Settings and Paste Settings. The message's id, or none.
pub fn options_tip(id: ActionId, state: &State) -> Option<&'static str> {
    why_unavailable(id, state).or(match id {
        ActionId::COMPRESS_HISTORY => Some("history-compress-tip"),
        ActionId::TRUNCATE_HISTORY => Some("history-truncate-tip"),
        ActionId::CREATE_STYLE => Some("history-options-style-tip"),
        ActionId::SCOPES_CLIPPING_MARKS => Some("scopes-clipping-marks-tip"),
        ActionId::SECTION_COPY_SETTINGS | ActionId::SECTION_PASTE_SETTINGS => {
            Some("section-options-later")
        }
        ActionId::STEP_GO_TO => Some("history-step-go-to-tip"),
        ActionId::STEP_SHOW_TOOL => Some("history-step-show-tool-tip"),
        ActionId::STEP_COMPRESS => Some("history-step-compress-tip"),
        ActionId::STEP_TRUNCATE => Some("history-step-truncate-tip"),
        ActionId::DISCARD_HISTORY if state.unreadable => Some("history-discard-tip-unreadable"),
        ActionId::DISCARD_HISTORY => Some("history-discard-tip"),
        _ => None,
    })
}

fn no_modal_dialog(state: &State) -> bool {
    !state.modal
}

/// Whether the main window is the one the keys and the menus act on, for an action that
/// acts on it or its photo: not while a dialog's own window has the focus.
fn on_main_window(state: &State) -> bool {
    !state.dialog_window
}

/// Whether the rating's actions can run: a photo is open that takes a rating, not for
/// viewing only unless several are selected (`Mirror::rateable`), or none is open and the
/// folder's photos are selected (`selection::rateable`), on the main window, with no modal
/// dialog over it (decision 110).
fn rateable(state: &State) -> bool {
    state.rating.is_some() && on_main_window(state) && !state.modal
}

/// A rating's action, `rate`, of scope App, on its default `keys` (decision 110).
const fn rate(id: ActionId, message: &'static str, keys: &'static [Binding], rate: Rate) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(keys),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: rateable,
        emits: Emit::Intent(Intent::Rate(rate)),
    }
}

/// The actions run by their keys alone, for the project's own work: in no menu, Toolbar
/// list, Find Tool… or Learn's panel, left out of Settings › Shortcuts, their keys fixed
/// ([`Keymap::load`](super::Keymap::load) refuses any settings give them).
const HIDDEN: [ActionId; 1] = [ActionId::GUIDE_LAYOUT];

/// Whether the Guide's screenshot layout can be set: on the main window, with no modal
/// dialog over it, where the window can be sized (`platform::SIZES_WINDOW`), so never on
/// Android.
fn lays_out_for_guide(state: &State) -> bool {
    crate::platform::SIZES_WINDOW && browser_anywhere(state)
}

/// Whether the browser bar's menus can be used: the Browser shows photos, on the main
/// window, with no modal dialog over it.
fn browser_shown(state: &State) -> bool {
    state.shown && on_main_window(state) && !state.modal
}

/// Whether the Browser can be moved: on the main window, with no modal dialog over it,
/// whether it shows photos or not, as its options menu opens in every state.
fn browser_anywhere(state: &State) -> bool {
    on_main_window(state) && !state.modal
}

/// Whether the Browser can be moved to another place: wherever it can be moved at all,
/// unless `--conf` sets where it is for this run.
fn browser_movable(state: &State) -> bool {
    !state.browser_position_given && browser_anywhere(state)
}

/// The browser bar's choice `chosen` as an action, which can run where `available` says: no
/// keys by default, its words the action's own message, `action-<id>`.
const fn browser_bar(
    id: ActionId,
    message: &'static str,
    chosen: BrowserBarAction,
    available: fn(&State) -> bool,
) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available,
        emits: Emit::Intent(Intent::BrowserBar(chosen)),
    }
}

/// Whether the Browser can be hidden or shown: as it can be moved, unless `--conf` sets
/// whether it is shown for this run.
fn browser_toggles(state: &State) -> bool {
    !state.browser_given && browser_anywhere(state)
}

/// Whether Grid can be turned on or off: as the Browser can be moved, unless `--conf`
/// hides the Browser for this run, which Grid would show (`docs/gui.md`, Grid).
fn grid_toggles(state: &State) -> bool {
    !(state.browser_given && !state.browser.shown) && browser_anywhere(state)
}

/// What the Toolbar's Browser, Grid or Tools says it does, in its tooltip, the message's
/// id; none for another action: Hide the Browser while it is shown and Show the Browser
/// while it is hidden (decision 37), Grid's likewise (`docs/gui.md`, Grid), the Tools
/// panel's likewise (`docs/gui.md`, Hiding the Tools panel), but nothing while it is a
/// bottom sheet, which no press hides or shows; why it cannot run is its `why`
/// ([`why_unavailable`]).
pub fn panel_tip(id: ActionId, state: &State) -> Option<&'static str> {
    Some(match id {
        ActionId::BROWSER if state.browser.shown => "action-browser-hide",
        ActionId::BROWSER => "action-browser-show",
        ActionId::BROWSER_GRID if state.grid => "action-browser-grid-off",
        ActionId::BROWSER_GRID => "action-browser-grid-on",
        ActionId::TOOLS_PANEL if state.sheet => return None,
        ActionId::TOOLS_PANEL if state.panel_shown => "action-tools-panel-hide",
        ActionId::TOOLS_PANEL => "action-tools-panel-show",
        _ => return None,
    })
}

/// The Toolbar's Browser's icon, which shows where Browser Position puts the Browser.
pub fn browser_icon(position: BrowserPosition) -> Icon {
    match position {
        BrowserPosition::Left => Icon::BrowserLeft,
        BrowserPosition::Right => Icon::BrowserRight,
        BrowserPosition::Bottom => Icon::BrowserBottom,
    }
}

/// The Toolbar's Grid's icon, which shows the side Tools Panel Position puts the panel at,
/// the grid beside it.
pub fn grid_icon(position: ToolsPanelPosition) -> Icon {
    match position {
        ToolsPanelPosition::Right => Icon::BrowserGrid,
        ToolsPanelPosition::Left => Icon::BrowserGridLeft,
    }
}

/// Whether the Tools panel can be hidden or shown: as the Browser can be moved, unless
/// `--conf` sets whether it is shown for this run, or it is a bottom sheet, always shown.
fn tools_panel_toggles(state: &State) -> bool {
    !state.panel_shown_given && !state.sheet && browser_anywhere(state)
}

/// The Toolbar's Tools' icon, which shows the side Tools Panel Position puts the panel at.
pub fn tools_panel_icon(position: ToolsPanelPosition) -> Icon {
    match position {
        ToolsPanelPosition::Right => Icon::ToolsPanelRight,
        ToolsPanelPosition::Left => Icon::ToolsPanelLeft,
    }
}

/// Whether the Tools panel can be moved: as the Browser can, unless `--conf` sets where it
/// is for this run.
fn tools_panel_movable(state: &State) -> bool {
    !state.panel_position_given && browser_anywhere(state)
}

/// The Tools panel's place `chosen` as an action, no keys by default, its words
/// `action-<id>`.
const fn tools_panel_position(
    id: ActionId,
    message: &'static str,
    chosen: ToolsPanelPosition,
) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tools_panel_movable,
        emits: Emit::Intent(Intent::ToolsPanelPosition(chosen)),
    }
}

/// The background `chosen` as an action: no keys by default, on the main window with no
/// modal dialog over it, in every state, as the Viewer's menu opens with no photo.
const fn background(id: ActionId, message: &'static str, chosen: Background) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: browser_anywhere,
        emits: Emit::Intent(Intent::Background(chosen)),
    }
}

/// Whether the guides can be turned on, or their type changed: a photo open and live, as
/// the photo's zoom (decision 77).
fn guided(state: &State) -> bool {
    zooms(state)
}

/// One of the photo's clipping overlays' actions, `which` of them turned on or off, in the
/// view: available while a photo is live, as the overlays are drawn only over the live
/// frame (decision 77), whether the Scopes section is shown or not.
const fn clipping(
    id: ActionId,
    message: &'static str,
    keys: &'static [Binding],
    which: ClipWarning,
) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(keys),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: zooms,
        emits: Emit::Intent(Intent::Clipping(which)),
    }
}

/// Whether the guides' type can change: as [`guided`], unless `--conf` sets it for this run.
fn guide_types_change(state: &State) -> bool {
    guided(state) && !state.guide_type_given
}

/// Whether the guides' flip can change: as [`guided`], the type in use takes a flip, unless
/// `--conf` sets the flip for this run.
fn flipped(state: &State) -> bool {
    guided(state) && state.guide.flips() && !state.guide_flip_given
}

/// The guide type `chosen` as an action of the view: no keys by default, its words
/// `action-guides-<id>`.
const fn guide_type(id: ActionId, message: &'static str, chosen: Guide) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: guide_types_change,
        emits: Emit::Intent(Intent::GuideType(chosen)),
    }
}

/// The guides' flip `chosen` as an action of the view: no keys by default, its words
/// `action-guides-flip-<id>`.
const fn guide_flip(id: ActionId, message: &'static str, chosen: GuideFlip) -> Action {
    Action {
        id,
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: flipped,
        emits: Emit::Intent(Intent::GuideFlip(chosen)),
    }
}

/// Whether Open Recent's `I`th entry, newest first, can be opened: it is there and not
/// found missing, the person's files can be read and no modal dialog is open, as for
/// Open Folder….
fn recent_enabled<const I: usize>(state: &State) -> bool {
    files() && no_modal_dialog(state) && state.recents.get(I).copied().flatten() == Some(true)
}

/// Open Recent's entry at place `I`, newest first: no keys by default, its words for the
/// keyboard map its own message, the menu showing the folder's name.
const fn open_recent<const I: usize>(message: &'static str) -> Action {
    Action {
        id: ActionId::OPEN_RECENT[I],
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: recent_enabled::<I>,
        emits: Emit::Intent(Intent::OpenRecent(I)),
    }
}

/// Whether the Tools panel has an `I`th tab, by position, that can be chosen, the main
/// window the one acted on.
fn tab_enabled<const I: usize>(state: &State) -> bool {
    panel_available(state) && state.tabs.get(I).copied().unwrap_or(false)
}

/// Whether what acts on the Tools panel can run: on the main window, but not while the
/// Toolbar's customise mode dims it (decision 92).
fn panel_available(state: &State) -> bool {
    on_main_window(state) && !state.customising
}

/// Whether a layout action can run on the section it acts on, `can` saying what it needs
/// of where that is: on the main window, with no modal dialog over it.
fn section_can(state: &State, can: impl Fn(&Placing) -> bool) -> bool {
    on_main_window(state) && no_modal_dialog(state) && state.section.as_ref().is_some_and(can)
}

/// Whether an action on the Viewer can run: it has the focus, on the main window, with no
/// modal dialog over it.
fn viewer_can(state: &State) -> bool {
    on_main_window(state) && no_modal_dialog(state) && state.viewer
}

/// Whether the section can move to the tab shown at position `I`.
fn to_tab_enabled<const I: usize>(state: &State) -> bool {
    section_can(state, |s| s.tabs[I])
}

/// A layout action moving its section to the tab shown at position `I`, Move Tool to Tab
/// `I + 1` in the keymap: no keys by default.
const fn to_tab<const I: usize>(message: &'static str) -> Action {
    Action {
        id: ActionId::SECTION_MOVE_TO_TAB[I],
        message,
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: to_tab_enabled::<I>,
        emits: Emit::Intent(Intent::Section(SectionMove::ToTab(I))),
    }
}

/// Every action, in the order a keyboard map lists them (`docs/gui.md`, The default
/// keyboard map). Slider keys are not here: they are the slider's own (`SliderRow`).
pub static ACTIONS: &[Action] = &[
    // About Apertrust, in the app menu on the Mac and in Help on Windows and Linux.
    Action {
        id: ActionId::ABOUT,
        message: "action-about",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: no_modal_dialog,
        emits: Emit::Intent(Intent::About),
    },
    // Check for Updates…, in the app menu after About on the Mac and in Help before it on
    // Windows and Linux; not in a snap, which its store updates (`package::offers_update_check`).
    Action {
        id: ActionId::CHECK_FOR_UPDATES,
        message: "action-check-for-updates",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: no_modal_dialog,
        emits: Emit::Intent(Intent::CheckForUpdates),
    },
    // Help › Apertrust Guide: the Guide's start page, asked first over the main window
    // unless its address was agreed to, so it rests under a modal dialog as About does,
    // and where the platform shows no alert unless it would not ask (`help::runs`).
    Action {
        id: ActionId::GUIDE,
        message: "action-guide",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: help_runs,
        emits: Emit::Intent(Intent::Help(None)),
    },
    // Help › Report a Bug… and Suggest an Idea…: the repository's forms, asked first as the
    // Guide is and resting where it does (`help_runs`).
    Action {
        id: ActionId::REPORT_BUG,
        message: "action-report-bug",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: help_runs,
        emits: Emit::Intent(Intent::Feedback(Feedback::Bug)),
    },
    Action {
        id: ActionId::SUGGEST_IDEA,
        message: "action-suggest-idea",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: help_runs,
        emits: Emit::Intent(Intent::Feedback(Feedback::Idea)),
    },
    // The Toolbar's Learn, with no default key: its panel of the Guide's main places,
    // opened or closed, each link Help's, so it rests where Help does (`help_runs`).
    Action {
        id: ActionId::LEARN,
        message: "action-learn",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: help_runs,
        emits: Emit::Intent(Intent::Learn),
    },
    // Help › Get Sample Photos…: asked first over the main window unless the folder is
    // there, so it rests under a modal dialog as the Guide does, and where the person's
    // files cannot be read or the platform shows no alert, as the shell's fact says
    // (`platform::dialog_host::shows_alerts`).
    Action {
        id: ActionId::SAMPLE_PHOTOS,
        message: "action-get-sample-photos",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| chooses(s) && s.can.contains(ActionId::SAMPLE_PHOTOS),
        emits: Emit::Intent(Intent::GetSamples),
    },
    // Help › Welcome…: what is open closed and the assistant shown, so it rests only under a
    // modal dialog, as Close does, and works from the start window, whose menu bar is the
    // Mac's.
    Action {
        id: ActionId::WELCOME,
        message: "action-welcome",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: no_modal_dialog,
        emits: Emit::Intent(Intent::Welcome),
    },
    // Help for what has the focus, with no default key: a tool's header its tool's page, the
    // Viewer its own.
    // In a place's menu, the browser bar's options, the Tools panel's ⋮ and the toolbar
    // menu, the place's, run there by that menu (`Shell::place_help`), its item enabled
    // wherever Help can run ([`help_runs`]).
    Action {
        id: ActionId::HELP,
        message: "action-help",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| helps(s) && (section_can(s, |_| true) || viewer_can(s)),
        emits: Emit::Intent(Intent::HelpHere),
    },
    // Help › Show Log, logging on or off: off, the window says where to turn it on. Never
    // disabled: the log window opens beside any dialog, and in Touch mode inside the main
    // window over it, or over a task there, the card on top taking the keys.
    Action {
        id: ActionId::SHOW_LOG,
        message: "action-show-log",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: always,
        emits: Emit::Intent(Intent::ShowLog),
    },
    // View › Jobs, finished rows too: never disabled, as the jobs window opens beside any
    // dialog.
    Action {
        id: ActionId::SHOW_JOBS,
        message: "action-show-jobs",
        keys: Cow::Borrowed(&[command_shift(Key::J)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: always,
        emits: Emit::Intent(Intent::ShowJobs),
    },
    // A job's row's menu (decision 91), with no key: each acts on the job whose menu chose
    // it, and none can run elsewhere. The jobs window is modeless beside any dialog, so they
    // ask nothing of the main window.
    Action {
        id: ActionId::JOB_CANCEL,
        message: "jobs-cancel",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.job.is_some_and(|job| job.cancel),
        emits: Emit::Intent(Intent::Job(JobItem::Cancel)),
    },
    // Named as the platform's file manager is, as the row's own button: Show in Finder on
    // the Mac.
    Action {
        id: ActionId::JOB_SHOW_IN_FOLDER,
        message: crate::reveal::FILE_MANAGER.show_message(),
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.job.is_some_and(|job| job.show),
        emits: Emit::Intent(Intent::Job(JobItem::ShowInFolder)),
    },
    Action {
        id: ActionId::JOB_COPY_ERROR,
        message: "jobs-copy-error",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.job.is_some_and(|job| job.copy),
        emits: Emit::Intent(Intent::Job(JobItem::CopyError)),
    },
    Action {
        id: ActionId::SETTINGS,
        message: "action-settings",
        keys: Cow::Borrowed(&[command(Key::Comma)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: no_modal_dialog,
        emits: Emit::Intent(Intent::Settings),
    },
    // Enabled while `--conf` sets `workspace`: that stops switching, never editing.
    Action {
        id: ActionId::CUSTOMISE_WORKSPACE,
        message: "menu-customise-workspace",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |state| on_main_window(state) && no_modal_dialog(state),
        emits: Emit::Intent(Intent::CustomiseWorkspace),
    },
    // Raws, opening their folder with the first active (`docs/gui.md`, The menu bar, File).
    Action {
        id: ActionId::OPEN,
        message: "action-open",
        keys: Cow::Borrowed(&[command(Key::O)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: chooses,
        emits: Emit::Intent(Intent::Open),
    },
    // Folder mode: the folder's photos fill the Browser.
    Action {
        id: ActionId::OPEN_FOLDER,
        message: "action-open-folder",
        keys: Cow::Borrowed(&[command_shift(Key::O)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: chooses,
        emits: Emit::Intent(Intent::OpenFolder),
    },
    // File › Open Recent, the recents newest first, then Clear Menu, with nothing to
    // clear disabled (`docs/gui.md`, File).
    open_recent::<0>("action-open-recent-1"),
    open_recent::<1>("action-open-recent-2"),
    open_recent::<2>("action-open-recent-3"),
    open_recent::<3>("action-open-recent-4"),
    open_recent::<4>("action-open-recent-5"),
    open_recent::<5>("action-open-recent-6"),
    open_recent::<6>("action-open-recent-7"),
    open_recent::<7>("action-open-recent-8"),
    open_recent::<8>("action-open-recent-9"),
    open_recent::<9>("action-open-recent-10"),
    Action {
        id: ActionId::CLEAR_RECENT,
        message: "action-clear-recent",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| no_modal_dialog(s) && s.recents[0].is_some(),
        emits: Emit::Intent(Intent::ClearRecent),
    },
    Action {
        id: ActionId::IMPORT,
        message: "action-import",
        keys: Cow::Borrowed(&[command(Key::I)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        // Never over a dialog, Import's own window included (decisions 86 and 113), nor
        // without the person's files.
        available: |s| files() && no_modal_dialog(s),
        emits: Emit::Intent(Intent::Import),
    },
    Action {
        id: ActionId::EXPORT,
        message: "action-export",
        keys: Cow::Borrowed(&[command(Key::E)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| (s.photo || s.exportable) && no_modal_dialog(s),
        emits: Emit::Intent(Intent::Export),
    },
    // darktable's Ctrl+E, on Ctrl+Shift+E (Cmd+Shift+E), Ctrl+E revealing the tool (decision 90).
    Action {
        id: ActionId::EXPORT_AGAIN,
        message: "action-export-again",
        keys: Cow::Borrowed(&[command_shift(Key::E)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.exportable && no_modal_dialog(s),
        emits: Emit::Intent(Intent::ExportAgain),
    },
    // No key by default, as darktable's discard history has none: its button is registered
    // with no key (`src/libs/copy_history.c:328-330`), and the history module's reset asks
    // first, by default (`ask_before_discard`, `src/libs/history.c:1335-1354`), since it
    // throws the whole edit away at once. Undo takes it back, and a person may give it a
    // key.
    Action {
        id: ActionId::RESET,
        message: "action-reset",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.photo && s.can.contains(ActionId::RESET) && !s.view_only && on_main_window(s)
        },
        emits: Emit::Command(Command::Reset),
    },
    // No key by default either, as darktable's discard history has none. It asks first
    // (`ask_before_discard`), an alert, so it rests under a modal dialog as the actions that
    // open one do.
    Action {
        id: ActionId::DISCARD_HISTORY,
        message: "action-discard-history",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.photo
                && s.can.contains(ActionId::DISCARD_HISTORY)
                && on_main_window(s)
                && no_modal_dialog(s)
        },
        emits: Emit::Intent(Intent::DiscardHistory),
    },
    // darktable's compress history stack and its Ctrl-click, which truncates
    // (`src/libs/history.c:1239-1250`): History's ⋯ items, with no key, as darktable's
    // button has none. They rewrite the log, so they rest as Undo does. Compress asks first
    // where the History end is not at the last step, an alert, as Discard History does.
    Action {
        id: ActionId::COMPRESS_HISTORY,
        message: "history-options-compress",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::COMPRESS_HISTORY) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::CompressHistory),
    },
    Action {
        id: ActionId::TRUNCATE_HISTORY,
        message: "history-options-truncate",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::TRUNCATE_HISTORY) && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Truncate { after: None }),
    },
    // A History step's menu (decision 91), with no key: each acts on the step whose menu
    // chose it, and none can run elsewhere. Go to Step and the rewrites take edits, as a
    // click on a step and History's ⋯ items do; Show Tool opens a tool whatever the photo,
    // as Shift-click on the step does.
    Action {
        id: ActionId::STEP_GO_TO,
        message: "history-step-go-to",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.editable && s.step.is_some_and(|step| !step.end) && on_main_window(s) && !s.modal
        },
        emits: Emit::Intent(Intent::HistoryStep(StepItem::GoTo)),
    },
    Action {
        id: ActionId::STEP_SHOW_TOOL,
        message: "history-step-show-tool",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.step.is_some_and(|step| step.tool) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::HistoryStep(StepItem::ShowTool)),
    },
    Action {
        id: ActionId::STEP_COMPRESS,
        message: "history-step-compress",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.can.contains(ActionId::STEP_COMPRESS)
                && s.step.is_some()
                && !compress_step_asks_blind(s)
                && on_main_window(s)
                && !s.modal
        },
        emits: Emit::Intent(Intent::HistoryStep(StepItem::Compress)),
    },
    Action {
        id: ActionId::STEP_TRUNCATE,
        message: "history-step-truncate",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.editable && s.step.is_some_and(|step| step.truncate) && on_main_window(s) && !s.modal
        },
        emits: Emit::Intent(Intent::HistoryStep(StepItem::Truncate)),
    },
    // History's ⋯ item and Edit › Save Edit as Style… (decision 106), with no key, as
    // darktable's create style has none: the one dialog, which rests under another.
    Action {
        id: ActionId::CREATE_STYLE,
        message: "history-options-style",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.can.contains(ActionId::CREATE_STYLE) && on_main_window(s) && no_modal_dialog(s)
        },
        emits: Emit::Intent(Intent::CreateStyle),
    },
    Action {
        id: ActionId::SAVE_STYLE,
        message: "action-save-style",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.can.contains(ActionId::SAVE_STYLE) && on_main_window(s) && no_modal_dialog(s)
        },
        emits: Emit::Intent(Intent::CreateStyle),
    },
    // darktable's Ctrl+Z and Ctrl+Y (`src/views/darkroom.c:3425-3428`), with the
    // platforms' Shift for Redo: Redo shows Ctrl+Y first on Windows, Ctrl+Shift+Z first on
    // Linux and Shift+Cmd+Z alone on the Mac (`docs/gui.md`, The menu bar). A text field
    // with the focus keeps these keys for its own undo ([`Focus::keeps`]); run from a menu
    // there, the Mac's by its key equivalent too, they are handed to it ([`field_keys`]).
    Action {
        id: ActionId::UNDO,
        message: "action-undo",
        keys: Cow::Borrowed(&[command(Key::Z)]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| (s.can.contains(ActionId::UNDO) || s.text) && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Undo),
    },
    Action {
        id: ActionId::REDO,
        message: "action-redo",
        keys: Cow::Borrowed(&[
            command(Key::Y).only(Platforms::Windows),
            command_shift(Key::Z),
            command(Key::Y).only(Platforms::Linux),
        ]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| (s.can.contains(ActionId::REDO) || s.text) && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Redo),
    },
    // darktable's Ctrl+A and Ctrl+Shift+A (`src/libs/select.c:142-147`). Select All is an editing
    // item, as Undo is: a text field with the focus keeps Ctrl+A, and run from a menu there
    // it hands the field its own ([`field_keys`]). Select None leaves no active photo, so
    // with the active photo alone selected it would only close it, and rests.
    Action {
        id: ActionId::SELECT_ALL,
        message: "action-select-all",
        keys: Cow::Borrowed(&[command(Key::A)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| (s.select.all || s.text) && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Selection(SelectionCommand::All)),
    },
    Action {
        id: ActionId::SELECT_NONE,
        message: "action-select-none",
        keys: Cow::Borrowed(&[command_shift(Key::A)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.select.none && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Selection(SelectionCommand::Clear)),
    },
    // Ctrl+Shift+I, since darktable's Ctrl+I (`src/libs/select.c:150-151`) is Import's here
    // (`docs/gui.md`, File), as is its copy & import's Ctrl+Shift+I.
    Action {
        id: ActionId::INVERT_SELECTION,
        message: "action-invert-selection",
        keys: Cow::Borrowed(&[command_shift(Key::I)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.select.invert && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Selection(SelectionCommand::Invert)),
    },
    // No key, as darktable's select untouched has none (`src/libs/select.c:158-159`).
    Action {
        id: ActionId::SELECT_UNEDITED,
        message: "action-select-unedited",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.select.unedited && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Selection(SelectionCommand::Unedited)),
    },
    // Ctrl+Shift+D (decision 90), darktable's duplicate virgin's key there: the selection
    // as it was before its last change, while the session keeps one.
    Action {
        id: ActionId::PREVIOUS_SELECTION,
        message: "action-previous-selection",
        keys: Cow::Borrowed(&[command_shift(Key::D)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.select.previous && on_main_window(s) && !s.modal,
        emits: Emit::Command(Command::Selection(SelectionCommand::Previous)),
    },
    // Copy Edit and Apply Edit (decisions 106 and 109): darktable's copy and paste on
    // Ctrl+C and Ctrl+V, with Shift here, so Ctrl+C never has two meanings
    // (`docs/gui.md`, The menu bar). They open no dialog, and rest under one as Undo does.
    Action {
        id: ActionId::COPY_EDIT,
        message: "action-copy-edit",
        keys: Cow::Borrowed(&[command_shift(Key::C)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::COPY_EDIT) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::CopyEdit),
    },
    Action {
        id: ActionId::APPLY_EDIT,
        message: "action-apply-edit",
        keys: Cow::Borrowed(&[command_shift(Key::V)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::APPLY_EDIT) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::ApplyEdit),
    },
    Action {
        id: ActionId::COPY_APPLY_PARTS,
        message: "action-copy-apply-parts",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: never,
        emits: Emit::Later,
    },
    Action {
        id: ActionId::EDIT_VIEW,
        message: "action-view-edit",
        keys: Cow::Borrowed(&[plain(Key::E)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.view != View::Edit,
        emits: Emit::Intent(Intent::View(View::Edit)),
    },
    Action {
        id: ActionId::SHOW_COLLECTIONS,
        message: "action-show-collections",
        keys: Cow::Borrowed(&[plain(Key::L)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: panel_available,
        emits: Emit::Intent(Intent::ShowCollections),
    },
    Action {
        id: ActionId::PANEL_TABS[0],
        message: "action-panel-tab-1",
        keys: Cow::Borrowed(&[command(Key::Num1)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<0>,
        emits: Emit::Intent(Intent::PanelTab(0)),
    },
    Action {
        id: ActionId::PANEL_TABS[1],
        message: "action-panel-tab-2",
        keys: Cow::Borrowed(&[command(Key::Num2)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<1>,
        emits: Emit::Intent(Intent::PanelTab(1)),
    },
    Action {
        id: ActionId::PANEL_TABS[2],
        message: "action-panel-tab-3",
        keys: Cow::Borrowed(&[command(Key::Num3)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<2>,
        emits: Emit::Intent(Intent::PanelTab(2)),
    },
    Action {
        id: ActionId::PANEL_TABS[3],
        message: "action-panel-tab-4",
        keys: Cow::Borrowed(&[command(Key::Num4)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<3>,
        emits: Emit::Intent(Intent::PanelTab(3)),
    },
    Action {
        id: ActionId::PANEL_TABS[4],
        message: "action-panel-tab-5",
        keys: Cow::Borrowed(&[command(Key::Num5)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<4>,
        emits: Emit::Intent(Intent::PanelTab(4)),
    },
    // No default key for the sixth and seventh: Ctrl+6 is Ctrl+− on French AZERTY
    // keyboards, which would zoom out (`docs/gui.md`, The Tools panel). The settings file's
    // `keys` table can give each one.
    Action {
        id: ActionId::PANEL_TABS[5],
        message: "action-panel-tab-6",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<5>,
        emits: Emit::Intent(Intent::PanelTab(5)),
    },
    Action {
        id: ActionId::PANEL_TABS[6],
        message: "action-panel-tab-7",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<6>,
        emits: Emit::Intent(Intent::PanelTab(6)),
    },
    // The eighth to the twelfth, for a workspace of more tabs than the Complete's seven,
    // none with a default key.
    Action {
        id: ActionId::PANEL_TABS[7],
        message: "action-panel-tab-8",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<7>,
        emits: Emit::Intent(Intent::PanelTab(7)),
    },
    Action {
        id: ActionId::PANEL_TABS[8],
        message: "action-panel-tab-9",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<8>,
        emits: Emit::Intent(Intent::PanelTab(8)),
    },
    Action {
        id: ActionId::PANEL_TABS[9],
        message: "action-panel-tab-10",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<9>,
        emits: Emit::Intent(Intent::PanelTab(9)),
    },
    Action {
        id: ActionId::PANEL_TABS[10],
        message: "action-panel-tab-11",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<10>,
        emits: Emit::Intent(Intent::PanelTab(10)),
    },
    Action {
        id: ActionId::PANEL_TABS[11],
        message: "action-panel-tab-12",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tab_enabled::<11>,
        emits: Emit::Intent(Intent::PanelTab(11)),
    },
    // The Hidden tab, after the twelve, while it shows (decision 96).
    Action {
        id: ActionId::PANEL_TAB_HIDDEN,
        message: "action-panel-tab-hidden",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| panel_available(s) && s.hidden_tab.is_some(),
        emits: Emit::Intent(Intent::HiddenTab),
    },
    // The Tools panel's ⋮ (decision 96); the tab bar's menu joins it. Ctrl+Shift+F is Find
    // Tool…'s, from a text field too, Ctrl+F being kept for Search Photos….
    Action {
        id: ActionId::FIND_TOOL,
        message: "action-find-tool",
        keys: Cow::Borrowed(&[command_shift(Key::F)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: panel_available,
        emits: Emit::Intent(Intent::FindTool),
    },
    Action {
        id: ActionId::SHOW_HIDDEN_TOOLS,
        message: "action-tools-panel-show-hidden",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| panel_available(s) && s.can.contains(ActionId::SHOW_HIDDEN_TOOLS),
        emits: Emit::Intent(Intent::ShowHiddenTools),
    },
    // The tab bar's menu's and ⋮'s Expand All Tools and Collapse All Tools (decision 96),
    // each disabled where the tab shown has nothing to do, with no default key.
    Action {
        id: ActionId::EXPAND_ALL_TOOLS,
        message: "action-expand-all-tools",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| panel_available(s) && s.can.contains(ActionId::EXPAND_ALL_TOOLS),
        emits: Emit::Intent(Intent::ExpandAllTools),
    },
    Action {
        id: ActionId::COLLAPSE_ALL_TOOLS,
        message: "action-collapse-all-tools",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| panel_available(s) && s.can.contains(ActionId::COLLAPSE_ALL_TOOLS),
        emits: Emit::Intent(Intent::CollapseAllTools),
    },
    // A section's layout (decisions 83 and 96), on the section whose header has the focus,
    // none with a default key: Alt+↑ and Alt+↓ are the header's own.
    Action {
        id: ActionId::SECTION_PIN,
        message: "action-section-pin",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| section_can(s, |s| !s.hidden),
        emits: Emit::Intent(Intent::Section(SectionMove::Pin)),
    },
    Action {
        id: ActionId::SECTION_MOVE_UP,
        message: "action-section-move-up",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| section_can(s, |s| !s.hidden && s.up),
        emits: Emit::Intent(Intent::Section(SectionMove::Up)),
    },
    Action {
        id: ActionId::SECTION_MOVE_DOWN,
        message: "action-section-move-down",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| section_can(s, |s| !s.hidden && s.down),
        emits: Emit::Intent(Intent::Section(SectionMove::Down)),
    },
    to_tab::<0>("action-section-move-to-tab-1"),
    to_tab::<1>("action-section-move-to-tab-2"),
    to_tab::<2>("action-section-move-to-tab-3"),
    to_tab::<3>("action-section-move-to-tab-4"),
    to_tab::<4>("action-section-move-to-tab-5"),
    to_tab::<5>("action-section-move-to-tab-6"),
    to_tab::<6>("action-section-move-to-tab-7"),
    to_tab::<7>("action-section-move-to-tab-8"),
    to_tab::<8>("action-section-move-to-tab-9"),
    to_tab::<9>("action-section-move-to-tab-10"),
    to_tab::<10>("action-section-move-to-tab-11"),
    to_tab::<11>("action-section-move-to-tab-12"),
    Action {
        id: ActionId::SECTION_HIDE,
        message: "action-section-hide",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| section_can(s, |s| !s.hidden && s.removable),
        emits: Emit::Intent(Intent::Section(SectionMove::Hide)),
    },
    Action {
        id: ActionId::SECTION_SHOW,
        message: "action-section-show",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| section_can(s, |s| s.hidden && s.show),
        emits: Emit::Intent(Intent::Section(SectionMove::Show)),
    },
    // A tool's ⋯'s editing items (decision 91): Reset runs in ⋯ alone, as its header's ↺
    // ([`ActionId::SECTION_RESET`]); Copy Settings and Paste Settings wait to be built.
    Action {
        id: ActionId::SECTION_RESET,
        message: "action-section-reset",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: never,
        emits: Emit::Later,
    },
    Action {
        id: ActionId::SECTION_COPY_SETTINGS,
        message: "action-section-copy-settings",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: never,
        emits: Emit::Later,
    },
    Action {
        id: ActionId::SECTION_PASTE_SETTINGS,
        message: "action-section-paste-settings",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: never,
        emits: Emit::Later,
    },
    // A tool's ⋯'s Help, last (decision 97), on the section whose header has the focus,
    // or in ⋯ its own, as the layout's are, with no default key.
    Action {
        id: ActionId::SECTION_HELP,
        message: "action-section-help",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| helps(s) && section_can(s, |_| true),
        emits: Emit::Intent(Intent::SectionHelp),
    },
    // No keys: the photo's zoom has them (`docs/gui.md`, The default keyboard map), and the
    // interface's size, set once, keeps View › Interface Size and Settings.
    Action {
        id: ActionId::SCALE_UP,
        message: "action-scale-up",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| s.scale < *SCALES.end(),
        emits: Emit::Intent(Intent::ScaleUp),
    },
    Action {
        id: ActionId::SCALE_DOWN,
        message: "action-scale-down",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| s.scale > *SCALES.start(),
        emits: Emit::Intent(Intent::ScaleDown),
    },
    Action {
        id: ActionId::SCALE_RESET,
        message: "action-scale-reset",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.scale != 1.0,
        emits: Emit::Intent(Intent::ScaleReset),
    },
    // A setting of the main window's, as Toolbar Labels, with no default keys (decision 94).
    Action {
        id: ActionId::TOUCH_MODE,
        message: "action-touch-mode",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::TouchMode),
    },
    Action {
        id: ActionId::NEXT_REGION,
        message: "action-next-region",
        keys: Cow::Borrowed(&[plain(Key::F6)]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| !s.dialog,
        emits: Emit::Intent(Intent::NextRegion),
    },
    Action {
        id: ActionId::PREVIOUS_REGION,
        message: "action-previous-region",
        keys: Cow::Borrowed(&[bind(Modifiers::SHIFT, Key::F6)]),
        scope: Scope::App,
        trigger: Trigger::Repeat,
        available: |s| !s.dialog,
        emits: Emit::Intent(Intent::PreviousRegion),
    },
    // F10 opens the menu button's menu on Windows and Linux, as GNOME's apps open theirs
    // (decision 39). Its name is the menu button's, and the menu it opens never holds it.
    Action {
        id: ActionId::MENU,
        message: "toolbar-menu",
        keys: Cow::Borrowed(&[plain(Key::F10).only(Platforms::NotMac)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| !s.dialog,
        emits: Emit::Intent(Intent::Menu),
    },
    // The Toolbar's own (decision 92), on the main window with no modal dialog over it.
    Action {
        id: ActionId::TOOLBAR_LABELS,
        message: "action-toolbar-labels",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            on_main_window(s) && (!s.modal || s.customising) && !s.mode.names_always_shown()
        },
        emits: Emit::Intent(Intent::ToolbarLabels),
    },
    Action {
        id: ActionId::CUSTOMISE_TOOLBAR,
        message: "action-customise-toolbar",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::CustomiseToolbar),
    },
    // The customise menu's own, only while customising (decision 92).
    Action {
        id: ActionId::TOOLBAR_MOVE_LEFT,
        message: "action-toolbar-move-left",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.customising && s.toolbar_place.is_some_and(|(at, _)| at > 0),
        emits: Emit::Intent(Intent::ToolbarMoveLeft),
    },
    Action {
        id: ActionId::TOOLBAR_MOVE_RIGHT,
        message: "action-toolbar-move-right",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.customising && s.toolbar_place.is_some_and(|(at, of)| at + 1 < of),
        emits: Emit::Intent(Intent::ToolbarMoveRight),
    },
    Action {
        id: ActionId::TOOLBAR_REMOVE,
        message: "action-toolbar-remove",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.customising && s.toolbar_place.is_some(),
        emits: Emit::Intent(Intent::ToolbarRemove),
    },
    Action {
        id: ActionId::TOOLBAR_DONE,
        message: "action-toolbar-done",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.customising,
        emits: Emit::Intent(Intent::ToolbarDone),
    },
    // The customise mode's alone (decision 92), while the draft differs from the default or
    // the file holds a list, unless `--conf` sets the workspace, as a workspace then cannot
    // be chosen.
    Action {
        id: ActionId::RESET_TOOLBAR,
        message: "action-reset-toolbar",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| {
            s.customising
                && s.can.contains(ActionId::RESET_TOOLBAR)
                && !s.workspace_given
                && on_main_window(s)
        },
        emits: Emit::Intent(Intent::ResetToolbar),
    },
    // macOS keeps F11 for showing the desktop; its own full-screen keys come first there.
    Action {
        id: ActionId::FULL_SCREEN,
        message: "action-full-screen",
        keys: Cow::Borrowed(&[
            bind(Modifiers::CTRL.plus(Modifiers::MAC_CMD), Key::F).only(Platforms::Mac),
            plain(Key::F11),
        ]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: on_main_window,
        emits: Emit::Intent(Intent::FullScreen),
    },
    // Hidden ([`HIDDEN`]): the Apertrust Guide's screenshot layout, on its one fixed key,
    // resting where the window cannot be sized (`guide_layout`).
    Action {
        id: ActionId::GUIDE_LAYOUT,
        message: "action-guide-layout",
        keys: Cow::Borrowed(&[bind(
            Modifiers::COMMAND
                .plus(Modifiers::ALT)
                .plus(Modifiers::SHIFT),
            Key::L,
        )]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: lays_out_for_guide,
        emits: Emit::Intent(Intent::GuideLayout),
    },
    // What is open, the folder or the photo, on the main window with no modal dialog over
    // it. Ctrl+W on Windows and Linux; on the Mac Cmd+W is Close Window's, so Close has
    // none of its own (`docs/gui.md`, File).
    Action {
        id: ActionId::CLOSE,
        message: "action-close",
        keys: Cow::Borrowed(&[command(Key::W).only(Platforms::NotMac)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::CLOSE) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::Close),
    },
    // The key window: a dialog's own, as Settings' on the Mac or a task window, or the main
    // window, which ends the app as Quit does while it is the one window, and rests under a
    // modal dialog there, as AppKit's does under a sheet. The Mac's: Windows and Linux
    // close a window with its caption's close button (`docs/gui.md`, The menu bar).
    Action {
        id: ActionId::CLOSE_WINDOW,
        message: "action-close-window",
        keys: Cow::Borrowed(&[command(Key::W).only(Platforms::Mac)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| s.dialog_window || !s.modal,
        emits: Emit::Intent(Intent::CloseWindow),
    },
    Action {
        id: ActionId::QUIT,
        message: "action-quit",
        keys: Cow::Borrowed(&[command(Key::Q)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: always,
        emits: Emit::Intent(Intent::Quit),
    },
    // Settings' Restart now, and Try again after a start that did not finish (decision 82):
    // Quit, then the app again with what is open. No key, and no menu yet.
    Action {
        id: ActionId::RESTART,
        message: "action-restart",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: always,
        emits: Emit::Intent(Intent::Restart),
    },
    Action {
        id: ActionId::PEEK,
        message: "action-peek",
        keys: Cow::Borrowed(&[plain(Key::H)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Hold,
        available: |s| s.photo,
        emits: Emit::Intent(Intent::Peek),
    },
    // The cursors (decision 104; `docs/cursors.md`, Keys): Select on Esc, which a widget
    // that had the keys keeps ([`State::escape_kept`]); and A held, darktable's force-pan,
    // held as H's peek is. Each while a photo is shown.
    Action {
        id: ActionId::CURSOR_SELECT,
        message: "cursor-select",
        keys: Cow::Borrowed(&[plain(Key::Escape)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: cursor_available,
        emits: Emit::Intent(Intent::Cursor(crate::cursors::Cursor::SELECT)),
    },
    Action {
        id: ActionId::PAN,
        message: "action-pan",
        keys: Cow::Borrowed(&[plain(Key::A)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Hold,
        available: cursor_available,
        emits: Emit::Intent(Intent::PanHeld),
    },
    Action {
        id: ActionId::NEXT_PHOTO,
        message: "action-next-photo",
        keys: Cow::Borrowed(&[plain(Key::Space), plain(Key::ArrowRight)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Repeat,
        available: |s| s.can.contains(ActionId::NEXT_PHOTO) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::Step { next: true }),
    },
    rate(
        ActionId::RATING[0],
        "action-rating-0",
        &[plain(Key::Num0)],
        Rate::Stars(0),
    ),
    rate(
        ActionId::RATING[1],
        "action-rating-1",
        &[plain(Key::Num1)],
        Rate::Stars(1),
    ),
    rate(
        ActionId::RATING[2],
        "action-rating-2",
        &[plain(Key::Num2)],
        Rate::Stars(2),
    ),
    rate(
        ActionId::RATING[3],
        "action-rating-3",
        &[plain(Key::Num3)],
        Rate::Stars(3),
    ),
    rate(
        ActionId::RATING[4],
        "action-rating-4",
        &[plain(Key::Num4)],
        Rate::Stars(4),
    ),
    rate(
        ActionId::RATING[5],
        "action-rating-5",
        &[plain(Key::Num5)],
        Rate::Stars(5),
    ),
    rate(
        ActionId::REJECT,
        "action-reject",
        &[plain(Key::R)],
        Rate::Reject,
    ),
    rate(
        ActionId::LABEL[0],
        "action-label-red",
        &[plain(Key::F1)],
        Rate::Label(0),
    ),
    rate(
        ActionId::LABEL[1],
        "action-label-yellow",
        &[plain(Key::F2)],
        Rate::Label(1),
    ),
    rate(
        ActionId::LABEL[2],
        "action-label-green",
        &[plain(Key::F3)],
        Rate::Label(2),
    ),
    rate(
        ActionId::LABEL[3],
        "action-label-blue",
        &[plain(Key::F4)],
        Rate::Label(3),
    ),
    rate(
        ActionId::LABEL[4],
        "action-label-purple",
        &[plain(Key::F5)],
        Rate::Label(4),
    ),
    Action {
        id: ActionId::LABEL_CLEAR,
        message: "action-label-clear",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: rateable,
        emits: Emit::Intent(Intent::Rate(Rate::ClearLabels)),
    },
    Action {
        id: ActionId::PREVIOUS_PHOTO,
        message: "action-previous-photo",
        keys: Cow::Borrowed(&[plain(Key::Backspace), plain(Key::ArrowLeft)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Repeat,
        available: |s| s.can.contains(ActionId::PREVIOUS_PHOTO) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::Step { next: false }),
    },
    // The photo's zoom (`docs/gui.md`, The zoom), on a live photo: every scale of the zoom
    // menu, and the steps in order of scale. Ctrl+= first: on most keyboards + needs
    // Shift, and Ctrl++ matches with it held, unless Ctrl+Shift+= names it exactly.
    zoom(
        ActionId::ZOOM_IN,
        "action-zoom-in",
        &[command(Key::Equals), command(Key::Plus)],
        Trigger::Repeat,
        |s| zooms(s) && s.can.contains(ActionId::ZOOM_IN),
        Emit::Intent(Intent::Zoom(ZoomStep::In)),
    ),
    zoom(
        ActionId::ZOOM_OUT,
        "action-zoom-out",
        &[command(Key::Minus)],
        Trigger::Repeat,
        |s| zooms(s) && s.can.contains(ActionId::ZOOM_OUT),
        Emit::Intent(Intent::Zoom(ZoomStep::Out)),
    ),
    zoom(
        ActionId::ZOOM_FIT,
        "action-zoom-fit",
        &[command(Key::Num0)],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::Fit)),
    ),
    zoom(
        ActionId::ZOOM_100,
        "action-zoom-100",
        &[plain(Key::Z)],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::Hundred)),
    ),
    zoom(
        ActionId::ZOOM_SMALL,
        "action-zoom-small",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Small))),
    ),
    zoom(
        ActionId::ZOOM_FILL,
        "action-zoom-fill",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Fill))),
    ),
    zoom(
        ActionId::ZOOM_50,
        "action-zoom-50",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Factor(0.5)))),
    ),
    zoom(
        ActionId::ZOOM_200,
        "action-zoom-200",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Factor(2.0)))),
    ),
    zoom(
        ActionId::ZOOM_400,
        "action-zoom-400",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Factor(4.0)))),
    ),
    zoom(
        ActionId::ZOOM_800,
        "action-zoom-800",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Factor(8.0)))),
    ),
    zoom(
        ActionId::ZOOM_1600,
        "action-zoom-1600",
        &[],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::To(Scale::Factor(16.0)))),
    ),
    // With Shift, every photo shown together; with one, as the plain ones.
    zoom(
        ActionId::ZOOM_IN_ALL,
        "action-zoom-in-all",
        &[command_shift(Key::Equals)],
        Trigger::Repeat,
        |s| zooms(s) && s.can.contains(ActionId::ZOOM_IN_ALL),
        Emit::Intent(Intent::Zoom(ZoomStep::In)),
    ),
    zoom(
        ActionId::ZOOM_OUT_ALL,
        "action-zoom-out-all",
        &[command_shift(Key::Minus)],
        Trigger::Repeat,
        |s| zooms(s) && s.can.contains(ActionId::ZOOM_OUT_ALL),
        Emit::Intent(Intent::Zoom(ZoomStep::Out)),
    ),
    zoom(
        ActionId::ZOOM_FIT_ALL,
        "action-zoom-fit-all",
        &[command_shift(Key::Num0)],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::Fit)),
    ),
    zoom(
        ActionId::ZOOM_100_ALL,
        "action-zoom-100-all",
        &[bind(Modifiers::SHIFT, Key::Z)],
        Trigger::Press,
        zooms,
        Emit::Intent(Intent::Zoom(ZoomStep::Hundred)),
    ),
    // Alt with the arrows move a zoomed photo's view, Shift a whole view at a time
    // (`docs/gui.md`, Panning); the arrows alone stay Next and Previous Photo.
    pan(
        ActionId::PAN_LEFT,
        "action-pan-left",
        &[bind(Modifiers::ALT, Key::ArrowLeft)],
        Direction::Left,
        false,
    ),
    pan(
        ActionId::PAN_RIGHT,
        "action-pan-right",
        &[bind(Modifiers::ALT, Key::ArrowRight)],
        Direction::Right,
        false,
    ),
    pan(
        ActionId::PAN_UP,
        "action-pan-up",
        &[bind(Modifiers::ALT, Key::ArrowUp)],
        Direction::Up,
        false,
    ),
    pan(
        ActionId::PAN_DOWN,
        "action-pan-down",
        &[bind(Modifiers::ALT, Key::ArrowDown)],
        Direction::Down,
        false,
    ),
    pan(
        ActionId::PAN_PAGE_LEFT,
        "action-pan-page-left",
        &[bind(PAN_PAGE, Key::ArrowLeft)],
        Direction::Left,
        true,
    ),
    pan(
        ActionId::PAN_PAGE_RIGHT,
        "action-pan-page-right",
        &[bind(PAN_PAGE, Key::ArrowRight)],
        Direction::Right,
        true,
    ),
    pan(
        ActionId::PAN_PAGE_UP,
        "action-pan-page-up",
        &[bind(PAN_PAGE, Key::ArrowUp)],
        Direction::Up,
        true,
    ),
    pan(
        ActionId::PAN_PAGE_DOWN,
        "action-pan-page-down",
        &[bind(PAN_PAGE, Key::ArrowDown)],
        Direction::Down,
        true,
    ),
    // The browser bar's menus and View's Sort By and Thumbnail Size (`docs/gui.md`, The
    // browser bar); no keys by default, so + and − stay free. Rating comes with the
    // ratings.
    browser_bar(
        ActionId::SORT[0],
        "action-sort-capture-time",
        BrowserBarAction::Sort(SortKey::CaptureTime),
        browser_shown,
    ),
    browser_bar(
        ActionId::SORT[1],
        "action-sort-file-name",
        BrowserBarAction::Sort(SortKey::FileName),
        browser_shown,
    ),
    browser_bar(
        ActionId::SORT[2],
        "action-sort-edited",
        BrowserBarAction::Sort(SortKey::Edited),
        browser_shown,
    ),
    browser_bar(
        ActionId::SORT[3],
        "action-sort-rating",
        BrowserBarAction::Sort(SortKey::Rating),
        browser_shown,
    ),
    browser_bar(
        ActionId::SORT_ASCENDING,
        "action-sort-ascending",
        BrowserBarAction::Descending(false),
        browser_shown,
    ),
    browser_bar(
        ActionId::SORT_DESCENDING,
        "action-sort-descending",
        BrowserBarAction::Descending(true),
        browser_shown,
    ),
    browser_bar(
        ActionId::THUMBNAILS[0],
        "action-thumbnails-small",
        BrowserBarAction::Size(ThumbnailSize::Small),
        browser_shown,
    ),
    browser_bar(
        ActionId::THUMBNAILS[1],
        "action-thumbnails-medium",
        BrowserBarAction::Size(ThumbnailSize::Medium),
        browser_shown,
    ),
    browser_bar(
        ActionId::THUMBNAILS[2],
        "action-thumbnails-large",
        BrowserBarAction::Size(ThumbnailSize::Large),
        browser_shown,
    ),
    browser_bar(
        ActionId::THUMBNAILS[3],
        "action-thumbnails-extra-large",
        BrowserBarAction::Size(ThumbnailSize::ExtraLarge),
        browser_shown,
    ),
    // The browser bar's Labels, a toggle shown checked while the captions show.
    browser_bar(
        ActionId::SHOW_LABELS,
        "action-show-labels",
        BrowserBarAction::Labels,
        browser_shown,
    ),
    // The Browser hidden or shown, in every state, on Ctrl+Shift+B: darktable's key for its
    // bottom panel, which holds its filmstrip (decision 37).
    Action {
        id: ActionId::BROWSER,
        message: "action-browser",
        keys: Cow::Borrowed(&[command_shift(Key::B)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: browser_toggles,
        emits: Emit::Intent(Intent::Browser),
    },
    // Grid on or off, the Browser covering the Viewer, in every state, on Shift+G: G is
    // Guides' (`docs/gui.md`, Grid).
    Action {
        id: ActionId::BROWSER_GRID,
        message: "action-browser-grid",
        keys: Cow::Borrowed(&[bind(Modifiers::SHIFT, Key::G)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: grid_toggles,
        emits: Emit::Intent(Intent::BrowserGrid),
    },
    // The Tools panel hidden or shown, in every state and on either side, on Ctrl+Shift+T:
    // as the Browser's Ctrl+Shift+B, with this panel's first letter.
    Action {
        id: ActionId::TOOLS_PANEL,
        message: "action-tools-panel",
        keys: Cow::Borrowed(&[command_shift(Key::T)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: tools_panel_toggles,
        emits: Emit::Intent(Intent::ToolsPanel),
    },
    // Where the Browser goes, in every state: the browser bar's options menu opens with
    // nothing shown too.
    browser_bar(
        ActionId::BROWSER_POSITION[0],
        "action-browser-position-left",
        BrowserBarAction::Position(BrowserPosition::Left),
        browser_movable,
    ),
    browser_bar(
        ActionId::BROWSER_POSITION[1],
        "action-browser-position-right",
        BrowserBarAction::Position(BrowserPosition::Right),
        browser_movable,
    ),
    browser_bar(
        ActionId::BROWSER_POSITION[2],
        "action-browser-position-bottom",
        BrowserBarAction::Position(BrowserPosition::Bottom),
        browser_movable,
    ),
    // Where the Tools panel goes, in every state, as the Browser.
    tools_panel_position(
        ActionId::TOOLS_PANEL_POSITION[0],
        "action-tools-panel-position-left",
        ToolsPanelPosition::Left,
    ),
    tools_panel_position(
        ActionId::TOOLS_PANEL_POSITION[1],
        "action-tools-panel-position-right",
        ToolsPanelPosition::Right,
    ),
    background(
        ActionId::BACKGROUND[0],
        "action-background-black",
        Background::Black,
    ),
    background(
        ActionId::BACKGROUND[1],
        "action-background-very-dark",
        Background::VeryDark,
    ),
    background(
        ActionId::BACKGROUND[2],
        "action-background-dark",
        Background::Dark,
    ),
    background(
        ActionId::BACKGROUND[3],
        "action-background-medium",
        Background::Medium,
    ),
    background(
        ActionId::BACKGROUND[4],
        "action-background-light",
        Background::Light,
    ),
    background(
        ActionId::BACKGROUND[5],
        "action-background-white",
        Background::White,
    ),
    // View › Clipping Warnings on J, then each overlay alone, with no keys: the Toolbar
    // list's items, placeable for a key in Settings. Out of gamut has no corner toggle.
    clipping(
        ActionId::CLIPPING,
        "action-clipping",
        &[plain(Key::J)],
        ClipWarning::All,
    ),
    clipping(
        ActionId::CLIPPING_HIGHLIGHTS,
        "action-clipping-highlights",
        &[],
        ClipWarning::Highlights,
    ),
    clipping(
        ActionId::CLIPPING_SHADOWS,
        "action-clipping-shadows",
        &[],
        ClipWarning::Shadows,
    ),
    clipping(
        ActionId::CLIPPING_GAMUT,
        "action-clipping-gamut",
        &[],
        ClipWarning::Gamut,
    ),
    // The Scopes section's ⋯ item (decision 93), with no key: it sets how the graph draws,
    // so it can run whether a photo is open or not.
    Action {
        id: ActionId::SCOPES_CLIPPING_MARKS,
        message: "scopes-options-clipping-marks",
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: |s| on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::ScopesClippingMarks),
    },
    // The Toolbar's Auto adjust (decision 143): every checked tool's auto adjust at once, one
    // change. No default key; the App's fact says whether a photo is live and a checked tool
    // can run ([`App::shell_state`]).
    Action {
        id: ActionId::AUTO_ADJUST,
        message: "action-auto-adjust",
        keys: Cow::Borrowed(&[]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: |s| s.can.contains(ActionId::AUTO_ADJUST) && on_main_window(s) && !s.modal,
        emits: Emit::Intent(Intent::AutoAdjustChecked),
    },
    // View › Guides: Guides on G, darktable's key, then the types and the flips.
    Action {
        id: ActionId::GUIDES,
        message: "action-guides",
        keys: Cow::Borrowed(&[plain(Key::G)]),
        scope: Scope::View(View::Edit),
        trigger: Trigger::Press,
        available: guided,
        emits: Emit::Intent(Intent::Guides),
    },
    guide_type(ActionId::GUIDE_TYPES[0], "action-guides-grid", Guide::Grid),
    guide_type(
        ActionId::GUIDE_TYPES[1],
        "action-guides-rules-of-thirds",
        Guide::RulesOfThirds,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[2],
        "action-guides-metering",
        Guide::Metering,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[3],
        "action-guides-perspective",
        Guide::Perspective,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[4],
        "action-guides-diagonal-method",
        Guide::DiagonalMethod,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[5],
        "action-guides-harmonious-triangles",
        Guide::HarmoniousTriangles,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[6],
        "action-guides-golden-sections",
        Guide::GoldenSections,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[7],
        "action-guides-golden-spiral",
        Guide::GoldenSpiral,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[8],
        "action-guides-golden-spiral-sections",
        Guide::GoldenSpiralSections,
    ),
    guide_type(
        ActionId::GUIDE_TYPES[9],
        "action-guides-golden-mean",
        Guide::GoldenMean,
    ),
    guide_flip(
        ActionId::GUIDE_FLIPS[0],
        "action-guides-flip-none",
        GuideFlip::None,
    ),
    guide_flip(
        ActionId::GUIDE_FLIPS[1],
        "action-guides-flip-horizontally",
        GuideFlip::Horizontally,
    ),
    guide_flip(
        ActionId::GUIDE_FLIPS[2],
        "action-guides-flip-vertically",
        GuideFlip::Vertically,
    ),
    guide_flip(
        ActionId::GUIDE_FLIPS[3],
        "action-guides-flip-both",
        GuideFlip::Both,
    ),
];

/// The icons the registry gives the app's own actions, those that belong to no tool, each
/// of which it makes a candidate for the Toolbar (decision 92; `toolbar::placeable`), in
/// the order the Toolbar's set lists them. An action that belongs to a tool takes the icon
/// its tool offers it with (`ToolDefinition::toolbar`); Import… is here until the Import
/// tool offers it. The rating's and the colour labels' actions are not: the caption, the
/// Browser's cells, the keys and the menus reach them (decision 110).
pub const ICONS: [(ActionId, Icon); 17] = [
    (ActionId::IMPORT, Icon::Import),
    // At the left, Browser Position's default; drawn where the Browser is ([`browser_icon`]).
    (ActionId::BROWSER, Icon::BrowserLeft),
    // Beside the Tools panel at the right, Tools Panel Position's default; drawn beside it
    // wherever it is ([`grid_icon`]).
    (ActionId::BROWSER_GRID, Icon::BrowserGrid),
    // At the right, Tools Panel Position's default; drawn where the Tools panel is
    // ([`tools_panel_icon`]).
    (ActionId::TOOLS_PANEL, Icon::ToolsPanelRight),
    (ActionId::GUIDES, Icon::Guides),
    (ActionId::CLIPPING, Icon::ClipWarnings),
    (ActionId::AUTO_ADJUST, Icon::WandSparkles),
    (ActionId::OPEN, Icon::Photo),
    (ActionId::OPEN_FOLDER, Icon::ChooseFolder),
    (ActionId::SETTINGS, Icon::Settings),
    (ActionId::FULL_SCREEN, Icon::Maximise),
    (ActionId::ZOOM_100, Icon::ZoomIn),
    (ActionId::ZOOM_FIT, Icon::ZoomOut),
    (ActionId::SHOW_JOBS, Icon::Process),
    (ActionId::NEXT_PHOTO, Icon::Chevron),
    (ActionId::PREVIOUS_PHOTO, Icon::Back),
    (ActionId::LEARN, Icon::Learn),
];

/// Every action the app has (decision 98): [`ACTIONS`], then those made as the app starts
/// from what it holds, each tool's own ([`tool_actions`]), those turning each tool on or off
/// ([`enable_actions`]), the tools' cursors' ([`cursor_actions`]) and the workspaces', and
/// any added while it runs, each found by its id through one index. The shell owns it and
/// lends it to what reads it.
pub struct Registry {
    /// The actions made at run time, after [`ACTIONS`], in the order they were made.
    made: Vec<Action>,
    /// Each action's place: one of [`ACTIONS`] below its length, one of `made` after.
    index: HashMap<ActionId, usize>,
    /// Each cursor's action, the app's and the tools', found as the well draws its keys.
    cursors: HashMap<crate::cursors::Cursor, ActionId>,
}

impl Registry {
    /// The registry as the app starts: [`ACTIONS`], the tools' own actions, those turning
    /// each tool on or off, their wands' ([`auto_adjust_actions_of`]), the tools' cursors'
    /// and the built-in workspaces', Complete then Essentials. A person's own workspaces
    /// come through [`Registry::add_workspace`].
    pub fn new() -> Registry {
        let mut registry = Registry {
            made: Vec::new(),
            index: HashMap::new(),
            cursors: HashMap::new(),
        };
        for (at, action) in ACTIONS.iter().enumerate() {
            registry.index.entry(action.id).or_insert(at);
            registry.keep_cursor(action);
        }
        let made = (tool_actions().into_iter())
            .chain(enable_actions())
            .chain(auto_adjust_actions_of(apertrust_tools::TOOLS))
            .chain(show_as_actions())
            .chain(temperature_scale_actions())
            .chain(cursor_actions())
            .chain(crate::workspaces::builtin_ids().map(made_for));
        for action in made {
            registry.add(action);
        }
        registry
    }

    /// The action `id`, if the registry has it.
    pub fn action(&self, id: ActionId) -> Option<&Action> {
        self.index.get(&id).map(|&at| self.at(at))
    }

    /// The action whose id reads `id`, if the registry has it, as settings and menus name
    /// one.
    pub fn named(&self, id: &str) -> Option<&Action> {
        self.index.get(id).map(|&at| self.at(at))
    }

    /// Every action, in the registry's order: [`ACTIONS`], then those made, as they were.
    pub fn all(&self) -> impl Iterator<Item = &Action> {
        ACTIONS.iter().chain(&self.made)
    }

    /// The workspace `id`'s action, added where the registry lacks it, as the app adds
    /// each workspace's as it starts, before the keys settings keep are loaded (decision
    /// 96): `workspace-<id>`, no default keys, its words a built-in's message,
    /// `workspace-<id>`, and for a person's own, which View › Workspace names by its file,
    /// the submenu's, `menu-workspace`. It runs on the main window with no modal dialog
    /// over it, unless `--conf` sets the workspace for this run.
    pub fn add_workspace(&mut self, id: &str) -> ActionId {
        let action = made_for(id);
        let id = action.id;
        if !self.index.contains_key(&id) {
            self.add(action);
        }
        id
    }

    /// Whether `id` acts on one section: the layout's actions, which move it (decisions 83
    /// and 96), never through the edit, and its Help, and Help for what has the focus
    /// (decision 97); each run on the section whose ⋯ chose it, or whose header has the
    /// focus.
    pub fn acts_on_section(&self, id: ActionId) -> bool {
        (self.action(id)).is_some_and(|a| {
            matches!(
                a.emits,
                Emit::Intent(Intent::Section(_) | Intent::SectionHelp | Intent::HelpHere)
            )
        })
    }

    /// The words of the layout's action `id` for a section where `placing` says it is: Pin
    /// Tool's are Unpin Tool's while it is pinned; the others' are their own.
    pub fn section_words(&self, id: ActionId, placing: Placing) -> &'static str {
        match self.action(id) {
            Some(_) if id == ActionId::SECTION_PIN && placing.pinned => "action-section-unpin",
            Some(action) => action.message,
            None => "",
        }
    }

    /// Adds `action` after the others; one whose id the registry has already is listed and
    /// never found.
    fn add(&mut self, action: Action) {
        let at = ACTIONS.len() + self.made.len();
        self.index.entry(action.id).or_insert(at);
        self.keep_cursor(&action);
        self.made.push(action);
    }

    /// Where `action` chooses a cursor, keeps it as that cursor's action.
    fn keep_cursor(&mut self, action: &Action) {
        if let Emit::Intent(Intent::Cursor(cursor)) = action.emits {
            self.cursors.entry(cursor).or_insert(action.id);
        }
    }

    /// `cursor`'s action (decision 98): the app's `cursor-<id>`, a tool's
    /// `tool-<tool>-cursor-<id>`, which its key, its face and its line in its group's list
    /// run; Select's for a cursor with none.
    pub fn cursor(&self, cursor: crate::cursors::Cursor) -> ActionId {
        (self.cursors.get(&cursor).copied()).unwrap_or(ActionId::CURSOR_SELECT)
    }

    /// The action at `at`, the index's place.
    fn at(&self, at: usize) -> &Action {
        match at.checked_sub(ACTIONS.len()) {
            Some(made) => &self.made[made],
            None => &ACTIONS[at],
        }
    }
}

impl Default for Registry {
    fn default() -> Registry {
        Registry::new()
    }
}

/// The built-in tools' own actions as registry actions (decision 91), made once as the
/// app starts from their definitions: one for each [`apertrust_tools::End::Action`] at a
/// row's end, `tool-<tool>-<action>`, its words the action's full name
/// (`tool-<tool>-action-<action>-full`), its default keys the tool's default shortcuts
/// on it (decision 98), in the view's scope. One that runs, as a button, runs as pressing
/// it does ([`Intent::ToolAction`]), while the photo takes edits and no modal dialog is
/// open; an unported one, which the panel draws disabled until what it runs is built, is
/// listed and never runs.
pub fn tool_actions() -> Vec<Action> {
    let cursors = cursor_actions();
    let taken = ACTIONS.iter().chain(&cursors);
    tool_actions_of(apertrust_tools::TOOLS, taken, &PLATFORMS)
        .expect("each built-in tool's default key is one the app reads and no other action's")
}

/// Why the registry refused a tool's default shortcut (decision 98), its key as the tool
/// wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    /// A key the app cannot read ([`Shortcut::parse`]).
    Unreadable(&'static str),
    /// A key another action takes already, one of `taken` or another tool's.
    Taken(&'static str),
}

/// `tools`' own actions as registry actions, as [`tool_actions`] makes the built-in
/// tools', each tool's default shortcuts read into its action's keys: refused where the app
/// cannot read one, or where another action takes its key already, one of `taken` or one
/// made before it, as the cursors' registry refuses a key on two cursors. A key another
/// action takes is one that is one press with it ([`conflict`]) on any of `platforms` the
/// other's key belongs to, so a tool's Ctrl+E is refused beside an action's Cmd+E off the
/// Mac; the built-in tools' are checked on every platform ([`PLATFORMS`]).
fn tool_actions_of<'a>(
    tools: &[&'static dyn ProcessingTool],
    taken: impl IntoIterator<Item = &'a Action>,
    platforms: &[OperatingSystem],
) -> Result<Vec<Action>, KeyError> {
    let mut keys: Vec<Binding> = (taken.into_iter())
        .flat_map(|action| action.keys.iter().copied())
        .collect();
    let mut made = Vec::new();
    for (definition, action, runs) in own_actions_of(tools) {
        let tool = definition.tool.id;
        let mut bindings = Vec::new();
        for shortcut in (definition.tool.shortcuts.iter()).filter(|s| s.action == action) {
            let read = Shortcut::parse(shortcut.key).ok_or(KeyError::Unreadable(shortcut.key))?;
            let binding = Binding {
                shortcut: read,
                on: Platforms::All,
            };
            let one_press = |taken: &Binding| {
                (platforms.iter())
                    .any(|&os| taken.applies(os) && conflict(read, taken.shortcut, os))
            };
            if keys.iter().any(one_press) {
                return Err(KeyError::Taken(shortcut.key));
            }
            keys.push(binding);
            bindings.push(binding);
        }
        let [_, full, _] = apertrust_tools::messages::action(tool, action);
        let emits = match runs {
            true => Emit::Intent(Intent::ToolAction { tool, action }),
            false => Emit::Later,
        };
        made.push(Action {
            id: tool_action(tool, action),
            message: intern(&full),
            keys: Cow::Owned(bindings),
            scope: Scope::View(View::Edit),
            trigger: Trigger::Press,
            available: tool_action_available,
            emits,
        });
    }
    Ok(made)
}

/// Every built-in tool's own actions, in the tools' order and each in its panel's, each
/// with its tool and whether it runs, not unported: a menu's items in their button's
/// place, the button running nothing (decision 107). An action's place here is its bit in
/// [`State::tool_actions`].
fn own_actions() -> impl Iterator<Item = (&'static str, &'static str, bool)> {
    own_actions_of(apertrust_tools::TOOLS)
        .map(|(definition, action, runs)| (definition.tool.id, action, runs))
}

/// `tools`' own actions as [`own_actions`] lists the built-in tools', each with its tool's
/// definition.
fn own_actions_of<'a>(
    tools: &'a [&'static dyn apertrust_tools::ProcessingTool],
) -> impl Iterator<Item = (&'static ProcessingDefinition, &'static str, bool)> + 'a {
    tools.iter().flat_map(|tool| {
        let definition = tool.definition();
        (definition.own_actions().into_iter())
            .map(move |(action, unported)| (definition, action, !unported))
    })
}

/// Whether a tool's button can run: the photo takes edits, live and not open for viewing
/// only, on the main window, with no modal dialog over it, as its button is enabled.
fn tool_action_available(state: &State) -> bool {
    state.editable && on_main_window(state) && no_modal_dialog(state)
}

/// Whether the tool `tool`'s own action `action` is one its rule allows now
/// ([`State::tool_actions`]).
fn tool_action_allowed(tool: &str, action: &str, state: &State) -> bool {
    let at = own_actions().position(|(t, a, _)| (t, a) == (tool, action));
    at.is_some_and(|at| state.tool_actions & (1 << at) != 0)
}

/// [`State::tool_actions`] for the tools' states `tools`: each tool's own action whose
/// tool reports it available, with its pending changes shown (decision 107).
pub fn tool_action_bits(tools: &[apertrust_engine::session::ToolState]) -> u64 {
    let mut bits = 0;
    for (at, (tool, action, runs)) in own_actions().enumerate() {
        if !runs {
            continue;
        }
        let state = tools.iter().find(|state| state.tool == tool);
        let reported = state.and_then(|state| state.actions.iter().find(|a| a.id == action));
        if reported.is_some_and(|reported| reported.available) {
            bits |= 1 << at;
        }
    }
    bits
}

/// The actions turning each tool that is not always on, switched or on by default, on or
/// off (decision 115), made once as the app starts from their definitions: `tool-<tool>-enable`, its words its id's message
/// ("Turn Vignetting on or off"), no default keys, in the view's scope. Each turns its tool
/// on with the values it kept, or off keeping them, as the header's rocker does
/// ([`Intent::Enable`]), while the photo takes edits and no modal dialog is open. An
/// always-on tool, whose rocker is fixed, has none.
fn enable_actions() -> Vec<Action> {
    (apertrust_tools::TOOLS.iter())
        .map(|tool| tool.definition())
        .filter(|definition| !definition.always_on)
        .map(|definition| {
            let id = intern(&apertrust_tools::messages::enable(definition.tool.id));
            Action {
                id: ActionId(id),
                message: id,
                keys: Cow::Borrowed(&[]),
                scope: Scope::View(View::Edit),
                trigger: Trigger::Press,
                available: tool_action_available,
                emits: Emit::Intent(Intent::Enable(definition.tool.id)),
            }
        })
        .collect()
}

/// The wands of `tools` with an auto adjust as registry actions (decision 143), the built-in
/// tools' made once as the app starts from their definitions: `tool-<tool>-auto_adjust`,
/// its words its id's message, what its wand's tooltip says it sets, no default keys, in
/// the view's scope. Each runs its tool's auto adjust as its wand does
/// ([`Intent::AutoAdjust`]), while the photo takes edits and no modal dialog is open. No
/// built-in tool declares one yet.
fn auto_adjust_actions_of(tools: &[&'static dyn ProcessingTool]) -> Vec<Action> {
    (tools.iter())
        .map(|tool| tool.definition())
        .filter(|definition| definition.auto_adjust.is_some())
        .map(|definition| {
            let id = intern(&apertrust_tools::messages::auto_adjust(definition.tool.id));
            Action {
                id: ActionId(id),
                message: id,
                keys: Cow::Borrowed(&[]),
                scope: Scope::View(View::Edit),
                trigger: Trigger::Press,
                available: tool_action_available,
                emits: Emit::Intent(Intent::AutoAdjust(definition.tool.id)),
            }
        })
        .collect()
}

/// The tools with a tab that shows as sliders or as a graph, in the tools' order
/// ([`ProcessingDefinition::show_as`]): a tool's place here is its bit in
/// [`State::shown_as_sliders`].
pub fn show_as_tools() -> impl Iterator<Item = &'static str> {
    (apertrust_tools::TOOLS.iter())
        .map(|tool| tool.definition())
        .filter(|definition| !definition.show_as.is_empty())
        .map(|definition| definition.tool.id)
}

/// The actions showing each tool with such a tab as sliders, `tool-<tool>-show_as_sliders`,
/// made once as the app starts ([`show_as_tools`]): checked while its tabs show as sliders,
/// run, they show the other view, as its switch does ([`Intent::ShowAs`]). Its words are one
/// message for every tool, "Show as Sliders", no default keys, in the view's scope, while a
/// photo is shown and no modal dialog is open: a view, which a photo open for viewing only
/// has too.
fn show_as_actions() -> Vec<Action> {
    show_as_tools()
        .map(|tool| Action {
            id: tool_action(tool, apertrust_tools::SHOW_AS_SLIDERS),
            message: "show-as-sliders",
            keys: Cow::Borrowed(&[]),
            scope: Scope::View(View::Edit),
            trigger: Trigger::Press,
            available: cursor_available,
            emits: Emit::Intent(Intent::ShowAs(tool)),
        })
        .collect()
}

/// The actions choosing the Temperature Scale in each tool with a temperature slider
/// ([`ProcessingDefinition::has_temperature_scale`]), made once as the app starts:
/// `tool-<tool>-<scale>`, `two_part`, `logarithmic` or `even`, its words the scale's name, no
/// default keys, in the view's scope, while a photo is shown and no modal dialog is open: a
/// view, which a photo open for viewing only has too. Each is checked while its scale is the
/// one in use and runs as every other tool's does ([`Intent::TemperatureScale`]); the scale is
/// one for every tool that has the choice. Where `--conf` sets it for this run, none can run.
fn temperature_scale_actions() -> Vec<Action> {
    use apertrust_base::settings::Choice as _;
    let scales = |tool: &'static str| {
        apertrust_tools::TemperatureScale::ALL.map(move |scale| Action {
            id: tool_action(tool, scale.id()),
            message: temperature_scale_words(scale),
            keys: Cow::Borrowed(&[]),
            scope: Scope::View(View::Edit),
            trigger: Trigger::Press,
            available: temperature_scale_available,
            emits: Emit::Intent(Intent::TemperatureScale(scale)),
        })
    };
    temperature_scale_tools().flat_map(scales).collect()
}

/// The ids of the tools with a temperature slider, which choose the Temperature Scale
/// ([`ProcessingDefinition::has_temperature_scale`]).
fn temperature_scale_tools() -> impl Iterator<Item = &'static str> {
    (apertrust_tools::TOOLS.iter())
        .map(|tool| tool.definition())
        .filter(|definition| definition.has_temperature_scale())
        .map(|definition| definition.tool.id)
}

/// Whether `id` chooses a Temperature Scale ([`temperature_scale_actions`]).
fn chooses_temperature_scale(id: ActionId) -> bool {
    use apertrust_base::settings::Choice as _;
    temperature_scale_tools().any(|tool| {
        (apertrust_tools::TemperatureScale::ALL.iter())
            .any(|scale| tool_action(tool, scale.id()) == id)
    })
}

/// Whether the Temperature Scale can change: as [`cursor_available`], unless `--conf` sets it
/// for this run.
fn temperature_scale_available(state: &State) -> bool {
    cursor_available(state) && !state.temperature_scale_given
}

/// The message of a Temperature Scale's name, Two-part, Logarithmic or Even.
fn temperature_scale_words(scale: apertrust_tools::TemperatureScale) -> &'static str {
    match scale {
        apertrust_tools::TemperatureScale::TwoPart => "temperature-scale-two-part",
        apertrust_tools::TemperatureScale::Logarithmic => "temperature-scale-logarithmic",
        apertrust_tools::TemperatureScale::Even => "temperature-scale-even",
    }
}

/// The tools' picker cursors' actions (decision 104; `docs/cursors.md`, Actions and words),
/// made once as the app starts from their declarations: `tool-<tool>-cursor-<cursor>`, its
/// words the cursor's name, which for a Pick cursor is no message but `cursors::tool_name`'s,
/// so no menu, toolbar or list reads this action's `message` for one yet; a list that names
/// actions must name these through it. Its key the cursor's own where it declares one, as White
/// balance's K, parsed from its text and owned by the action, in the view's scope. Each
/// chooses its cursor while a photo is shown, as its face in the well does.
fn cursor_actions() -> Vec<Action> {
    let mut made = Vec::new();
    for entry in crate::cursors::registry().entries() {
        let crate::cursors::Owner::Tool(tool) = entry.cursor.owner else {
            continue;
        };
        let id = ActionId(intern(&apertrust_tools::messages::cursor(
            tool,
            entry.cursor.id,
        )));
        let keys: Vec<Binding> = (entry.def.key.and_then(Shortcut::parse))
            .map(|shortcut| Binding {
                shortcut,
                on: Platforms::All,
            })
            .into_iter()
            .collect();
        made.push(Action {
            id,
            message: id.0,
            keys: Cow::Owned(keys),
            scope: Scope::View(View::Edit),
            trigger: Trigger::Press,
            available: cursor_available,
            emits: Emit::Intent(Intent::Cursor(entry.cursor)),
        });
    }
    made
}

/// Whether a cursor can be chosen: a photo shown, on the main window, with no modal dialog
/// over it, as the well is enabled (`docs/cursors.md`, The well). One that cannot act yet
/// is chosen all the same, and says why.
fn cursor_available(state: &State) -> bool {
    state.photo && on_main_window(state) && no_modal_dialog(state)
}

/// The declared action whose id reads `id`, one of [`ACTIONS`], for the jobs window, its
/// one caller, which the dialog host draws apart from the shell and its registry, its
/// rows' menus holding declared actions alone.
pub(crate) fn declared(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.id.0 == id)
}

/// The id of the tool `tool`'s own action `action`, `tool-<tool>-<action>` (decision 91),
/// which [`tool_actions`] makes and the menus and the Toolbar name.
pub fn tool_action(tool: &str, action: &str) -> ActionId {
    ActionId(intern(&format!("tool-{tool}-{action}")))
}

/// The id of the workspace `id`'s action, `workspace-<id>` (decision 96), which
/// [`Registry::add_workspace`] adds.
pub fn workspace(id: &str) -> ActionId {
    ActionId(intern(&format!("workspace-{id}")))
}

/// Whether a workspace can be chosen: on the main window, with no modal dialog over it,
/// unless `--conf` sets the workspace for this run.
fn workspace_available(state: &State) -> bool {
    !state.workspace_given && on_main_window(state) && no_modal_dialog(state)
}

/// The workspace `id`'s action, made for the run.
fn made_for(id: &str) -> Action {
    let action_id = workspace(id);
    let builtin = crate::workspaces::builtin_ids().any(|built| built == id);
    Action {
        id: action_id,
        message: if builtin {
            action_id.0
        } else {
            "menu-workspace"
        },
        keys: Cow::Borrowed(&[]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: workspace_available,
        emits: Emit::Intent(Intent::Workspace(intern(id))),
    }
}

#[cfg(test)]
mod tests;
