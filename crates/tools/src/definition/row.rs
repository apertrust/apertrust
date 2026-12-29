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

//! The rows of a tool's page: what a tab shows and how.

use super::{
    ChoiceStyle, DefinitionError, Field, Fields, OpensIn, Published, SettingRow, ShowAsTab, Slider,
    Unit, Widget,
};
#[cfg(doc)]
use super::{Control, FieldOf, MOST_IN_SUBMENU, PresetRow, ProcessingDefinition};

/// One tab of the panel. A titled tab with no rows has nothing behind it yet: the panel
/// draws it disabled, as an action that cannot run is, saying it is to come.
#[derive(Debug)]
pub struct Tab {
    /// The tab's id, for its title; `None` for a tool's only tab, which draws no tab
    /// strip.
    pub id: Option<&'static str>,
    pub rows: &'static [Row],
}

impl Tab {
    /// The name [`ProcessingDefinition::show_as`] gives the tab: its id, or
    /// [`ShowAsTab::UNTITLED`] for a tool's only tab.
    pub const fn show_as_name(&self) -> &'static str {
        match self.id {
            Some(id) => id,
            None => ShowAsTab::UNTITLED,
        }
    }
}

/// How a tab shows one control, a group of rows, plain or collapsible, rows darktable shows
/// only in some modes, a preset row, a lossless view's coordinate, one of darktable's settings
/// for the tool, or a line of pickers or actions. Each control is in exactly one row, or in one
/// row per mode where darktable labels it differently by mode ([`Slider::label`]) or shows
/// it under conditions one [`Row::When`] cannot join, as highlight reconstruction's Noise
/// level, or only in the rows of the views covering it; each coordinate is in one row at
/// most, and each picker in exactly one place: one row, or a drawn preset row's option
/// that turns it on ([`PresetRow::pickers`]).
#[derive(Debug, Clone)]
pub enum Row {
    Slider(Slider),
    /// A choice control, as a list or as segments. Only a list draws an option disabled,
    /// so a choice with unported options is a list.
    Choice {
        control: &'static str,
        style: ChoiceStyle,
        /// Its end items, after the option (decision 107); none until a choice's are
        /// drawn ([`DefinitionError::EndNotDrawn`]).
        end: &'static [End],
    },
    /// A text control whose names the session lists on request, as Lens correction's Camera
    /// model and Lens model (decision 171): a Blended row showing the name the control holds
    /// and a searchable list of the names the operation gives for it
    /// ([`apertrust_plugin::Operation::text_choices`]), the matches for the photo first and
    /// then every maker. The control is a text control the mapping binds as it is
    /// ([`crate::mapping::Map::Same`]). Choosing a name writes it, with the follow writes the operation gives
    /// ([`apertrust_plugin::Operation::text_chosen`]), in one change. The row holds no names:
    /// a client asks the session for them as the list opens.
    ///
    /// `not_found` and `not_detected` are ids of the operation's notes
    /// (`ToolState::notes` of the session): the name is not in the database, and the photo
    /// gives none. While the first is on the row's marker is hollow and its tooltip says so;
    /// while the second is on the row reads "Not detected" over its own words. Both are the
    /// tool's words ([`crate::messages::lens_list`]).
    LensList {
        control: &'static str,
        not_found: &'static str,
        not_detected: &'static str,
    },
    /// A boolean control.
    Toggle {
        control: &'static str,
        /// Its end items, after the switch (decision 107), as AgX's Reverse all takes Set
        /// from above.
        end: &'static [End],
    },
    /// A boolean control drawn the other way round: on while the control is off, as AgX's
    /// Colour adjustments shows darktable's disable adjustments. The edit stores the
    /// control as it is, so `true` is a toggle drawn off; a press writes the opposite of
    /// what it shows. In every other way a [`Row::Toggle`].
    InvertedToggle {
        control: &'static str,
        end: &'static [End],
    },
    /// A titled set of rows, darktable's section label or its collapsible section
    /// (decision 100): a [`Group`] of either kind, holding its rows.
    Group(Group),
    /// Rows darktable shows only while another control of the tool, a choice or a
    /// toggle, holds one of the values `is` names as that control writes them
    /// ([`Control::text`]): option ids, or `true` or `false`. Otherwise they are hidden,
    /// which a control that merely cannot act never is (decision 30). The control is
    /// shown wherever they are, or on another tab outside any group or mode.
    When {
        control: &'static str,
        is: &'static [&'static str],
        rows: &'static [Row],
    },
    /// Rows shown only while the tool's tab `tab` (a titled [`Tab::id`]) is chosen, among
    /// the rows outside its notebook, as darktable's `gui_changed` shows the Colour
    /// equalizer's Curve smoothing on its Hue tab alone. Otherwise they are hidden, as
    /// [`Row::When`]'s are. Its rows hold no control that rows elsewhere show, but rows
    /// shown on another tab or while another tab is chosen (decision 140).
    WhenTab {
        tab: &'static str,
        rows: &'static [Row],
    },
    /// Rows shown only while the tool's tab shows the view `view`, among a tab that offers
    /// Show as ([`ProcessingDefinition::show_as`]): the sliders or the second view, as the
    /// Tone Equalizer's Zone and Change, which report what its graph marks, show in the
    /// graph alone. Otherwise they are hidden, as [`Row::When`]'s are. A control may sit in
    /// the rows of each view, and a photo mode's end item, as its button, is declared once in
    /// each view ([`ProcessingDefinition::check`]).
    WhenView {
        view: OpensIn,
        rows: &'static [Row],
    },
    /// Rows shown while one of the tool's choice settings ([`Row::Setting`]) holds one of
    /// the options `is` names, as [`Row::When`] shows rows for a control's values, as
    /// Exposure's Lightness shows under Picker target while Lightness is chosen
    /// (decision 88). A setting is no control: what it holds is the app's, never the
    /// edit's, so these rows hold no control either, only settings and rows of no
    /// control. The setting shows wherever they do.
    WhenSetting {
        setting: &'static str,
        is: &'static [&'static str],
        rows: &'static [Row],
    },
    /// A widget from the design system's closed registry, with the controls it edits. The
    /// equalizer, over controls that have rows of their own, is a second view of them, the
    /// tone equalizer's graph of its bands (decision 2), and stores nothing of its own;
    /// no other widget may be a second row, until one needs it.
    Custom {
        widget: Widget,
        controls: &'static [&'static str],
    },
    /// A preset row of [`ProcessingDefinition::preset_rows`], by its id. It shows no
    /// control of its own: each of its options writes several. It is a list: segments
    /// cannot draw an option the photo cannot have, nor Custom, yet, so
    /// [`ProcessingDefinition::check`] refuses them.
    Preset {
        preset: &'static str,
        style: ChoiceStyle,
        /// Its end items, drawn as a choice row's (decision 107), as Crop's Aspect ends
        /// with the frame's way up.
        end: &'static [End],
    },
    /// One of darktable's own settings for the tool, which darktable keeps in its
    /// darktablerc and never in an edit: the colour checker's chart
    /// (decision 29; `docs/tools/README.md`, rule 12). It is no control: an app setting
    /// that comes with what uses it, never stored with the photo. Until that is built the
    /// panel draws it disabled at darktable's default, so the page reads as darktable's and
    /// shows what is missing.
    Setting(SettingRow),
    /// Two or three compact fields on one line, sharing its width, with no label of its
    /// own (decision 107), as Export's `[w] × [h] px`: below the width its fields need, it
    /// folds into one labelled row each. A utility's fields are its settings, by their
    /// keys; a processing tool's are number controls ([`FieldOf::Control`]), as Lens
    /// correction's `[50] mm f/ [5.6] [1000] m`, or values it works out
    /// ([`FieldOf::Worked`]), as Crop's Size, [`ProcessingDefinition::check`] refusing its
    /// settings' ([`DefinitionError::Fields`]). Its controls are the ones its fields show
    /// ([`Fields::controls`]), each in no other row.
    Fields(Fields),
    /// One line, darktable's widgets packed in a box (decision 107): a start, a readout in
    /// the label's place, and end items, of any shape:
    ///
    /// - pickers after a label or a readout, as AgX's Auto tune levels and Colour
    ///   calibration's CCT, the illuminant's colour and its picker;
    /// - a control's label, double-clicked to reset it, as darktable's reset label, with
    ///   icon actions after it that write the control from its value
    ///   ([`crate::ProcessingTool::action`]), as orientation's rotate and flip, the control
    ///   shown only here;
    /// - a line with no start and no readout whose one item is a text action, drawn at the
    ///   line's start as a button of its own.
    ///
    /// A click on an action is one change, one `SetControls` of the controls it writes; one
    /// not ported is drawn disabled, so the page reads as darktable's and shows what is
    /// missing. It is no control, but for a control at its start. An action writes the
    /// tool's controls and is never stored (`docs/tools/README.md`, rule 10).
    Line {
        start: LineStart,
        /// Texts and a swatch the tool computes ([`crate::ProcessingTool::readout`]), at the
        /// row's start in place of a label, each at a fixed place as wide as its widest text
        /// and number, so the one after it never moves: Colour Calibration's one, its
        /// swatch a square before the text in a line of pickers and filling the row up to
        /// the end items in any other, and the Tone Equalizer's Zone and Change of its
        /// photo mode's reading ([`ReadoutDef::mode`], decision 139).
        readouts: &'static [ReadoutDef],
        end: &'static [End],
    },
    /// A computed value: a number the tool's operation computes from the photo for the
    /// panel, darktable's label beside a value it fills in as the image renders, as
    /// Exposure's "computed EC" (decision 87). One line, its label at the start and the
    /// value at the end, read-only. It is no control; its value comes from the session with
    /// the tool's state (`ToolState::computed`), none while the operation computes none.
    Computed(Computed),
    /// A reference kept across photos (decision 88), as Exposure's under Picker target's
    /// Reference: one line, its label the picker's, the reference's patch, its values and the
    /// name of the photo it was measured on, the picker that measures it, and ⋯ with Clear
    /// Reference and Set Reference from an Area; its words are shared
    /// ([`crate::messages::REFERENCE`]). The picker writes no control: its pick hands
    /// `values` back ([`crate::pick::Shown::settings`]), and the client keeps them with the
    /// open photo's path as `photo`. `values` is the area's L alone, as Exposure's, or its L,
    /// h and c in that order, as Colour Calibration's. All are settings of the tool, set and
    /// cleared together, optional, numbers and a text, which no other row shows. It is no
    /// control.
    Reference {
        picker: &'static str,
        values: &'static [&'static str],
        photo: &'static str,
    },
    /// What went wrong with the last pick of a picker that writes controls (decision 88),
    /// a warning line for each warning the pick gave ([`crate::pick::Shown::warnings`]),
    /// the clipped one first; nothing before a pick, nor after one that went well. Its
    /// words are shared ([`crate::messages::PICK_WARNINGS`]) but for the picker's own on a
    /// black moved ([`crate::messages::short_black`]). It is no control.
    PickWarnings {
        picker: &'static str,
    },
    /// A read-only fact of a utility (decision 110), as the Metadata tool's rows: a label and
    /// its value, which the utility gives, with its words `tool-<tool>-fact-<id>-label`,
    /// `-tag` and `-none` ([`crate::messages::fact_words`]). It is no control and edits
    /// nothing: [`ProcessingDefinition::check`] refuses it, and a utility holds each fact id
    /// once among its facts.
    Fact(Fact),
    /// An editable field of a utility (decision 110), as the Metadata tool's Title: a label
    /// and a well holding the photo's value, which writes library data, never the edit, its
    /// words `tool-<tool>-field-<id>-label` and `-tag` ([`crate::messages::field_words`]).
    /// It is no control: [`ProcessingDefinition::check`] refuses it, and a utility holds each
    /// row id once among its facts and fields.
    Field(FieldRow),
}

