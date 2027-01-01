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

//! A tool's words, as message ids that follow from its ids (decision 28, `docs/gui.md`,
//! Tool panels from definitions). Hyphens separate the parts, ids are snake_case, and a
//! fixed word comes before each id, so an option or a tab called `label` or `title`
//! cannot collide with another message. The messages are in
//! `crates/ui/locales/<locale>/tools.ftl`. A utility may declare words of its own for its
//! titles and settings, as Export's `export-*` in `ui.ftl` (decision 93).

use std::collections::BTreeSet;

use crate::definition::{
    ControlKind, End, FieldOf, Fields, GroupKind, LineStart, PresetRow, ProcessingDefinition,
    Reset, Row, SettingRow, Slider, Unit, Word,
};
use crate::utility::UtilityDefinition;

/// The tool's title: `tool-<tool>-title`.
pub fn title(tool: &str) -> String {
    format!("tool-{tool}-title")
}

/// What the tool does, one line, after its name in its header's tooltip:
/// `tool-<tool>-description`. A utility's, which has no definition, is the same under its id
/// ([`crate::utility::UTILITIES`]).
pub fn description(tool: &str) -> String {
    format!("tool-{tool}-description")
}

/// When to reach for the tool, one line, after its photo in its header's tooltip:
/// `tool-<tool>-when`. A utility's is the same under its id.
pub fn when(tool: &str) -> String {
    format!("tool-{tool}-when")
}

/// One of darktable's input, process and output lines ([`crate::about::Line`]):
/// `tool-fact-` and darktable's words, lower case, each run of anything but letters and
/// digits a hyphen, so "linear, RGB, scene-referred" is
/// `tool-fact-linear-rgb-scene-referred`.
pub fn fact(darktable: &str) -> String {
    let mut id = String::from("tool-fact");
    let mut gap = true;
    for c in darktable.chars() {
        if c.is_ascii_alphanumeric() {
            if gap {
                id.push('-');
            }
            id.push(c.to_ascii_lowercase());
            gap = false;
        } else {
            gap = true;
        }
    }
    id
}

/// A tool's auto adjust (decision 143): `tool-<tool>-auto_adjust`, the action its wand
/// runs and its name, and the wand's tooltip, which names what it sets, as Exposure's
/// "Set the exposure from the photo".
pub fn auto_adjust(tool: &str) -> String {
    format!("tool-{tool}-{}", crate::AUTO_ADJUST)
}

/// The notice an auto adjust's run tells of a tool it left as it was (decision 143), with
/// the tool's id as its `tool` and, as its `why`, the id of the message giving the reason:
/// the tool's own (`ProcessingTool::auto_adjust_ready`), or [`AUTO_ADJUST_NOTHING`]. The
/// client words both: "Colour Calibration was not adjusted. No light measured: …".
pub const AUTO_ADJUST_SKIPPED: &str = "auto-adjust-skipped";

/// The reason of a tool whose auto adjust was ready to start but worked out nothing, the
/// tool giving none: "Nothing could be worked out from the photo".
pub const AUTO_ADJUST_NOTHING: &str = "auto-adjust-skipped-nothing";

/// A tab's title: `tool-<tool>-tab-<tab>`.
pub fn tab(tool: &str, tab: &str) -> String {
    format!("tool-{tool}-tab-{tab}")
}

/// A tab's promise, its tooltip, where the tool gives one: `tool-<tool>-tab-<tab>-promise`.
pub fn tab_promise(tool: &str, tab: &str) -> String {
    format!("{}-promise", self::tab(tool, tab))
}

/// A plain group's title, or a line of pickers' label: `tool-<tool>-group-<group>`.
pub fn group(tool: &str, group: &str) -> String {
    format!("tool-{tool}-group-{group}")
}

/// A collapsible group's title: `tool-<tool>-collapsible-<group>`.
pub fn collapsible(tool: &str, group: &str) -> String {
    format!("tool-{tool}-collapsible-{group}")
}

/// The title of the group `group` of the kind `kind` (decision 100): a plain group's
/// ([`group`]) or a collapsible or options one's ([`collapsible`]), so a collapsible group
/// moved into the options renames no message.
pub fn group_title(tool: &str, group: &str, kind: GroupKind) -> String {
    match kind {
        GroupKind::Plain => self::group(tool, group),
        GroupKind::Collapsible | GroupKind::Options => collapsible(tool, group),
    }
}

/// A control's short label: `tool-<tool>-control-<control>-label`.
pub fn label(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-label")
}

/// A control's full name, which screen readers say:
/// `tool-<tool>-control-<control>-full`.
pub fn full(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-full")
}

/// A control's promise, its tooltip: `tool-<tool>-control-<control>-promise`.
pub fn promise(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-promise")
}

/// What a lens list row ([`crate::Row::LensList`]) says as its tooltip while its name is
/// not in the database, then while the photo gives none:
/// `tool-<tool>-control-<control>-not_found` and `-not_detected`.
pub fn lens_list(tool: &str, control: &str) -> [String; 2] {
    let words = format!("tool-{tool}-control-{control}");
    [
        format!("{words}-not_found"),
        format!("{words}-not_detected"),
    ]
}

