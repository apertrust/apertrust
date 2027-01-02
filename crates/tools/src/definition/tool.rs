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

//! What every tool declares ([`ToolDefinition`]) and a processing tool's definition
//! ([`ProcessingDefinition`]), with where it lives, its reset, its pickers and the facts it
//! publishes.

use super::consistent::Placed;
use super::{
    ActionEnd, ButtonIcon, Computed, ComputedRead, Control, ControlKind, Curve, End, Face, Field,
    Gesture, LineStart, MenuItem, PickerKind, PresetRow, Range, ReadoutDef, Row, SettingRow,
    ShortcutDef, Space, Tab, ToolCursor, ToolbarItem, View, ViewEnd, WellItem,
};
#[cfg(doc)]
use super::{ComputeEnd, FieldOf, MOST_ON_TOOLBAR, Place, Section, TemperatureScale};
use crate::Owned;
use crate::values::{ControlValue, Controls};

/// What every tool declares, a processing tool's and a utility tool's alike (decision 93):
/// the parent each kind's definition embeds, as darktable's `dt_action_t` begins both its
/// processing and its utility modules. Its words are message ids that follow from its id
/// ([`crate::messages`]), so it holds no text.
#[derive(Debug, Clone, Copy)]
pub struct ToolDefinition {
    /// snake_case ASCII and permanent: every saved edit, the CLI and scripts name it.
    pub id: &'static str,
    /// One untitled tab draws no tab strip ([`Self::strip`]).
    pub tabs: &'static [Tab],
    /// Rows outside every tab, shown whichever tab is open: these above the tab strip, as
    /// Dynamic Range's Method row (decision 142), or before a lone tab's rows.
    pub before: &'static [Row],
    /// And these after them.
    pub after: &'static [Row],
    /// Its main controls (decision 152; `docs/tools/README.md`, rule 16): the ids of the
    /// controls, groups and widgets ([`crate::Widget::id`]) a workspace with Main controls
    /// first on shows, the rest behind More, as [`crate::main_controls::MainControls`] works
    /// out. A control's id names a preset row or a lossless view's coordinate too, and a
    /// group's a line's label ([`crate::LineStart::Label`]). Empty for a tool always shown
    /// whole, and for every utility. [`ProcessingDefinition::check`] refuses an id no row
    /// of its page shows, an options group, and a list that leaves out the tool's Method
    /// row.
    pub main_controls: &'static [&'static str],
    /// What its header's ↺ does, or none for a header with no ↺.
    pub reset: Reset,
    /// Whether its header has the presets button, opening its presets (decision 106):
    /// every processing tool's; a utility's only where it has presets of the settings its
    /// page stores, as Export's, named `<id>-presets`.
    pub presets: bool,
    /// Whether its section is open at first, until the person opens or closes it, which the
    /// app then keeps in `[edit.sections]` and which wins over this (decision 93): false
    /// for every processing tool, as darktable's processing modules start collapsed, and
    /// for Export, which Export… and Ctrl+E open; true for Collections, the way to the
    /// photos, Scopes and History.
    pub open_at_first: bool,
    /// The items it adds to context menus (decision 91; `docs/gui.md`, Context menus), each
    /// one of its own actions at a place; none for a tool with nothing to add. The app
    /// builds the menus, every item, the app's included, where its section and order put
    /// it ([`Section`]).
    pub menus: &'static [MenuItem],
    /// The actions it shows as icon buttons in its header (decision 93; `docs/gui.md`, One
    /// tool model), each one of its own, drawn before ↺ in this order, enabled as the action's
    /// item in ⋯ is, and run as it runs; none for a tool with none. An item is as the
    /// Toolbar's: the action and its icon, which a header button needs.
    pub header: &'static [ToolbarItem],
    /// The actions it offers for the Toolbar (decision 92; `docs/gui.md`, Customising the
    /// Toolbar), each one of its own, on the toolbar only where a person places it;
    /// none for a tool with nothing to offer. A processing tool offers two at most
    /// ([`MOST_ON_TOOLBAR`]), a utility any number.
    pub toolbar: &'static [ToolbarItem],
    /// Its picker cursors (decision 104; `docs/cursors.md`, The API), each the second door
    /// to one of its pickers, which the app's well offers in Pick; none for a tool with none,
    /// and for every utility until the Colour readout's design.
    pub cursors: &'static [ToolCursor],
    /// Its items in a cursor group's list (decision 161; `docs/cursors.md`, The API): its
    /// preset rows' options and its actions, in the Crop or Geometry group, after the
    /// group's cursors. Each writes what the same control writes in its panel. None for a
    /// tool with none, and for every utility.
    pub well: &'static [WellItem],
    /// Its default shortcuts (decision 98), each a key on one of its own actions, which the
    /// app's registry makes that action's default keys; none for a tool with
    /// none, and for every utility, whose actions are the registry's own.
    pub shortcuts: &'static [ShortcutDef],
    /// Where it lives (decisions 86 and 90): the Tools panel, every processing tool's and
    /// utility's but Import's, or the Import sheet, whose one tool Import is.
    pub lives: Lives,
}

/// Where a tool lives (decisions 86 and 90; `docs/gui.md`, The column), declared with it:
/// each list of tools holds only its place's, so no workspace, drag or move puts a tool of
/// one in the other. Not [`Place`], which names the context menus' places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lives {
    /// The Tools panel's tabs, the Hidden tab and Find Tool…'s list.
    ToolsPanel,
    /// The Import sheet's column, its one tool, Import.
    ImportSheet,
}