/// A [`Row::Field`]: its id, the field it edits by its property's qualified name, as
/// `apertrust_library::fields::FIELDS` gives it (`dc:title`), or `apertrust:name` for the
/// copy's name, and whether it shows until the person hides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldRow {
    pub id: &'static str,
    pub field: &'static str,
    pub shown: bool,
}

/// A [`Row::Fact`]: its id, whether it shows until the person hides it, where its value is
/// cut when it is too long, and the item at its end, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fact {
    pub id: &'static str,
    pub shown: bool,
    pub cut: Cut,
    pub end: Option<FactEnd>,
}

/// Where a fact's value too long for its row is cut with …: in its middle, a path or a file
/// name, its extension kept; or at its end, a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Middle,
    End,
}

/// The item at a fact's end, an icon button its utility carries out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactEnd {
    /// Show in Finder (Explorer, Files): the photo's file in the platform's file manager,
    /// or the folder several photos share.
    ShowInFolder,
}

/// A readout at a line's start ([`Row::Line::readouts`]): a text the tool computes, one of
/// several by what they describe, with a number, and a swatch of a colour they give, as
/// darktable's "CCT: 5003 K (daylight)" beside the illuminant's colour
/// (`channelmixerrgb.c:4884-4903`). Its id is unique among the tool's readouts. Each text's
/// words are `tool-<tool>-readout-<id>-<text>`, its number the variable `$value`, and its
/// tooltip `-promise` after them; the swatch's tooltip is `tool-<tool>-readout-<id>-swatch`
/// ([`crate::messages::readout`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadoutDef {
    pub id: &'static str,
    /// Its texts' ids, snake_case, one of which the tool gives ([`crate::pick::Readout`]).
    pub texts: &'static [&'static str],
    /// Decimals its number shows.
    pub decimals: u8,
    /// Whether a swatch follows the text.
    pub swatch: bool,
    /// The tool's reading Adjust photo mode whose reading it shows, at the place shown
    /// (decision 139), as the Tone Equalizer's Zone and Change; `None` for one the tool
    /// computes from its values alone, which goes out with its state. One of a mode has
    /// the text [`ReadoutDef::NONE`], its dash, which a client shows while the mode is off
    /// or nothing is read. While the pointer is over the tool's band graph, mode on or
    /// off, the app has the tool read the zone there instead, as a point's reading.
    pub mode: Option<&'static str>,
}