/// A control's label's value of the photo's ([`crate::ProcessingTool::label_value`],
/// decision 88), drawn after the label, `$value` the value with its unit:
/// `tool-<tool>-control-<control>-label-value`. The definition does not imply it: the
/// tool's code gives it, so the tests ask each tool which controls have one.
pub fn label_value(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-label-value")
}

/// The photo's default a slider's tooltip ends with ([`crate::Slider::default_noted`]),
/// `$value` the default with its unit: `tool-<tool>-control-<control>-default-note`, as
/// White Balance's "As shot: 5139 K".
pub fn default_note(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-default-note")
}

/// A choice's option: `tool-<tool>-control-<control>-option-<option>`.
pub fn option(tool: &str, control: &str, option: &str) -> String {
    format!("tool-{tool}-control-{control}-option-{option}")
}

/// A segmented choice's option's own tooltip, where its words have one, in place of the
/// control's promise: what the option is for, as each of Dynamic Range's methods says
/// (decision 142); a listed choice's, shown in its list where every option has one, as
/// Curves' Works on's (decision 151).
pub fn option_promise(tool: &str, control: &str, option: &str) -> String {
    format!("{}-promise", self::option(tool, control, option))
}

/// Why a segmented choice's option is drawn disabled on a photo that does not list it
/// ([`crate::ProcessingTool::options`], decision 88), its tooltip:
/// `tool-<tool>-control-<control>-option-<option>-unavailable`, as Exposure's "Automatic
/// needs a raw photo's histogram". The definition does not imply it: which photos list an
/// option is the tool's code, so the tests ask each tool which options a photo leaves out.
/// A list leaves such an option out, and needs none.
pub fn option_unavailable(tool: &str, control: &str, option: &str) -> String {
    format!("tool-{tool}-control-{control}-option-{option}-unavailable")
}

/// The notice said as a follow write sets `control` to its declared fallback (decision
/// 126; [`crate::Rewrite::Fallback`]), darktable's log as its fallback is taken, as Rotate
/// and perspective's "Automatic cropping failed.":
/// `tool-<tool>-control-<control>-fallback`.
pub fn fallback(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-fallback")
}

/// What a row's tooltip says while it is drawn disabled, in place of its promise, where
/// the tool gives a reason ([`crate::ProcessingTool::unavailable`]):
/// `tool-<tool>-unavailable-<reason>`, as White Balance's Prepare for Colour Calibration's
/// "Calibration reference needs no preparation." The definition does not imply it: which
/// rows are unavailable when, and why, is the tool's code, so the tool's tests ask for the
/// ones it gives.
pub fn unavailable(tool: &str, reason: &str) -> String {
    format!("tool-{tool}-unavailable-{reason}")
}

/// A slider's label and full name while the photo is turned a quarter after its tool
/// ([`crate::Slider::turned`]): `tool-<tool>-control-<control>-label-turned` and
/// `-full-turned`.
pub fn turned(tool: &str, control: &str) -> [String; 2] {
    ["label", "full"].map(|part| format!("tool-{tool}-control-{control}-{part}-turned"))
}

/// A row's own words, where darktable labels its control otherwise in the mode the row
/// shows for ([`crate::Slider::label`]): its short label, full name and promise,
/// `tool-<tool>-control-<control>-as-<words>-label`, `-full` and `-promise`.
pub fn row_words(tool: &str, control: &str, words: &str) -> [String; 3] {
    ["label", "full", "promise"]
        .map(|part| format!("tool-{tool}-control-{control}-as-{words}-{part}"))
}

/// A tool's setting's short label, full name and promise ([`crate::Row::Setting`]):
/// `tool-<tool>-setting-<setting>-label`, `-full` and `-promise`.
pub fn setting(tool: &str, setting: &str) -> [String; 3] {
    ["label", "full", "promise"].map(|part| format!("tool-{tool}-setting-{setting}-{part}"))
}

/// A tool's setting's option: `tool-<tool>-setting-<setting>-option-<option>`.
pub fn setting_option(tool: &str, setting: &str, option: &str) -> String {
    format!("tool-{tool}-setting-{setting}-option-{option}")
}

/// A setting row's label, full name and promise, as message ids: the words it declares
/// ([`SettingRow::words`]), a full name it leaves out being its label's and a promise it
/// leaves out none; else those its id implies ([`setting`]).
pub fn setting_row(tool: &str, row: &SettingRow) -> [Option<String>; 3] {
    match row.words {
        Some(words) => [
            Some(words.label),
            Some(words.full.unwrap_or(words.label)),
            words.promise,
        ]
        .map(|id| id.map(str::to_owned)),
        None => setting(tool, row.id).map(Some),
    }
}