impl ToolDefinition {
    /// Whether its page draws a tab strip: it has more than one tab. A lone tab draws none,
    /// its rows showing with those before and after it.
    pub fn strip(&self) -> bool {
        self.tabs.len() > 1
    }

    /// A processing tool's declaration with a processing tool's defaults: its page `tabs`
    /// and no rows before or after them, no main controls, so shown whole, its own reset, the presets button, no context menu
    /// items, header buttons, toolbar items, cursors, well items or default shortcuts, and closed at first, as every
    /// processing tool is unless it sets `open_at_first` (decision 93). A tool that differs
    /// writes the fields it changes over it,
    /// `ToolDefinition { menus: MENUS, ..ToolDefinition::processing(id, TABS) }`.
    pub const fn processing(id: &'static str, tabs: &'static [Tab]) -> ToolDefinition {
        ToolDefinition {
            id,
            tabs,
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            header: &[],
            toolbar: &[],
            cursors: &[],
            well: &[],
            shortcuts: &[],
            lives: Lives::ToolsPanel,
        }
    }

    /// Its setting row `id` ([`Row::Setting`]), wherever its page shows it: before its tabs,
    /// on one of them or after them, in a group or among rows following a value.
    pub fn setting(&self, id: &str) -> Option<&'static SettingRow> {
        fn find(rows: &'static [Row], id: &str) -> Option<&'static SettingRow> {
            rows.iter().find_map(|row| match row {
                Row::Setting(found) if found.id == id => Some(found),
                _ => find(row.rows(), id),
            })
        }
        let tabs = self.tabs.iter().map(|tab| tab.rows);
        std::iter::once(self.before)
            .chain(tabs)
            .chain(std::iter::once(self.after))
            .find_map(|rows| find(rows, id))
    }
}

/// What a tool's header's ↺ does (decision 93).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    /// A processing tool's own reset, `ResetTool`.
    Tool,
    /// A registry action of the app's, by its id, as History's `reset`, Reset Edit, which
    /// Edit › Reset Edit runs too.
    Action(&'static str),
    /// The utility's own, `UtilityTool::reset` in the app, named `<id>-reset`, as Export's
    /// Default settings.
    Own,
    /// No ↺, as Scopes' and Collections' headers have none.
    None,
}