impl ReadoutDef {
    /// The text of a readout of a mode's reading while nothing is read: a dash, darktable's
    /// "? EV" (decision 139).
    pub const NONE: &'static str = "none";
}

/// A titled set of rows inside a tool's tab (decision 100), of one of three kinds:
/// darktable's section label, a plain group, its collapsible section, a collapsible group,
/// and an options group, a collapsible one a processing tool marks as one of its own
/// settings. All hold their rows, so changing a group's kind is a one-word change to its
/// `kind`. A plain group may sit inside a collapsible or an options group; a collapsible or
/// options group never sits inside another group, and a plain group never inside a plain
/// one. In each tab the options groups come last. Its id is unique among the tool's groups
/// of every kind and its lines of pickers' labels; its title is a message its id and kind
/// imply ([`crate::messages::group_title`]).
///
/// A collapsible or options group may carry buttons at its header's right end, declared as a
/// line's are (`ends`, decision 107): a [`ComputeEnd`], a wand fitting the group's options to
/// the photo, a [`ViewEnd`], or a one-shot picker ([`crate::definition::Picker::once`]), a
/// wand reading the whole photo. Every group is declared with `..Group::NONE`, which holds no
/// ends.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    pub id: &'static str,
    pub kind: GroupKind,
    pub rows: &'static [Row],
    /// The header's buttons, left to right: only [`End::Compute`], [`End::View`] and an
    /// [`End::Picker`] of a one-shot picker, and none on a plain group, whose title is no
    /// button ([`DefinitionError::GroupEnd`]).
    pub ends: &'static [End],
}