/// A setting row's options' words, each a message id or a name: those it declares,
/// else the messages its options' ids imply ([`setting_option`]); none for a number and a
/// toggle, and a boolean's No and Yes where it is drawn as their choice
/// ([`SettingRow::no_or_yes`]).
pub fn setting_row_options(tool: &str, row: &SettingRow) -> Vec<Word<String>> {
    if let Some(words) = row.words {
        return words
            .options
            .iter()
            .map(|word| match word {
                Word::Message(id) => Word::Message((*id).to_owned()),
                Word::Name(name) => Word::Name((*name).to_owned()),
            })
            .collect();
    }
    match row.kind {
        ControlKind::Choice { options, .. } => options
            .iter()
            .map(|option| Word::Message(setting_option(tool, row.id, option)))
            .collect(),
        _ => Vec::new(),
    }
}

/// What an option of a setting a picker's words follow ([`crate::Picker::words_by`]) does,
/// its tooltip in the list: `tool-<tool>-setting-<setting>-option-<option>-promise`, as
/// Exposure's Picker target's Middle grey says "The picked area becomes a normal mid-tone
/// (L 50 %)" (decision 88).
pub fn setting_option_promise(tool: &str, setting: &str, option: &str) -> String {
    format!("tool-{tool}-setting-{setting}-option-{option}-promise")
}

/// A reference row's words ([`crate::Row::Reference`], decision 88), every tool's: its
/// value, `$lightness` its L in the language's numbers, and for a reference of L, h and c
/// its value with `$lightness`, `$hue` and `$chroma`; the photo it was measured on,
/// `$photo` its name, or the open photo; none set; while its picker measures;
/// the tooltip of a photo no longer there; the ⋯ button's name; and its menu's Clear
/// Reference and Set Reference from an Area.
pub const REFERENCE: [&str; 10] = [
    "reference-value",
    "reference-value-lch",
    "reference-photo",
    "reference-this-photo",
    "reference-none",
    "reference-measuring",
    "reference-gone",
    "reference-more",
    "reference-clear",
    "reference-set",
];

/// [`picker_option`]'s words for an option that shows a reference row
/// ([`crate::Row::Reference`]) where the reference's photo is not known, as one set
/// through `--conf` (decision 88): `tool-<tool>-picker-<picker>-<part>-<option>-no-photo`,
/// as Exposure's "Match an area to L 62 %".
pub fn picker_option_no_photo(tool: &str, picker: &str, part: &str, option: &str) -> String {
    format!("tool-{tool}-picker-{picker}-{part}-{option}-no-photo")
}

/// [`picker_option`]'s words for an option that shows a reference row where the reference
/// was measured on the photo that is open (decision 88):
/// `tool-<tool>-picker-<picker>-<part>-<option>-this-photo`, as Exposure's "Match an area
/// to this photo (L 62 %)".
pub fn picker_option_this_photo(tool: &str, picker: &str, part: &str, option: &str) -> String {
    format!("tool-{tool}-picker-{picker}-{part}-{option}-this-photo")
}

/// The options of the setting `picker`'s words follow under which a reference row shows
/// (a [`crate::Row::WhenSetting`] of that setting holding a [`crate::Row::Reference`]).
pub fn reference_options(
    definition: &ProcessingDefinition,
    picker: &crate::Picker,
) -> Vec<&'static str> {
    let Some(setting) = picker.words_by else {
        return Vec::new();
    };
    let holds = |rows: &[Row]| rows.iter().any(|row| matches!(row, Row::Reference { .. }));
    definition
        .rows()
        .filter_map(|row| match row {
            Row::WhenSetting {
                setting: id,
                is,
                rows,
            } if *id == setting && holds(rows) => Some(*is),
            _ => None,
        })
        .flatten()
        .copied()
        .collect()
}

/// A pick warnings row's words ([`crate::Row::PickWarnings`], decision 88), every tool's:
/// the clipped warning and its tooltip; the short warning and its tooltip, `$control`
/// the control's label, `$value` the end it is held at with its unit, `$reached` and
/// `$target` the Ls the area reached and was to reach, in the language's numbers; and
/// the two declined picks' warnings and tooltips, the area too dark and the target black
/// ([`crate::pick::Declined`]), `$control` the control's label.
pub const PICK_WARNINGS: [&str; 8] = [
    "pick-warning-clipped",
    "pick-warning-clipped-tip",
    "pick-warning-short",
    "pick-warning-short-tip",
    "pick-warning-dark",
    "pick-warning-dark-tip",
    "pick-warning-black-target",
    "pick-warning-black-target-tip",
];

/// What a short pick's tooltip adds where the pick moved another control too, the
/// picker's own: `tool-<tool>-picker-<picker>-short-black`, as Exposure's "Black level was
/// moved to keep black below white".
pub fn short_black(tool: &str, picker: &str) -> String {
    format!("tool-{tool}-picker-{picker}-short-black")
}

/// A picker's words over the photo where they are its own and follow no setting: the
/// viewer bar's name of it, `tool-<tool>-picker-<picker>-hint`, as the reference row's
/// picker's "Drag over the area to keep as the reference" (decision 88).
pub fn picker_hint(tool: &str, picker: &str) -> String {
    format!("tool-{tool}-picker-{picker}-hint")
}