/// A processing tool, as data: the shared [`ToolDefinition`] and what editing needs.
#[derive(Debug)]
pub struct ProcessingDefinition {
    /// Its id, page and context menu items, as every tool's.
    pub tool: ToolDefinition,
    /// From 1, raised whenever a control's meaning or the binding changes, with a
    /// migration ([`crate::ProcessingTool::migrate`]).
    pub version: u32,
    /// Whether the tool works on a masked layer.
    pub layers: bool,
    /// Its auto adjust (decision 143; `docs/gui.md`, A section's header): how it adjusts
    /// itself from the photo in one click, writing its controls as its own picker or wand
    /// would, over what is there, run from its header's wand and the Toolbar's Auto adjust
    /// through `Command::AutoAdjust`; none for a tool with none, every built-in tool's but
    /// Exposure's, White Balance's, Colour Calibration's and Dynamic Range's.
    /// [`Self::check`] holds a [`AutoAdjust::Pick`] to one of its `pickers`, and an
    /// [`AutoAdjust::Compute`] to a tool with readouts and an id that is not the wand's own.
    pub auto_adjust: Option<AutoAdjust>,
    /// The tools whose auto adjust excludes its own (decision 143), as White Balance and
    /// Colour Calibration exclude each other, both setting the photo's light: the
    /// Toolbar's Auto adjust list checks one of them at most. Each may hand something back
    /// first ([`Excluded::hand_back`]). [`Self::check`] holds each to another tool's id,
    /// once, and the tool to an auto adjust; [`crate::check::accept`] holds each to the
    /// other tool's naming this one, and a hand-back to an option of that tool's. None for
    /// every other tool.
    pub auto_adjust_excludes: &'static [Excluded],
    /// Whether the tool is switched (decision 32): one darktable leaves off on a new
    /// photo, off until a command writes one of its controls, then on with darktable's
    /// defaults for the rest until its reset turns it off. It owns no parameter of an
    /// operation every photo runs ([`crate::check::accept`]), and its defaults bind its
    /// operations' own ([`crate::check::switched_defaults`]).
    pub switched: bool,
    /// Whether the tool is always on (decision 115): one darktable gives no on/off button
    /// (`hide_enable_button`), as Raw Black/White Point, Demosaic and the colour
    /// profiles, never turned off. A tool neither switched nor always on is on by default
    /// ([`Self::on_by_default`]). [`crate::check::accept`] refuses one that is both.
    pub always_on: bool,
    /// Whether the tool's pure functions read
    /// [`ImageContext::stage`](apertrust_plugin::ImageContext::stage), the size at full
    /// resolution of the stage its first operation reads, which the session sets on the
    /// context it hands this tool alone and reports as its state's `stage`: Crop's
    /// aspect, its flip and its Size read crop's input, which Orientation's turn changes.
    /// False for every other tool, whose context never holds it.
    pub reads_stage: bool,
    pub controls: &'static [Control],
    /// The preset rows its [`Row::Preset`]s draw (decision 2): options that each write
    /// several of its controls, as White Balance's Mode. Nothing is stored under them.
    pub preset_rows: &'static [PresetRow],
    /// Its lossless views (decision 2): second views of some of its controls, as White
    /// balance shows its light as temperature and tint, and as hue and chroma. Nothing is
    /// stored under them.
    pub views: &'static [View],
    /// Its colour pickers (decision 79), each darktable's `dt_color_picker_new` call, shown
    /// by a slider's end item ([`End::Picker`]), a line's ([`Row::Line`]), a reference row
    /// ([`Row::Reference`]) or a preset row's option that turns it on
    /// ([`PresetRow::pickers`]), as White Balance's Light's Pick an area….
    /// Nothing is stored under them: the session measures the photo and the tool's
    /// [`crate::ProcessingTool::pick`] writes its controls.
    pub pickers: &'static [Picker],
    /// Its Adjust photo modes (decision 124): its controls on the photo, each naming the
    /// operation they are of and what the viewport shows while it is on, as Rotate and
    /// perspective's Freehand rotation, shown by an [`End::Mode`]. Their ids and its pickers' are
    /// one namespace ([`Self::photo_modes`]). View state: nothing is stored under them.
    pub adjust: &'static [AdjustDef],
    /// darktable's facts about the module the tool is, from its `description()` at the
    /// reference release (`docs/gui.md`, The header's tooltip): what its header's tooltip
    /// says after the tool's sentence, `tool-<tool>-description`. A tool of Apertrust's
    /// own (decision 131) states its own in darktable's words; `None` says the sentence
    /// alone.
    pub facts: Option<crate::about::Facts>,
    /// Whether Copy Edit takes it (decision 106): false for the tools darktable flags
    /// `IOP_FLAGS_UNSAFE_COPY` at the reference release, settings that belong to one
    /// photo; true for every other.
    pub copy_safe: bool,
    /// Whether Create a Style… starts with it checked (decision 106): true for the tools
    /// darktable flags `IOP_FLAGS_INCLUDE_IN_STYLES` at the reference release, those that
    /// make a look rather than correct one photo; false for every other.
    pub in_styles: bool,
    /// The facts it publishes for other tools' actions to read, each snake_case and once
    /// (decision 107), each given by its [`crate::ProcessingTool::publish`]: Exposure's
    /// `effective_exposure`; none for every other tool.
    pub publishes: &'static [&'static str],
    /// The controls its follow writes ([`crate::ProcessingTool::follow`]) that a rule needs
    /// declared (decision 126): one in no row, which [`Self::check`] then accepts and
    /// [`crate::check::sweep`] holds to some value making `follow` write it, and a choice
    /// with a fallback, and a control a follow write may rewrite to any value; none for a
    /// tool whose follow writes go to controls with rows and rewrite none, as Colour
    /// calibration's. Rotate and Perspective lists its margins and `cropmode`, Crop its
    /// margins.
    pub followed: &'static [Followed],
    /// The controls kept with no row (decision 126): a darktable value the render reads
    /// that a page of Apertrust's own leaves out, bound as before, its value from
    /// darktable's edits, presets, copy and paste and scripts, never from the page.
    /// [`Self::check`] takes each in place of a row and refuses one with a row, and
    /// [`crate::check::sweep`] one that binds nothing. Curves' `preserve_colours`; none
    /// for every other tool.
    pub kept: &'static [&'static str],
    /// Its mapping table to darktable (decision 51; [`crate::mapping`]): each control
    /// against the darktable parameter it binds, of one instance, and its transfer, from
    /// which [`crate::mapping::bind`] and [`crate::ProcessingTool::unbind`] are derived.
    /// [`Self::check`] holds each row to a control of the tool and a transfer of its kind.
    /// Curves' Curve shapes, Middle grey in the centre and preserve colours; none for
    /// every other tool yet.
    pub mapping: &'static [crate::mapping::Mapping],
    /// The other tools' actions it follows (decision 27; `docs/tools/README.md`, rule 13):
    /// after each, its [`crate::ProcessingTool::after_action`] writes its own controls in
    /// the same change, as darktable's crop moves its margins after orientation's buttons.
    /// Never one of its own actions, which [`Self::check`] refuses. Crop lists Orientation's
    /// four turns; none for every other tool.
    pub follows_actions: &'static [ActionRef],
    /// The tabs that offer the Show as switch (`docs/gui.md`, Show as), each with the view
    /// it opens in: each holds rows of sliders and one view of the tool's own over the same
    /// controls, a band graph or hue curve row ([`crate::Widget::Equalizer`],
    /// [`crate::Widget::HueCurve`]) or the colour wheels ([`crate::Widget::ColourWheels`]),
    /// the sliders view showing the first and the second view the second, and every row
    /// the view does not name in both; the colour wheels show the selected wheel's plain
    /// group beside them. [`Self::check`] proves each control of the view has its slider on
    /// the tab, and each wheel its plain group. The tool then has the action
    /// [`SHOW_AS_SLIDERS`] for its menus to name. The Tone Equalizer's Tones, opening in
    /// its sliders, and Colour Balance's Colour grading, opening in its wheels.
    pub show_as: &'static [ShowAsTab],
    /// What its operations measure of the photo for its page (decision 19; `docs/engine.md`,
    /// Readouts), each a readout of one of its operations, its id unique: a client asks
    /// for it by the tool, while a row drawing it shows, and the session resolves it to the
    /// instance the tool's binding plans. [`crate::check::accept`] holds each to its
    /// operation's manifest. The Tone Equalizer's `mask_histogram` and Dynamic Range's
    /// `input_histogram`; none for every other tool.
    pub readouts: &'static [OperationReadout],
}

/// A readout a tool declares ([`ProcessingDefinition::readouts`]): one of its operation's
/// `Manifest::readouts`, by the operation's ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationReadout {
    pub id: &'static str,
    pub operation: &'static str,
}