/// A [`Group`]'s kind (decision 100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// darktable's section label: a title over its rows, always open, with no chevron. It
    /// has rows.
    Plain,
    /// darktable's collapsible section (decision 29): its title with a chevron, its rows
    /// under it, closed at first, its open state the app's. One with no rows has nothing
    /// behind it yet, as AgX's Show curve until a read-only graph row exists: the panel
    /// draws it disabled, closed, as a titled tab with no rows is, saying it is to come.
    Collapsible,
    /// A collapsible group in every way, which a processing tool declares for the rows that
    /// change how it computes rather than what it does to the photo, named by what it
    /// holds: the panel draws a mark before its title, and the tool's check keeps it
    /// last in its tab, with any other options groups. Its title is a collapsible group's.
    Options,
}

impl Group {
    /// A group with no buttons, whose other fields a declaration gives
    /// (`Group { id, kind, rows, ..Group::NONE }`), so a group with none declares none.
    pub const NONE: Group = Group {
        id: "",
        kind: GroupKind::Plain,
        rows: &[],
        ends: &[],
    };

    /// The plain group among `rows`, a tab's, holding a slider of each of `wheel`'s
    /// controls, a colour wheel's Luminance, Hue and Chroma: the group the colour wheels'
    /// view shows under them while the wheel is selected ([`Widget::ColourWheels`],
    /// decision 138).
    pub fn wheel(rows: &'static [Row], wheel: &[&str]) -> Option<&'static Group> {
        rows.iter().find_map(|row| match row {
            Row::Group(group)
                if group.kind == GroupKind::Plain
                    && wheel.iter().all(|control| {
                        (group.rows.iter()).any(
                            |row| matches!(row, Row::Slider(slider) if slider.control == *control),
                        )
                    }) =>
            {
                Some(group)
            }
            _ => None,
        })
    }

    /// Whether the group holds together (decision 100): a plain one with rows, and no group
    /// inside it that cannot be there, any group in a plain one and a collapsible or options
    /// one in a collapsible or options one.
    pub(crate) fn check(&self) -> Result<(), DefinitionError> {
        if self.kind == GroupKind::Plain && self.rows.is_empty() {
            return Err(DefinitionError::EmptyGroup(self.id));
        }
        match misplaced(self.kind, self.rows) {
            Some(inner) => Err(DefinitionError::GroupInGroup(inner)),
            None => Ok(()),
        }
    }
}

/// The first group among `rows` or inside them that cannot sit in a group of `kind`.
fn misplaced(kind: GroupKind, rows: &[Row]) -> Option<&'static str> {
    rows.iter().find_map(|row| match row {
        Row::Group(inner) if kind == GroupKind::Plain || inner.kind != GroupKind::Plain => {
            Some(inner.id)
        }
        _ => misplaced(kind, row.rows()),
    })
}