/// Why a picker cannot start ([`crate::ProcessingTool::picker_ready`]), its tooltip while
/// drawn disabled: `tool-<tool>-picker-<picker>-unavailable`, as Exposure's "Set a
/// reference first, with the picker on the Reference row". The definition does not imply
/// it: readiness is the tool's code, so the tests ask each tool when its pickers are ready.
pub fn picker_unavailable(tool: &str, picker: &str) -> String {
    format!("tool-{tool}-picker-{picker}-unavailable")
}

/// An action's short label, full name and promise ([`crate::End::Action`]):
/// `tool-<tool>-action-<action>-label`, `-full` and `-promise`.
pub fn action(tool: &str, action: &str) -> [String; 3] {
    ["label", "full", "promise"].map(|part| format!("tool-{tool}-action-{action}-{part}"))
}

/// The words of each state of an action drawn with an icon of each ([`crate::Face::Either`]),
/// its button's name in that state, its first state's and its second's:
/// `tool-<tool>-action-<action>-first` and `-second`.
pub fn action_states(tool: &str, action: &str) -> [String; 2] {
    ["first", "second"].map(|part| format!("tool-{tool}-action-{action}-{part}"))
}

/// The names of the two states of an action drawn with an icon of each
/// ([`crate::Face::Either`]) as its two lines in a cursor group's list
/// ([`crate::WellEntry::Action`]): `tool-<tool>-action-<action>-first-name` and
/// `-second-name`.
pub fn action_state_names(tool: &str, action: &str) -> [String; 2] {
    ["first-name", "second-name"].map(|part| format!("tool-{tool}-action-{action}-{part}"))
}

/// Why an action drawn with an icon of each of two states can run on no photo's values
/// ([`ProcessingTool::available`](crate::ProcessingTool::available)), in a cursor group's
/// list, which has no button's promise to say it: `tool-<tool>-action-<action>-unavailable`.
pub fn action_unavailable(tool: &str, action: &str) -> String {
    format!("tool-{tool}-action-{action}-unavailable")
}

/// Every message of an action drawn with an icon of each of two states
/// ([`crate::Face::Either`]) beyond [`action`]'s: its button's two names, its two lines in a
/// cursor group's list and the reason it cannot run.
fn either_words(tool: &str, action: &str) -> Vec<String> {
    let mut ids = Vec::from(action_states(tool, action));
    ids.extend(action_state_names(tool, action));
    ids.push(action_unavailable(tool, action));
    ids
}

/// A warning's message ([`crate::End::Warning`]), its tooltip and its description to
/// screen readers: `tool-<tool>-warning-<id>`.
pub fn warning(tool: &str, id: &str) -> String {
    format!("tool-{tool}-warning-{id}")
}

/// A warning line's words and its tooltip ([`crate::LineStart::Warning`], decision 27):
/// `tool-<tool>-warning-<id>` and `-promise`.
pub fn line_warning(tool: &str, id: &str) -> [String; 2] {
    let words = warning(tool, id);
    let promise = format!("{words}-promise");
    [words, promise]
}

/// A Show Tool's label, its full name and its tooltip ([`crate::End::Show`], decision
/// 27): `tool-<tool>-show-<shown>-label`, `-full` and `-promise`.
pub fn show(tool: &str, shown: &str) -> [String; 3] {
    ["label", "full", "promise"].map(|part| format!("tool-{tool}-show-{shown}-{part}"))
}

/// A view's short label, its full name, its promise, and the label on the photo while it
/// is on ([`crate::End::View`], decision 107): `tool-<tool>-view-<id>-label`, `-full`,
/// `-promise` and `-shown`.
pub fn view(tool: &str, id: &str) -> [String; 4] {
    ["label", "full", "promise", "shown"].map(|part| format!("tool-{tool}-view-{id}-{part}"))
}

/// A computed value's label and promise ([`crate::Row::Computed`]):
/// `tool-<tool>-computed-<id>-label` and `-promise`.
pub fn computed(tool: &str, id: &str) -> [String; 2] {
    ["label", "promise"].map(|part| format!("tool-{tool}-computed-{id}-{part}"))
}

/// A worked field's name, its folded row's label, and its tooltip
/// ([`crate::FieldOf::Worked`]): `tool-<tool>-worked-<field>` and `-promise`.
pub fn worked(tool: &str, field: &str) -> [String; 2] {
    let name = format!("tool-{tool}-worked-{field}");
    let promise = format!("{name}-promise");
    [name, promise]
}

/// Why a tool refused the value typed in its worked field `field`, `why` one of the field's
/// refusals ([`crate::FieldOf::Worked`]): `tool-<tool>-worked-<field>-refused-<why>`.
pub fn worked_refusal(tool: &str, field: &str, why: &str) -> String {
    format!("tool-{tool}-worked-{field}-refused-{why}")
}

/// Why a field of a control refuses a value of 0 or below typed in it
/// ([`crate::FieldOf::Control`]): `tool-<tool>-control-<control>-refused`.
pub fn field_refusal(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-refused")
}