/// The action of a tool with a tab offering Show as that shows its tabs as sliders, checked
/// while they are, `tool-<tool>-show_as_sliders` in the registry (decision 98). Reserved:
/// no end item of such a tool may take it.
pub const SHOW_AS_SLIDERS: &str = "show_as_sliders";

/// The action of a tool with an auto adjust that its header's wand runs,
/// `tool-<tool>-auto_adjust` in the registry (decision 143). Reserved, as `tabs` is: no end
/// item of any tool may take it.
pub const AUTO_ADJUST: &str = "auto_adjust";

/// A tab drawn two ways, as its sliders or as a view of the tool's own over them, and the
/// view it opens in ([`ProcessingDefinition::show_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShowAsTab {
    /// The tab, by id; [`Self::UNTITLED`] for a tool's only tab, which has none. The tab
    /// strip's row then holds the switch alone.
    pub tab: &'static str,
    /// The view it opens in while the app's view preference holds nothing for the tool.
    pub opens_in: OpensIn,
}

impl ShowAsTab {
    /// The name of a tool's only tab, an untitled one ([`crate::Tab::id`]): never an id.
    pub const UNTITLED: &'static str = "";
}

/// A view of a tab with two views ([`ShowAsTab`]): the one it opens in, and the one rows follow
/// ([`crate::Row::WhenView`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpensIn {
    /// Its sliders, as the Tone Equalizer's Tones.
    Sliders,
    /// Its view of the tool's own, as Colour Balance's Colour grading opens in its wheels
    /// (decision 138).
    Second,
}

/// A control a tool's follow writes, declared (decision 126; [`ProcessingDefinition::followed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Followed {
    pub control: &'static str,
    /// What a follow write may set it to while following the control itself, which is
    /// otherwise refused as a rewrite of the control the change wrote.
    pub rewrite: Rewrite,
}

/// What a follow write may set the control it follows to (decision 126;
/// [`Followed::rewrite`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rewrite {
    /// Nothing: a rewrite is refused.
    Never,
    /// For a choice, the one option: darktable's failed automatic crop setting its crop
    /// mode off.
    Fallback(&'static str),
    /// Any value, after a change of that control alone: darktable's crop writing every
    /// margin back once the aspect has moved the frame (`_update_sliders_and_limit`), the
    /// one it moved too. After `SetControls` the change's own values stand.
    Any,
}

/// A fact another tool publishes, which an action reads ([`ActionEnd::reads`]; decision
/// 107): the publishing tool's id and the fact's, one of its
/// [`ProcessingDefinition::publishes`]. Named apart from the header tooltip's facts
/// ([`crate::about::Line`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Published {
    pub tool: &'static str,
    pub id: &'static str,
}

/// Another tool's action a tool follows ([`ProcessingDefinition::follows_actions`];
/// decision 27): the acting tool's id and the action's, one of its
/// [`ProcessingDefinition::own_actions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionRef {
    pub tool: &'static str,
    pub action: &'static str,
}

/// One of the tool's colour pickers (decision 79; `docs/pickers.md`, Declaring
/// pickers): darktable's `dt_color_picker_new` call, its flags and colour space, and what
/// its pick may write and read. It is in exactly one place: a slider's end item, a line's,
/// a reference row, or a preset row's option that turns it on
/// ([`PresetRow::pickers`]).
///
/// Its words come with its button and the viewer bar (`docs/pickers.md`, The picker
/// button, On the photo), in the controls' and actions' scheme:
/// `tool-<tool>-picker-<id>-label`, its name; `-full`, what screen readers say;
/// `-promise`, its tooltip; and, for a point picker, `-what`, the viewer bar's sentence
/// ([`crate::messages::picker`]). A picker whose words follow a setting
/// ([`Picker::words_by`]) has, in place of `-promise`, `-promise-<option>` and
/// `-hint-<option>` for each of its options. [`crate::messages::of`] implies them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picker {
    /// snake_case ASCII and permanent, unique among the tool's pickers: clients name it
    /// with the tool's id. Pickers are a namespace of their own, as a picker at a
    /// slider's end takes its control's id (Exposure's `exposure`).
    pub id: &'static str,
    /// The operation whose input, and with `output` output, it reads: one the tool owns
    /// a parameter of ([`crate::check::accept`]).
    pub operation: &'static str,
    /// darktable's `DT_COLOR_PICKER_POINT`, `_AREA` or `_POINT_AREA`.
    pub kind: PickerKind,
    /// darktable's `DT_COLOR_PICKER_DENOISE`: a B-spline blur before the statistics, never
    /// on a mosaic.
    pub denoise: bool,
    /// darktable's `DT_COLOR_PICKER_IO`: the operation's output read as well as its input.
    pub output: bool,
    /// darktable's `picker_cst`: the space each pixel is read in.
    pub space: Space,
    /// darktable's "keep-active": it stays on when its tool changes, as RGB curve's
    /// show colour does.
    pub keep: bool,
    /// The controls its pick may write, each once; none for a picker that only shows.
    pub writes: &'static [&'static str],
    /// The tool's settings its pick reads ([`Row::Setting`]), each once.
    pub settings: &'static [&'static str],
    /// The choice setting of the tool ([`Row::Setting`]) whose option says what a pick will
    /// do, and so chooses the picker's tooltip and its hint over the photo (decision 88):
    /// `tool-<tool>-picker-<picker>-promise-<option>` and `-hint-<option>`
    /// ([`crate::messages::picker_option`]), as Exposure's Picker target does. Each
    /// option of that setting has a tooltip of its own in the list
    /// ([`crate::messages::setting_option_promise`]). `None` for a picker with one
    /// promise.
    pub words_by: Option<&'static str>,
    /// For a picker declared one-shot, its button's face, an icon or its label as a text,
    /// as an action's (decision 107): a press reads the whole photo once and applies its
    /// pick (`PhotoModeCommand::Once`), the picker never left on, as Colour Balance's Fit
    /// white point. On a line's end or a collapsible or options group's header alone, with no
    /// cursor. `None` for a picker its button turns on and off.
    pub once: Option<Face>,
    /// Its button's icon where it has one of its own, as an area picker's, the pipette with
    /// a frame's corners (Curves' Area, Levels' Fit to an area); `None` for its cursor's icon
    /// where it has a cursor, else the pipette.
    /// A one-shot picker's button shows its [`Picker::once`] face instead.
    pub icon: Option<ButtonIcon>,
}