/// A [`Row::Computed`]: its id, unique among the tool's computed values, whose words are
/// `tool-<tool>-computed-<id>-label` and `-promise`, the operation that computes it
/// ([`apertrust_plugin::Operation::computed`], asked with the same id), one whose
/// parameters the tool owns, and how its value shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Computed {
    pub id: &'static str,
    pub operation: &'static str,
    pub unit: Option<Unit>,
    /// Decimals the value shows.
    pub decimals: u8,
}

/// What starts a [`Row::Line`] (decision 107).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStart {
    None,
    /// A plain group's words, by its id, unique among the tool's groups: its words are
    /// [`crate::messages::group`]'s.
    Label(&'static str),
    /// A control, its label darktable's reset label, double-clicked to reset it.
    Control(&'static str),
    /// A warning line (decision 27): the warning sign and the words of the first of these
    /// warnings the tool's check reports on ([`crate::ProcessingTool::warning`]), the line
    /// hidden while none is, as White Balance's doubled state's under Tint. Each id
    /// snake_case and unique among the tool's warnings, its words
    /// `tool-<tool>-warning-<id>` and its tooltip `-promise`
    /// ([`crate::messages::line_warning`]).
    Warning(&'static [&'static str]),
    /// The Input and Output of the point at hand on the tab's curve row (`Widget::Curve`)
    /// above it, as Curves' line of pickers starts: the point dragged or under the
    /// pointer, else the one chosen, a dash with neither, each label at a fixed place and
    /// its value in a fixed box (`docs/tools/curves.md`, Under the curve). Its words are
    /// the app's, `curve-readout-input` and `-output`.
    CurveReadout,
    /// Nothing at the start; the end items, all pickers, are spread across the whole line,
    /// the first at its left edge, the last at its right and any others evenly between,
    /// each its label then its button, as Levels' Black, Grey and White under the graph
    /// (`docs/tools/levels.md`, The pickers). Each picker's label is its words'
    /// (`tool-<tool>-picker-<picker>-label`).
    Spread,
}