/// What a field of a control says while it holds 0, a value the photo records none of
/// ([`crate::FieldOf::Control::unknown`]): `tool-<tool>-control-<control>-unknown`.
pub fn field_unknown(tool: &str, control: &str) -> String {
    format!("tool-{tool}-control-{control}-unknown")
}

/// A processing tool's line of fields' words, then each of its worked fields' name,
/// promise and refusals ([`FieldOf::Worked`]), and each field of a control's refusal and,
/// where it has one, its unknown value's words ([`FieldOf::Control`]); the control's own
/// words are the controls'.
fn line_of_fields(tool: &str, fields: &Fields) -> Vec<String> {
    let mut ids = vec![fields.words.to_owned()];
    for field in fields.fields {
        match field.of {
            FieldOf::Worked { id, refusals } => {
                ids.extend(worked(tool, id));
                ids.extend(refusals.iter().map(|r| worked_refusal(tool, id, r)));
            }
            FieldOf::Control {
                control, unknown, ..
            } => {
                ids.push(field_refusal(tool, control));
                ids.extend(unknown.then(|| field_unknown(tool, control)));
            }
            FieldOf::Setting(_) => {}
        }
    }
    ids
}

/// A readout's text `text` and its tooltip ([`crate::ReadoutDef`]):
/// `tool-<tool>-readout-<readout>-<text>`, its number `$value`, and `-promise`.
pub fn readout(tool: &str, readout: &str, text: &str) -> [String; 2] {
    let words = format!("tool-{tool}-readout-{readout}-{text}");
    let promise = format!("{words}-promise");
    [words, promise]
}

/// A readout's swatch's tooltip: `tool-<tool>-readout-<readout>-swatch`.
pub fn readout_swatch(tool: &str, readout: &str) -> String {
    format!("tool-{tool}-readout-{readout}-swatch")
}

/// A colour picker's name, full name, promise and, for one that takes a point, the
/// viewer bar's sentence and its words in Touch mode, a finger's ([`crate::Picker`]):
/// `tool-<tool>-picker-<picker>-label`, `-full`, `-promise`, `-what` and `-what-touch`.
pub fn picker(tool: &str, picker: &str) -> [String; 5] {
    ["label", "full", "promise", "what", "what-touch"]
        .map(|part| format!("tool-{tool}-picker-{picker}-{part}"))
}

/// A picker's tooltip or its hint over the photo, `part` `promise` or `hint`, while the
/// setting its words follow holds `option` ([`crate::Picker::words_by`]):
/// `tool-<tool>-picker-<picker>-<part>-<option>`, as Exposure's "Make an area middle grey".
/// Each of the tool's number settings is a variable named by its id, as `$lightness`.
pub fn picker_option(tool: &str, picker: &str, part: &str, option: &str) -> String {
    format!("tool-{tool}-picker-{picker}-{part}-{option}")
}

/// The words of `picker` of `definition` that its button and the viewer bar use, of
/// [`picker`]'s: its promise and full name, or where its words follow a setting a promise
/// and a hint for each of the setting's options ([`picker_option`]), the promise being its
/// button's name too, the action; its name
/// where it is no slider's quad, which takes its control's label; and its sentence, in
/// Standard's words and Touch mode's, where it takes a point, an area picker's being every
/// picker's.
pub fn picker_words(definition: &ProcessingDefinition, picker: &crate::Picker) -> Vec<String> {
    let tool = definition.tool.id;
    let [label, full, promise, what, what_touch] = self::picker(tool, picker.id);
    let on_quad = definition
        .rows()
        .any(|row| matches!(row, Row::Slider(_)) && row.pickers().eq([picker.id]));
    let mut words = Vec::new();
    if !on_quad {
        words.push(label);
    }
    let options = picker
        .words_by
        .and_then(|setting| definition.choice_setting(setting));
    match options {
        Some(options) => {
            for option in options {
                for part in ["promise", "hint"] {
                    words.push(picker_option(tool, picker.id, part, option));
                }
            }
            // An option that shows a reference says so with no photo known, and with the
            // open photo, too.
            for option in reference_options(definition, picker) {
                for part in ["promise", "hint"] {
                    words.push(picker_option_no_photo(tool, picker.id, part, option));
                    words.push(picker_option_this_photo(tool, picker.id, part, option));
                }
            }
        }
        None => {
            words.push(full);
            words.push(promise);
        }
    }
    // A reference row's picker says over the photo what it will keep.
    let on_reference = (definition.rows())
        .any(|row| matches!(row, Row::Reference { picker: id, .. } if *id == picker.id));
    if on_reference {
        words.push(picker_hint(tool, picker.id));
    }
    if picker.kind != crate::PickerKind::Area {
        words.push(what);
        words.push(what_touch);
    }
    words
}

/// The action turning a tool that is not always on on or off as its header's rocker does
/// (decision 115): `tool-<tool>-enable`, the action's id and its name, as Vignetting's "Turn
/// Vignetting on or off".
pub fn enable(tool: &str) -> String {
    format!("tool-{tool}-enable")
}