impl Picker {
    /// Whether one of a tool's `pickers` reads its setting `setting` ([`Picker::settings`]):
    /// the only settings the session takes with a picker's commands, which the app sends.
    pub fn reads(pickers: &[Picker], setting: &str) -> bool {
        (pickers.iter()).any(|picker| picker.settings.contains(&setting))
    }
}

/// How a tool adjusts itself from the photo (decision 143;
/// [`ProcessingDefinition::auto_adjust`]), as one change of source Auto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoAdjust {
    /// One of the tool's pickers read once over its default area, darktable's 2 % to 98 %
    /// of the photo on each axis, never shown on it, its pick applied as a one-shot pick's
    /// (`PhotoModeCommand::Once`): what the picker turned on there writes.
    Pick(&'static Picker),
    /// One of the tool's computes (decision 147), named by its id: what the tool's pure
    /// [`crate::ProcessingTool::apply`] works out from the current reading of each of its
    /// readouts, the tool placed in the pipeline's order by its own operation, not its
    /// readouts' (decision 156; [`Self::operation`]). The compute may have no end item on
    /// any row, where the wand is its only door.
    Compute(&'static str),
}

/// Another tool whose auto adjust excludes a tool's own (decision 143;
/// [`ProcessingDefinition::auto_adjust_excludes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Excluded {
    /// The other tool, by id.
    pub tool: &'static str,
    /// What the tool's auto adjust first sets of the other tool, where it must take
    /// something back from it before it writes: White Balance's, Colour Calibration's
    /// Light set to From White Balance in the handed-over state. None for one that takes
    /// nothing back, as Colour Calibration's, which takes the light itself.
    pub hand_back: Option<HandBack>,
}

/// What a tool's auto adjust first sets of a tool it excludes ([`Excluded::hand_back`]):
/// that tool's choice `control` at `option`, as a command on that tool's own control, its
/// follow writes with it, a step of that tool in the auto adjust's change. Written only
/// where the tool's picker, or for an auto adjust that computes its compute, is
/// unavailable for the reason `ends` ([`crate::ProcessingTool::unavailable`]), which the
/// write ends; there that reason does not stop the auto adjust
/// ([`ProcessingDefinition::hand_back`]). A compute's is written with what the compute
/// works out, after its readings, and not at all where it works out nothing (decision
/// 156).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandBack {
    pub control: &'static str,
    pub option: &'static str,
    pub ends: &'static str,
}

impl AutoAdjust {
    /// The operation that places the tool in the pipeline's order: the picker's, or for a
    /// compute the tool's own, that of the first parameter it `owns`, whichever
    /// operation its readouts are of (decision 156), `None` where it owns none.
    pub fn operation(&self, owns: &[Owned]) -> Option<&'static str> {
        match self {
            AutoAdjust::Pick(picker) => Some(picker.operation),
            AutoAdjust::Compute(_) => owns.first().map(|owned| owned.operation),
        }
    }
}

/// One of the tool's Adjust photo modes (decision 124; `docs/cursors.md`, Photo modes):
/// a way of working on the photo that puts the tool's controls on it, as Freehand rotation, and
/// may read the photo under the pointer, as the Tone Equalizer's Adjust on the photo
/// (decision 139).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdjustDef {
    /// snake_case ASCII and permanent, unique among the tool's photo modes, its pickers'
    /// included: clients name it with the tool's id.
    pub id: &'static str,
    /// The operation whose controls it puts on the photo: one the tool owns a parameter of
    /// ([`crate::check::accept`]).
    pub operation: &'static str,
    /// What the viewport shows while it is on: a word its operation's manifest lists in
    /// `photo_mode_views`, which the engine's tests hold it to, or none.
    pub view: Option<&'static str>,
    /// The gestures a press on the photo makes while it is on, which a client sends as
    /// `PhotoModeCommand::Gesture` and the session takes ([`Self::takes`]): [`Gesture::Area`]
    /// or [`Gesture::Shape`] for a drag. None for one that takes no press. A mode that
    /// reads ([`Self::reads`]) lists [`Gesture::Click`] alone, its fixed place, which a
    /// client sends as the pickers' `Point` (decision 139).
    pub gestures: &'static [Gesture],
    /// The gestures a secondary press makes while it is on, the right press, Control and
    /// the press on the Mac or a long press on touch, which the photo's menu then leaves
    /// to it: Freehand rotation's line, a [`Gesture::Shape`]. None for one that takes no
    /// secondary press, where it opens the photo's menu.
    pub secondary: &'static [Gesture],
    /// The tool's boolean setting that shows the Toolbar's guides inside its `Frame` mark
    /// while it is on, as Crop's Show guides, by its name in the tool's settings
    /// ([`crate::settings::setting`]): the guides go there, not over the whole photo, where
    /// that setting or the Toolbar's Guides are on. None for one that leaves the guides
    /// over the whole photo, as Freehand rotation.
    pub guides: Option<&'static str>,
    /// Whether the level grid shows over the photo for as long as it is on, as Freehand
    /// rotation's does (decision 182): the Toolbar's Guides are not drawn while it does.
    /// False for every other.
    pub level_grid: bool,
    /// The readout it reads at its places, the pointer's and the point a click fixes
    /// (decision 139): one its operation's manifest lists as taking places, by its id,
    /// which [`crate::check::accept`] holds it to, the Tone Equalizer's `mask_at`. A mode
    /// that reads takes [`Gesture::Click`] alone as its fixed place, and no secondary
    /// press ([`ProcessingDefinition::check`]); its cursor is in the Pick group. None for one that reads nothing, as Freehand rotation and Crop's frame.
    pub reads: Option<&'static str>,
    /// Whether it takes the scroll over the photo, and ↑ ↓ on its fixed place, as the
    /// gesture that raises or lowers what it reads there (decision 139): the Tone
    /// equalizer's Adjust on the photo. False for every other, where the scroll pans.
    pub scroll: bool,
}