/// What sits at a row's end (decision 107), a closed list; the next steps add the other
/// kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// A picker of [`ProcessingDefinition::pickers`], its button turning it on and off.
    Picker(&'static str),
    /// One of the tool's actions, [`crate::ProcessingTool::action`].
    Action(ActionEnd),
    /// A read-only warning sign, shown while the tool's check reports it
    /// ([`crate::ProcessingTool::warning`]), as AgX's toe and shoulder power quads: on a
    /// slider's end alone, its id snake_case and unique among the tool's warnings, its
    /// message `tool-<tool>-warning-<id>` ([`crate::messages::warning`]).
    Warning(&'static str),
    /// One of the tool's Adjust photo modes, its button turning it on and off, lit while it
    /// is on (decisions 107 and 124), as Rotate and Perspective's Freehand rotation, on a slider's
    /// end. One on a line is still drawn as coming later (#526).
    Mode(ModeEnd),
    /// Show Tool: a text button showing another tool by its id, its section opened and
    /// scrolled to, as Colour Calibration's doubled state's warning shows White Balance,
    /// where it is fixed (decision 27). On a line's end; its words
    /// `tool-<tool>-show-<tool shown>-label`, `-full` and `-promise`
    /// ([`crate::messages::show`]).
    Show(&'static str),
    /// A result the tool's operation computes from the photo, which the tool writes as one
    /// change (decision 107), as Rotate and Perspective's Auto: on a line's end, or a wand at
    /// a collapsible or options group's header, fitting the group's options to the photo
    /// ([`Group::ends`]). An action
    /// of the tool's ([`crate::ProcessingDefinition::own_actions`]), `tool-<tool>-<id>` in
    /// the registry, its words an action's.
    Compute(ComputeEnd),
    /// Shows on the photo, in place of the render, what a control of the tool acts on
    /// (decision 107, rule 6), as the tone equalizer's Show zones: view state, never
    /// stored, one across the edit, turned on and off by the session's `ShowView`. On a
    /// line's end an eye, on a slider's its quad, as Colour Balance's Show eyes, at a
    /// collapsible or options group's header an eye too ([`Group::ends`]); its words
    /// `tool-<tool>-view-<id>-label`, `-full`, `-promise` and `-shown`, the label on the
    /// photo while it is on ([`crate::messages::view`]).
    View(ViewEnd),
}

/// An [`End::Mode`]: the Adjust photo mode it turns on, by its id, its words its cursor's
/// (`tool-<tool>-cursor-<id>` and `-how`, [`crate::messages::cursor`]), and its icon.
/// Until the tool declares that photo mode ([`ProcessingDefinition::adjust`]) it is
/// unported: drawn disabled, saying it comes in a later version, and
/// [`ProcessingDefinition::check`] refuses one that is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeEnd {
    /// snake_case, unique among the tool's modes, and no cursor's but its photo mode's own.
    pub id: &'static str,
    pub icon: ButtonIcon,
    pub unported: bool,
}

/// An [`End::Compute`]: its id, an action's, its face, and what operations compute that
/// it works out from. Until what it computes is built it is unported, as a [`ModeEnd`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputeEnd {
    /// snake_case, unique among the tool's actions.
    pub id: &'static str,
    pub face: Face,
    pub unported: bool,
    /// The values operations compute (decision 87) that the tool's
    /// [`crate::ProcessingTool::apply`] takes with the readings, each of an operation the
    /// tool owns a parameter of, as Lens Correction's Scale reads lens's
    /// `lensfun_autoscale`: most read none.
    pub computed: &'static [ComputedRead],
}

/// A value an operation computes that a [`ComputeEnd`] reads: its id, which the operation
/// is asked with ([`apertrust_plugin::Operation::computed`]), and the operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputedRead {
    pub id: &'static str,
    pub operation: &'static str,
}

/// An [`End::View`]: the view, by its id, and the operation that shows it in place of its
/// output, one of the tool's own, whose manifest lists the view (`Manifest::views`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewEnd {
    /// snake_case, unique among the tool's views, named by what it shows: `zones`.
    pub id: &'static str,
    pub operation: &'static str,
}

impl End {
    /// The picker's id, the action's, the warning's, the mode's, the compute's, the tool
    /// shown's or the view's.
    pub fn id(&self) -> &'static str {
        match self {
            End::Picker(id)
            | End::Action(ActionEnd { id, .. })
            | End::Warning(id)
            | End::Mode(ModeEnd { id, .. })
            | End::Compute(ComputeEnd { id, .. })
            | End::View(ViewEnd { id, .. })
            | End::Show(id) => id,
        }
    }

    /// The view it shows, if it is a view's.
    pub fn view(&self) -> Option<&ViewEnd> {
        match self {
            End::View(view) => Some(view),
            End::Picker(_)
            | End::Action(_)
            | End::Warning(_)
            | End::Mode(_)
            | End::Compute(_)
            | End::Show(_) => None,
        }
    }

    /// The picker it turns on and off, if it is a picker's.
    pub fn picker(&self) -> Option<&'static str> {
        match self {
            End::Picker(id) => Some(id),
            End::Action(_)
            | End::Warning(_)
            | End::Mode(_)
            | End::Compute(_)
            | End::Show(_)
            | End::View(_) => None,
        }
    }

    /// The action it runs, if it is an action's.
    pub fn action(&self) -> Option<&ActionEnd> {
        match self {
            End::Action(action) => Some(action),
            End::Picker(_)
            | End::Warning(_)
            | End::Mode(_)
            | End::Compute(_)
            | End::Show(_)
            | End::View(_) => None,
        }
    }

    /// The warning it shows, if it is a warning's.
    pub fn warning(&self) -> Option<&'static str> {
        match self {
            End::Warning(id) => Some(id),
            End::Picker(_)
            | End::Action(_)
            | End::Mode(_)
            | End::Compute(_)
            | End::Show(_)
            | End::View(_) => None,
        }
    }

    /// The cursor it chooses, if it is a mode's.
    pub fn mode(&self) -> Option<&ModeEnd> {
        match self {
            End::Mode(mode) => Some(mode),
            End::Picker(_)
            | End::Action(_)
            | End::Warning(_)
            | End::Compute(_)
            | End::Show(_)
            | End::View(_) => None,
        }
    }

    /// What it computes, if it is a compute's.
    pub fn compute(&self) -> Option<&ComputeEnd> {
        match self {
            End::Compute(compute) => Some(compute),
            End::Picker(_)
            | End::Action(_)
            | End::Warning(_)
            | End::Mode(_)
            | End::Show(_)
            | End::View(_) => None,
        }
    }

    /// The tool it shows, if it is a Show Tool's.
    pub fn show(&self) -> Option<&'static str> {
        match self {
            End::Show(tool) => Some(tool),
            End::Picker(_)
            | End::Action(_)
            | End::Warning(_)
            | End::Mode(_)
            | End::Compute(_)
            | End::View(_) => None,
        }
    }
}