/// A tool's cursor's own name (decision 104; `docs/cursors.md`, Actions and words):
/// `tool-<tool>-cursor-<cursor>`, as the Tone Equalizer's "Adjust on the photo", which its
/// page's button shows. A picker's cursor has none. The well names a picker-group cursor
/// by `cursors::tool_name` instead: as its picker is on the photo, or a cursor that is not
/// a picker, the Tone Equalizer's, by its tool's title.
pub fn cursor(tool: &str, cursor: &str) -> String {
    format!("tool-{tool}-cursor-{cursor}")
}

/// How to use a tool's cursor, its tooltip after its name and key:
/// `tool-<tool>-cursor-<cursor>-how`, as White Balance's "Click something that should be
/// white or grey, or drag over an area of it.". A cursor whose picker's words follow a setting ([`crate::Picker::words_by`]) has
/// none, its picker's promise for the setting's option saying it.
pub fn cursor_how(tool: &str, cursor: &str) -> String {
    format!("tool-{tool}-cursor-{cursor}-how")
}

/// A preset row's short label, full name and promise:
/// `tool-<tool>-preset-<preset>-label`, `-full` and `-promise`.
pub fn preset(tool: &str, preset: &str) -> [String; 3] {
    ["label", "full", "promise"].map(|part| format!("tool-{tool}-preset-{preset}-{part}"))
}

/// A preset row's option: `tool-<tool>-preset-<preset>-option-<option>`.
pub fn preset_option(tool: &str, preset: &str, option: &str) -> String {
    format!("tool-{tool}-preset-{preset}-option-{option}")
}

/// A preset row's option's tooltip, for a row whose options have them
/// ([`crate::PresetLayout::tips`]): `tool-<tool>-preset-<preset>-option-<option>-promise`.
pub fn preset_option_promise(tool: &str, preset: &str, option: &str) -> String {
    format!("{}-promise", preset_option(tool, preset, option))
}

/// The tooltip of every option the photo lists in a preset row whose options have them
/// ([`crate::PresetLayout::tips`]), `$name` the option's label:
/// `tool-<tool>-preset-<preset>-listed-promise`.
pub fn preset_listed_promise(tool: &str, preset: &str) -> String {
    format!("tool-{tool}-preset-{preset}-listed-promise")
}

/// A label of an option the photo lists in a preset row, one of the tool's messages
/// ([`crate::ListedLabel::Message`]): `tool-<tool>-preset-<preset>-listed-<id>`. The tool
/// gives the ids as it lists the options, so [`of`] cannot name them.
pub fn preset_listed(tool: &str, preset: &str, id: &str) -> String {
    format!("tool-{tool}-preset-{preset}-listed-{id}")
}

/// Why a preset row refused the text typed in it, one of its refusals
/// ([`crate::PresetRow::typed`]): `tool-<tool>-preset-<preset>-refused-<refusal>`.
pub fn preset_refusal(tool: &str, preset: &str, refusal: &str) -> String {
    format!("tool-{tool}-preset-{preset}-refused-{refusal}")
}

/// What a preset row that says its own Custom shows while the values hold none of its
/// options ([`crate::PresetRow::custom`]): `tool-<tool>-preset-<preset>-custom`.
pub fn preset_custom(tool: &str, preset: &str) -> String {
    format!("tool-{tool}-preset-{preset}-custom")
}

/// What a preset row shows while the values hold none of its options, the same in every
/// tool: `preset-custom`, in `ui.ftl`.
pub const PRESET_CUSTOM: &str = "preset-custom";

/// A unit, from the closed list: `unit-<unit>`, in `ui.ftl`.
pub fn unit(unit: Unit) -> String {
    format!("unit-{}", unit.id())
}

/// A value with its unit, `$value` already in the language's number format:
/// `unit-<unit>-value`, in `ui.ftl` (`{ $value } EV`, `{ $value }%`). Each language puts
/// the unit where it writes it, so a panel never joins a number and a unit itself.
pub fn unit_value(unit: Unit) -> String {
    format!("unit-{}-value", unit.id())
}

/// The messages a preset row implies: its label, full name and promise, each option's
/// label and, where the row's layout gives tips, its promise, the listed options' promise,
/// its typed refusals and its Custom.
fn preset_row_of(tool: &str, row: &PresetRow) -> Vec<String> {
    let mut ids = preset(tool, row.id).to_vec();
    ids.extend(row.options.iter().map(|o| preset_option(tool, row.id, o)));
    if row.layout.tips {
        ids.extend(
            row.options
                .iter()
                .map(|o| preset_option_promise(tool, row.id, o)),
        );
        if row.listed {
            ids.push(preset_listed_promise(tool, row.id));
        }
    }
    ids.extend(row.typed.iter().map(|r| preset_refusal(tool, row.id, r)));
    if row.custom {
        ids.push(preset_custom(tool, row.id));
    }
    ids
}