/// One of the tool's photo modes, of either kind it declares (decision 124;
/// [`ProcessingDefinition::photo_modes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoModeDef {
    /// A picker, of the Pick kind.
    Pick(&'static Picker),
    Adjust(&'static AdjustDef),
}

impl PhotoModeDef {
    pub fn id(&self) -> &'static str {
        match self {
            PhotoModeDef::Pick(picker) => picker.id,
            PhotoModeDef::Adjust(adjust) => adjust.id,
        }
    }

    /// The operation it reads or puts on the photo.
    pub fn operation(&self) -> &'static str {
        match self {
            PhotoModeDef::Pick(picker) => picker.operation,
            PhotoModeDef::Adjust(adjust) => adjust.operation,
        }
    }
}

impl OpensIn {
    /// The view's id, as a definition's error names it.
    pub const fn id(self) -> &'static str {
        match self {
            OpensIn::Sliders => "sliders",
            OpensIn::Second => "second",
        }
    }
}

impl ProcessingDefinition {
    /// Whether the tab `tab` offers the Show as switch ([`Self::show_as`]).
    pub fn shows_as(&self, tab: &str) -> bool {
        self.show_as.iter().any(|offered| offered.tab == tab)
    }

    /// Whether the tool's tabs with two views open in their sliders while the app's view
    /// preference holds nothing for it: as the first tab [`Self::show_as`] lists opens,
    /// sliders where it lists none.
    pub fn opens_in_sliders(&self) -> bool {
        (self.show_as.first()).is_none_or(|offered| offered.opens_in == OpensIn::Sliders)
    }

    /// Whether the tool is on by default (decision 115): neither switched nor always on,
    /// one darktable has on for a new photo, or its workflow turns on, with an on/off
    /// button. Off, its operations are left out of the plan.
    pub fn on_by_default(&self) -> bool {
        !self.switched && !self.always_on
    }

    pub fn control(&self, id: &str) -> Option<&Control> {
        self.controls.iter().find(|control| control.id == id)
    }

    /// Whether its auto adjust excludes `tool`'s ([`Self::auto_adjust_excludes`]).
    pub fn excludes(&self, tool: &str) -> bool {
        (self.auto_adjust_excludes.iter()).any(|excluded| excluded.tool == tool)
    }

    /// What its auto adjust first sets of another tool while its picker, or its compute,
    /// is unavailable for the reason `why` ([`crate::ProcessingTool::unavailable`]): that
    /// tool's id and the hand-back whose reason `why` is ([`HandBack::ends`]). The one rule
    /// the session writes it by and a client draws the wand by: there the picker's reason
    /// does not stop the auto adjust. None where nothing is handed back for `why`.
    pub fn hand_back(&self, why: Option<&str>) -> Option<(&'static str, &HandBack)> {
        let why = why?;
        (self.auto_adjust_excludes.iter()).find_map(|excluded| {
            let hand_back = excluded.hand_back.as_ref()?;
            (hand_back.ends == why).then_some((excluded.tool, hand_back))
        })
    }

    /// What a follow write may set `control` to while following it ([`Followed::rewrite`]):
    /// [`Rewrite::Never`] where it is not listed.
    pub fn rewrite(&self, control: &str) -> Rewrite {
        (self.followed.iter())
            .find(|f| f.control == control)
            .map_or(Rewrite::Never, |f| f.rewrite)
    }

    /// The fallback of the followed choice `control` ([`Rewrite::Fallback`]) as the value
    /// a follow write sets: `None` where it has none.
    pub fn fallback(&self, control: &str) -> Option<ControlValue> {
        let Rewrite::Fallback(fallback) = self.rewrite(control) else {
            return None;
        };
        let ControlKind::Choice { options, .. } = self.control(control)?.kind else {
            return None;
        };
        let at = options.iter().position(|o| *o == fallback)?;
        Some(ControlValue::Choice(at as u32))
    }

    /// Whether a follow write may set `control` to `value` while following that control
    /// ([`Followed::rewrite`]; decision 126): to its fallback, or to any value where it
    /// is listed [`Rewrite::Any`].
    pub fn may_rewrite(&self, control: &str, value: &ControlValue) -> bool {
        self.rewrite(control) == Rewrite::Any || self.fallback(control).as_ref() == Some(value)
    }

    pub fn preset(&self, id: &str) -> Option<&PresetRow> {
        self.preset_rows.iter().find(|preset| preset.id == id)
    }