/// An [`End::Action`]: one of the tool's actions, whose words are an action's
/// (`tool-<tool>-action-<id>-label`, `-full` and `-promise`), and its face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionEnd {
    /// snake_case, unique among the tool's actions; `tool-<tool>-<id>` in the registry.
    pub id: &'static str,
    pub face: Face,
    /// Empty for a button that runs its action. Otherwise an icon button that opens a menu
    /// of these actions in place of running one, as a line of related
    /// actions offers them: 2 to [`MOST_IN_SUBMENU`],
    /// each one of the tool's own, snake_case and unique among its actions, with an
    /// action's words, its registry action `tool-<tool>-<id>` and its availability, and
    /// none with a menu of its own. The button's words name the menu and it runs nothing,
    /// so it is no registry action.
    pub menu: &'static [&'static str],
    /// The facts other tools publish that it reads, and nothing else of the edit, as AgX's
    /// Read exposure reads Exposure's `effective_exposure`: each a built tool's published
    /// fact (`crates/tools/tests/builtin.rs`). A menu's items read their button's.
    pub reads: &'static [Published],
    /// Drawn disabled and never run until what it runs is built, as [`Control::unported`]
    /// is for a control (decision 29).
    pub unported: bool,
}

/// An action's face: an icon, its label as a text button, or an icon of each of two states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Icon(ButtonIcon),
    Text,
    /// One small button for one action between two states, drawn with the first state's
    /// icon or the second's as the values are in one or the other
    /// ([`crate::ProcessingTool::action_on`]), the first's where they are in neither, as
    /// Crop's frame's way up. A press runs the action whatever the state. Each state has
    /// words of its own ([`crate::messages::action_states`]), the button's name.
    Either(ButtonIcon, ButtonIcon),
    /// No button on the page: the action is run from the tool's ⋯ (`ToolDefinition::menus`),
    /// a shortcut or a script, as AgX's Match Exposure. It sits at the end of the line
    /// whose controls it writes.
    Hidden,
}

/// The design system's icons an action's face can name, a closed registry as [`Widget`]
/// is: darktable's own shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonIcon {
    /// A square with an arrow turning anticlockwise at a bar, |<, in place of darktable's
    /// circular arrow (`dtgtk_cairo_paint_refresh`).
    RotateLeft,
    /// Its mirror image, clockwise, >|.
    RotateRight,
    /// Two triangles pointing away from a vertical axis, Lucide's `carets-from-axis-vertical`.
    FlipHorizontal,
    /// The same from a horizontal axis, Lucide's `carets-from-axis-horizontal`.
    FlipVertical,
    /// A list with a turning arrow: AgX's menu of primaries to start again from.
    PrimariesMenu,
    /// darktable's camera (`dtgtk_cairo_paint_camera`): AgX's Read exposure.
    Camera,
    /// A square with an arrow turning at two opposite corners: Rotate and Perspective's
    /// Freehand rotation, in place of darktable's horizon quad.
    FreehandRotation,
    /// The same with a level line across its middle: Rotate and Perspective's Straighten,
    /// its cursor's icon; its button at the Rotation row's end comes with it (#2131).
    Straighten,
    /// Two converging uprights, two converging levels and a grid's four lines: Rotate and
    /// perspective's structure cursors, Vertical, Horizontal and Rectangle.
    StructureVertical,
    StructureHorizontal,
    StructureRectangle,
    /// A rectangle wider than tall, and one taller than wide: Crop's frame's way up.
    Landscape,
    Portrait,
    /// Two crossing corners: Crop's photo mode, which edits its frame on the photo.
    Crop,
    /// A wand with sparkles: a compute that reads the photo once and writes controls, as the
    /// wand of a tool's auto adjust (decision 143) and of a group's header (decision 100).
    Wand,
    /// An eye: the Tone Equalizer's Show zones, a view of the tool's own on the photo.
    Eye,
    /// The pipette with an up-down arrow: the Tone Equalizer's Adjust on the photo, which
    /// reads the spot under the pointer.
    PickToneEqualizer,
    /// The pipette with a frame's four corners: a picker reading an area, Curves' Area and
    /// Levels' Fit to an area ([`crate::Picker::icon`]).
    PickArea,
}