/// Every message the definition implies, each once: its title, its description, its
/// action turning it on or off unless it is always on ([`enable`]), its auto adjust's
/// words if it has one ([`auto_adjust`]), each titled tab, each group's title, plain or
/// collapsible, a row of pickers' label among the plain ones', or its readouts' texts with
/// their tooltips and their swatches', the words of each row that has its own, each
/// setting's words and options, with each option's promise where a picker's words follow
/// the setting, each action's words, each control's label, full name and promise, the
/// default note of each slider that ends its tooltip with one, each option, each declared
/// fallback's notice ([`fallback`]), each view's coordinate's label, full name and promise, as a control's, each
/// preset row's label, full name, promise and options, each lens list row's not-found and
/// not-detected words, each line of fields' words and
/// each of its worked fields' name, promise and refusals, each unit it uses, Custom if it
/// has a preset row, a reference row's if it has one, each picker's words its button and the viewer bar use ([`picker_words`]), and
/// each cursor's name and, unless its picker's words follow a setting, how to use it,
/// then, where it has darktable's facts, its kind's and what it works on, and each of
/// darktable's lines.
pub fn of(definition: &ProcessingDefinition) -> Vec<String> {
    let tool = definition.tool.id;
    let mut ids = vec![title(tool), description(tool)];
    if !definition.always_on {
        ids.push(enable(tool));
    }
    if definition.auto_adjust.is_some() {
        ids.push(auto_adjust(tool));
    }
    ids.extend(
        definition
            .tool
            .tabs
            .iter()
            .filter_map(|t| t.id)
            .map(|t| tab(tool, t)),
    );
    for row in definition.rows() {
        for found in row.end().iter().filter_map(End::warning) {
            ids.push(warning(tool, found));
        }
        for found in row.end().iter().filter_map(End::action) {
            ids.extend(action(tool, found.id));
            if let crate::Face::Either(..) = found.face {
                ids.extend(either_words(tool, found.id));
            }
            for item in found.menu {
                ids.extend(action(tool, item));
            }
        }
        for found in row.end().iter().filter_map(End::compute) {
            ids.extend(action(tool, found.id));
        }
        for found in row.end().iter().filter_map(End::mode) {
            ids.extend([cursor(tool, found.id), cursor_how(tool, found.id)]);
        }
        for found in row.end().iter().filter_map(End::show) {
            ids.extend(show(tool, found));
        }
        ids.extend((row.end().iter().filter_map(End::view)).flat_map(|v| view(tool, v.id)));
        if let Row::Slider(slider) = row
            && slider.default_noted
        {
            ids.push(default_note(tool, slider.control));
        }
        match row {
            Row::Group(found) => ids.push(group_title(tool, found.id, found.kind)),
            Row::Line {
                start, readouts, ..
            } => {
                if let LineStart::Label(id) = start {
                    ids.push(group(tool, id));
                }
                if let LineStart::Warning(found) = start {
                    ids.extend(found.iter().flat_map(|id| line_warning(tool, id)));
                }
                for found in *readouts {
                    for text in found.texts {
                        ids.extend(readout(tool, found.id, text));
                    }
                    if found.swatch {
                        ids.push(readout_swatch(tool, found.id));
                    }
                }
            }
            Row::Slider(Slider {
                control,
                label: Some(words),
                ..
            }) => ids.extend(row_words(tool, control, words)),
            Row::Slider(Slider {
                control,
                turned: true,
                ..
            }) => ids.extend(turned(tool, control)),
            Row::Setting(SettingRow { id, kind, .. }) => {
                ids.extend(setting(tool, id));
                if let ControlKind::Choice { options, .. } = kind {
                    ids.extend(options.iter().map(|o| setting_option(tool, id, o)));
                    // What each option makes a picker do, where a picker's words follow it.
                    let words_by = definition.pickers.iter().any(|p| p.words_by == Some(id));
                    if words_by {
                        ids.extend(options.iter().map(|o| setting_option_promise(tool, id, o)));
                    }
                }
            }
            Row::LensList { control, .. } => ids.extend(lens_list(tool, control)),
            Row::Computed(computed) => ids.extend(self::computed(tool, computed.id)),
            Row::Fields(fields) => ids.extend(line_of_fields(tool, fields)),
            Row::Reference { .. } => ids.extend(REFERENCE.map(str::to_owned)),
            Row::PickWarnings { picker } => {
                ids.extend(PICK_WARNINGS.map(str::to_owned));
                ids.push(short_black(tool, picker));
            }
            _ => {}
        }
    }
    for picker in definition.pickers {
        ids.extend(picker_words(definition, picker));
    }
    for crate::ToolCursor { cursor, does, .. } in definition.tool.cursors {
        // A picker's cursor is named by its picker's label, which `picker_words` holds.
        let found = does.mode().and_then(|mode| definition.picker(mode));
        if found.is_none() {
            ids.push(self::cursor(tool, cursor.id));
        }
        let follows = found.is_some_and(|found| found.words_by.is_some());
        if !follows {
            ids.push(cursor_how(tool, cursor.id));
        }
    }
    for control in definition.controls {
        let id = control.id;
        ids.extend([label(tool, id), full(tool, id), promise(tool, id)]);
        if let ControlKind::Choice { options, .. } = control.kind {
            ids.extend(options.iter().map(|o| option(tool, id, o)));
        }
        ids.extend(definition.fallback(id).map(|_| fallback(tool, id)));
    }
    // A view's coordinate is addressed like a control, and worded like one.
    let coordinates = || definition.views.iter().flat_map(|view| view.coordinates);
    for coordinate in coordinates() {
        let id = coordinate.id;
        ids.extend([label(tool, id), full(tool, id), promise(tool, id)]);
    }
    for row in definition.preset_rows {
        ids.extend(preset_row_of(tool, row));
    }
    for used in Unit::ALL {
        let units = definition.controls.iter().map(|c| c.unit);
        if units
            .chain(coordinates().map(|c| c.unit))
            .chain(definition.fields().map(|f| f.unit))
            .any(|u| u == Some(used))
        {
            ids.push(unit(used));
        }
    }
    if !definition.preset_rows.is_empty() {
        ids.push(PRESET_CUSTOM.to_owned());
    }
    if let Some(facts) = definition.facts {
        ids.push(facts.kind().message().to_owned());
        ids.extend(facts.works_on().map(|place| place.message().to_owned()));
        ids.extend([facts.input, facts.process, facts.output].map(|fact| fact.message()));
    }
    // A control's rows in two modes may share their words.
    let mut seen = BTreeSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    ids
}