    pub fn view(&self, id: &str) -> Option<&'static View> {
        self.views.iter().find(|view| view.id == id)
    }

    pub fn picker(&self, id: &str) -> Option<&'static Picker> {
        self.pickers.iter().find(|picker| picker.id == id)
    }

    pub fn adjust_mode(&self, id: &str) -> Option<&'static AdjustDef> {
        self.adjust.iter().find(|adjust| adjust.id == id)
    }

    /// Its photo modes of both kinds (decision 124): its pickers, then its Adjust photo
    /// modes.
    pub fn photo_modes(&self) -> impl Iterator<Item = PhotoModeDef> {
        (self.pickers.iter().map(PhotoModeDef::Pick))
            .chain(self.adjust.iter().map(PhotoModeDef::Adjust))
    }

    pub fn photo_mode(&self, id: &str) -> Option<PhotoModeDef> {
        self.photo_modes().find(|mode| mode.id() == id)
    }

    /// The fields of its lines of fields ([`Row::Fields`]), in the rows' order.
    pub fn fields(&self) -> impl Iterator<Item = &'static Field> {
        self.rows()
            .filter_map(|row| match row {
                Row::Fields(fields) => Some(fields.fields),
                _ => None,
            })
            .flatten()
    }

    /// The values its lines of fields work out ([`FieldOf::Worked`]), by their ids, in the
    /// rows' order.
    pub fn worked(&self) -> impl Iterator<Item = &'static str> {
        self.fields().filter_map(|field| field.of.worked())
    }

    /// The readouts of its lines ([`Row::Line`]), in the rows' order.
    pub fn readouts(&self) -> impl Iterator<Item = &'static ReadoutDef> {
        self.rows().flat_map(|row| match row {
            Row::Line { readouts, .. } => *readouts,
            _ => &[],
        })
    }

    /// The readouts of its lines its tool computes from its values, which go out with its
    /// state: every one but those of a photo mode's reading ([`ReadoutDef::mode`]).
    pub fn value_readouts(&self) -> impl Iterator<Item = &'static ReadoutDef> {
        self.readouts().filter(|readout| readout.mode.is_none())
    }

    /// The readouts of its lines that show the reading of its photo mode `mode` (decision
    /// 139), which go out with that photo mode's reading.
    pub fn mode_readouts(&self, mode: &str) -> impl Iterator<Item = &'static ReadoutDef> {
        self.readouts()
            .filter(move |readout| readout.mode == Some(mode))
    }

    /// The coordinate called `id`: its view, and its place among the view's coordinates.
    pub fn coordinate(&self, id: &str) -> Option<(&'static View, usize)> {
        self.views.iter().find_map(|view| {
            let at = view.coordinates.iter().position(|c| c.id == id)?;
            Some((view, at))
        })
    }

    /// A number control's range as the definition gives it (decision 30): its range and
    /// step, and the soft range of the first slider row showing it, else that row's hard
    /// range, else its range, so its track. `None` for a control that is no number, or
    /// that the tool lacks.
    pub fn range(&self, control: &str) -> Option<Range> {
        let ControlKind::Number { min, max, step, .. } = self.control(control)?.kind else {
            return None;
        };
        let soft = self.rows().find_map(|row| match row {
            Row::Slider(slider) if slider.control == control => Some(slider.soft.or(slider.hard)),
            _ => None,
        });
        Some(Range {
            min,
            max,
            soft: soft.flatten().unwrap_or((min, max)),
            step,
        })
    }

    /// Every control at the definition's default.
    pub fn defaults(&self) -> Controls {
        let mut defaults = Controls::new();
        for control in self.controls {
            defaults.set(control.id, control.default());
        }
        defaults
    }

    /// Every computed value, in the panel's order, with whether it shows while the controls
    /// hold `values`: each mode it is in holding one of the values it shows for, as
    /// [`Control::text`] writes them. A computed value's row ([`Row::Computed`]) is its own;
    /// a line of fields' lists are cut to what operations compute
    /// ([`super::FieldList::reads`]), each reported once, where its first reader is, shown
    /// wherever any of its readers is, with no unit and no decimals.
    pub fn computed(&self, values: &Controls) -> Vec<(Computed, bool)> {
        let mut found: Vec<(Computed, bool)> = Vec::new();
        for placed in self.placed() {
            let shown = placed.at.modes.iter().all(|(control, is)| {
                let text = self
                    .control(control)
                    .zip(values.get(control))
                    .map(|(control, value)| control.text(value));
                text.is_some_and(|text| is.contains(&text.as_str()))
            });
            let reads: Vec<Computed> = match placed.row {
                Row::Computed(computed) => vec![*computed],
                Row::Fields(fields) => (fields.fields.iter())
                    .filter_map(|field| field.of.list())
                    .flat_map(|list| list.reads)
                    .map(|read| Computed {
                        id: read.id,
                        operation: read.operation,
                        unit: None,
                        decimals: 0,
                    })
                    .collect(),
                _ => continue,
            };
            for read in reads {
                match found.iter_mut().find(|(known, _)| known.id == read.id) {
                    Some((_, was)) => *was |= shown,
                    None => found.push((read, shown)),
                }
            }
        }
        found
    }

    /// Every row in the order the panel lists them, each before the rows inside it: those
    /// before every tab's, the tabs', then those after, with the rows of groups and modes.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.placed().into_iter().map(|placed| placed.row)
    }

    /// The ids of its built `Compute` end items (decision 107), at a line's end, a slider's or
    /// a group's header's, and of the compute its auto adjust names (decision 147), each run
    /// by the session through [`crate::ProcessingTool::apply`].
    pub fn computes(&self) -> impl Iterator<Item = &'static str> {
        let wand = match self.auto_adjust {
            Some(AutoAdjust::Compute(id)) => Some(id),
            _ => None,
        };
        (self.rows().flat_map(Row::end))
            .filter_map(End::compute)
            .filter(|compute| !compute.unported)
            .map(|compute| compute.id)
            .chain(wand)
    }

    /// What its `Compute` end item `compute` reads of what operations compute
    /// ([`ComputeEnd::computed`]); none for a compute no end item names, as an auto
    /// adjust's own.
    pub fn computed_by(&self, compute: &str) -> &'static [ComputedRead] {
        (self.rows().flat_map(Row::end))
            .filter_map(End::compute)
            .find(|end| end.id == compute)
            .map_or(&[], |end| end.computed)
    }

    /// Its `View` end items (decision 107), at a line's end, a slider's or a group's header,
    /// in the page's order, each a view the session's `ShowView` turns on.
    pub fn views_shown(&self) -> impl Iterator<Item = ViewEnd> {
        self.rows()
            .flat_map(Row::end)
            .filter_map(End::view)
            .copied()
    }

    /// Its `View` end item `id` ([`Self::views_shown`]).
    pub fn view_shown(&self, id: &str) -> Option<ViewEnd> {
        self.views_shown().find(|view| view.id == id)
    }

    /// Every row, as [`Self::rows`], with where it shows: its tab, its group, its modes.
    pub(super) fn placed(&self) -> Vec<Placed<'_>> {
        self.tool.placed()
    }

    /// Whether a slider of its page reads other words while the photo is turned a quarter
    /// after the tool ([`super::Slider::turned`]): the one tool whose state says whether it
    /// is (`ToolState::turned`), as Rotate and Perspective's lens shifts.
    pub fn follows_turn(&self) -> bool {
        self.rows()
            .any(|row| matches!(row, Row::Slider(slider) if slider.turned))
    }

    /// Every action at its rows' ends, in the page's order (decision 107).
    pub fn action_ends(&self) -> impl Iterator<Item = &ActionEnd> {
        self.rows()
            .flat_map(|row| row.end().iter().filter_map(End::action))
    }

    /// Every warning at its sliders' ends (decision 107) and on its warning lines
    /// ([`LineStart::Warning`]), in the page's order.
    pub fn warnings(&self) -> Vec<&'static str> {
        (self.rows())
            .flat_map(|row| {
                let lines = match row {
                    Row::Line {
                        start: LineStart::Warning(ids),
                        ..
                    } => ids,
                    _ => &[][..],
                };
                (lines.iter().copied()).chain(row.end().iter().filter_map(End::warning))
            })
            .collect()
    }

    /// Every warning on a warning line ([`LineStart::Warning`]), in the page's order, a
    /// slider's end warning left out.
    pub fn warning_lines(&self) -> Vec<&'static str> {
        (self.rows())
            .filter_map(|row| match row {
                Row::Line {
                    start: LineStart::Warning(ids),
                    ..
                } => Some(*ids),
                _ => None,
            })
            .flatten()
            .copied()
            .collect()
    }

    /// Every action of the tool with whether it is not ported, in the page's order: each
    /// action at its rows' ends, a menu button's own and then each of its menu's, which is
    /// as ported as its button, and each compute (decision 107).
    pub fn action_ids(&self) -> Vec<(&'static str, bool)> {
        let mut ids = Vec::new();
        for end in self.rows().flat_map(Row::end) {
            if let Some(end) = end.action() {
                ids.push((end.id, end.unported));
                ids.extend(end.menu.iter().map(|item| (*item, end.unported)));
            }
            if let Some(end) = end.compute() {
                ids.push((end.id, end.unported));
            }
        }
        ids
    }

    /// The facts the action `id`, at a row's end or in a menu, reads ([`ActionEnd::reads`]).
    pub fn reads(&self, id: &str) -> &'static [Published] {
        let found = self
            .action_ends()
            .find(|end| end.id == id || end.menu.contains(&id));
        found.map_or(&[], |end| end.reads)
    }

    /// The tool's actions that run, with whether each is not ported, in the page's order:
    /// each action at its rows' ends with no menu, each item of a menu in its button's
    /// place, the button running nothing, and each compute (decision 107).
    pub fn own_actions(&self) -> Vec<(&'static str, bool)> {
        let mut ids = Vec::new();
        for end in self.rows().flat_map(Row::end) {
            if let Some(end) = end.action() {
                match end.menu {
                    [] => ids.push((end.id, end.unported)),
                    items => ids.extend(items.iter().map(|item| (*item, end.unported))),
                }
            }
            if let Some(end) = end.compute() {
                ids.push((end.id, end.unported));
            }
        }
        ids
    }

    /// Whether a slider of the tool is a temperature the person's Temperature Scale places
    /// along its track ([`Curve::Temperature`]): the tool then has the actions
    /// [`TemperatureScale::IDS`] for its menus to name, checked as the preference is.
    pub fn has_temperature_scale(&self) -> bool {
        self.rows().any(
            |row| matches!(row, Row::Slider(slider) if matches!(slider.curve, Curve::Temperature)),
        )
    }

    /// The options of the tool's choice setting `id` ([`Row::Setting`]), if it has one.
    pub fn choice_setting(&self, id: &str) -> Option<&'static [&'static str]> {
        self.rows().find_map(|row| match row {
            Row::Setting(SettingRow {
                id: found,
                kind: ControlKind::Choice { options, .. },
                ..
            }) if *found == id => Some(*options),
            _ => None,
        })
    }
}