impl Row {
    /// A slider row as [`Slider::new`] makes it.
    pub const fn slider(control: &'static str) -> Self {
        Row::Slider(Slider::new(control))
    }

    /// A slider row with darktable's soft range ([`Slider::soft`]).
    pub const fn soft_slider(control: &'static str, min: f32, max: f32) -> Self {
        Row::Slider(Slider::new(control).soft(min, max))
    }

    /// The controls the row shows itself, or the coordinate a view's row shows, ids being
    /// unique together; a group's and a mode's are their rows', a line's the control at
    /// its start, a line of fields' the controls of its fields, and a preset row shows none.
    pub fn controls(&self) -> &[&'static str] {
        match self {
            Row::Slider(slider) => std::slice::from_ref(&slider.control),
            Row::Choice { control, .. }
            | Row::LensList { control, .. }
            | Row::Toggle { control, .. }
            | Row::InvertedToggle { control, .. }
            | Row::Line {
                start: LineStart::Control(control),
                ..
            } => std::slice::from_ref(control),
            Row::Group(_)
            | Row::When { .. }
            | Row::WhenTab { .. }
            | Row::WhenView { .. }
            | Row::WhenSetting { .. }
            | Row::Setting(_)
            | Row::Preset { .. }
            | Row::Line { .. }
            | Row::Computed(_)
            | Row::Reference { .. }
            | Row::PickWarnings { .. }
            | Row::Fact(_)
            | Row::Field(_) => &[],
            Row::Fields(fields) => fields.controls,
            Row::Custom { controls, .. } => controls,
        }
    }

    /// The row's end items (decision 107): a slider's one, a line's, a choice's, a
    /// toggle's or a setting's, or the buttons at a group's header's end; none for any other
    /// row.
    pub fn end(&self) -> &[End] {
        match self {
            Row::Slider(slider) => slider.end.as_slice(),
            Row::Group(Group { ends, .. }) => ends,
            Row::Line { end, .. }
            | Row::Choice { end, .. }
            | Row::Preset { end, .. }
            | Row::Toggle { end, .. }
            | Row::InvertedToggle { end, .. }
            | Row::Setting(SettingRow { end, .. }) => end,
            _ => &[],
        }
    }

    /// The pickers the row shows: its end items', or a reference's.
    pub fn pickers(&self) -> impl Iterator<Item = &'static str> + use<> {
        let (one, end): (Option<&'static str>, Vec<&'static str>) = match self {
            Row::Reference { picker, .. } => (Some(picker), Vec::new()),
            _ => (None, self.end().iter().filter_map(End::picker).collect()),
        };
        one.into_iter().chain(end)
    }

    /// The setting rows the row shows itself: a setting row's, or a line of fields' one a
    /// setting's field; none for any other row, a group's and a mode's being their rows'.
    pub fn setting_rows(&self) -> impl Iterator<Item = &SettingRow> {
        let (one, fields): (Option<&SettingRow>, &[Field]) = match self {
            Row::Setting(setting) => (Some(setting), &[]),
            Row::Fields(fields) => (None, fields.fields),
            _ => (None, &[]),
        };
        one.into_iter()
            .chain(fields.iter().filter_map(|field| field.of.setting()))
    }

    /// The rows inside a group or a mode's rows, a control's or a setting's; none for any
    /// other row.
    pub fn rows(&self) -> &'static [Row] {
        match self {
            Row::Group(Group { rows, .. })
            | Row::When { rows, .. }
            | Row::WhenTab { rows, .. }
            | Row::WhenView { rows, .. }
            | Row::WhenSetting { rows, .. } => rows,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests;