/// A utility's title: `section-<utility>`, as Export's.
pub fn utility_title(utility: &str) -> String {
    format!("section-{utility}")
}

/// A utility's own ↺'s name (`Reset::Own`): `<utility>-reset`, as Export's.
pub fn utility_reset(utility: &str) -> String {
    format!("{utility}-reset")
}

/// A utility's presets button's name: `<utility>-presets`, as Export's.
pub fn utility_presets(utility: &str) -> String {
    format!("{utility}-presets")
}

/// A utility's ＋'s name, Rows Shown, which shows or hides its rows:
/// `tool-<utility>-rows-shown`, as the Metadata tool's (decision 110).
pub fn rows_shown(utility: &str) -> String {
    format!("tool-{utility}-rows-shown")
}

/// A fact's words (decision 110): its label, `tool-<tool>-fact-<id>-label`; its standard
/// and tag, which its tooltip ends with, `-tag`; and why it has no value, `-none`.
pub fn fact_words(tool: &str, fact: &str) -> [String; 3] {
    let id = format!("tool-{tool}-fact-{fact}");
    [
        format!("{id}-label"),
        format!("{id}-tag"),
        format!("{id}-none"),
    ]
}

/// The words of the field `field` of the utility `tool` (decision 110): its label,
/// `tool-<tool>-field-<id>-label`, and its tag, which its tooltip ends with, `-tag`, the
/// standard's field and property.
pub fn field_words(tool: &str, field: &str) -> [String; 2] {
    let id = format!("tool-{tool}-field-{field}");
    [format!("{id}-label"), format!("{id}-tag")]
}

/// Every message a utility's header and rows imply, each once, as [`of`] lists a
/// processing tool's: its own ↺'s name, its presets button's words, its ＋'s, its groups'
/// tooltips, each group's title, each fact's and field's words, each line of fields' words, and each setting's and field's words and options, those it
/// declares where it does, a name an option declares needing none. Its custom rows' words
/// are its widgets' own.
pub fn of_utility(utility: &UtilityDefinition) -> Vec<String> {
    fn rows(utility: &UtilityDefinition, list: &[Row], ids: &mut Vec<String>) {
        let tool = utility.tool.id;
        for row in list {
            match row {
                Row::Group(group) => ids.push(utility.title(group.id, group.kind)),
                Row::Fields(fields) => ids.push(fields.words.to_owned()),
                Row::Fact(fact) => ids.extend(fact_words(tool, fact.id)),
                Row::Field(field) => ids.extend(field_words(tool, field.id)),
                _ => {}
            }
            // A setting row's, or each field's of a line of fields.
            for setting in row.setting_rows() {
                ids.extend(setting_row(tool, setting).into_iter().flatten());
                ids.extend(
                    setting_row_options(tool, setting)
                        .into_iter()
                        .filter_map(|word| match word {
                            Word::Message(id) => Some(id),
                            Word::Name(_) => None,
                        }),
                );
            }
            rows(utility, row.rows(), ids);
        }
    }
    let definition = &utility.tool;
    let mut ids = Vec::new();
    if definition.reset == Reset::Own {
        ids.push(utility_reset(definition.id));
    }
    if definition.presets {
        ids.push(utility_presets(definition.id));
    }
    if utility.rows_shown {
        ids.push(rows_shown(definition.id));
    }
    ids.extend(utility.tips.iter().map(|(_, tip)| (*tip).to_owned()));
    let tabs = definition.tabs.iter().map(|tab| tab.rows);
    for list in std::iter::once(definition.before)
        .chain(tabs)
        .chain(std::iter::once(definition.after))
    {
        rows(utility, list, &mut ids);
    }
    let mut seen = BTreeSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    ids
}

#[cfg(test)]
mod tests;
