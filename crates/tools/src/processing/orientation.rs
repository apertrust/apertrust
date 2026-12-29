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

//! Orientation (`docs/tools/orientation.md`): darktable's orientation as the user edits
//! with it, in the first pass (decision 2). It drives `flip`, which every photo runs, and
//! owns its one parameter, darktable's stored orientation, auto by default, the photo's
//! own orientation from its EXIF data, so an untouched photo shows the right way up and
//! the tool sets nothing. It has no tabs or groups, and works on the background only.
//!
//! darktable's page, as the module has it: its transform label, a reset label of the
//! stored orientation, with darktable's four buttons inline, rotate 90° anticlockwise
//! and clockwise, flip horizontally and vertically, each composing the orientation shown
//! with its turn or mirror as darktable's `do_rotate`, `_flip_h` and `_flip_v` do
//! (`ProcessingTool::action`), a `SetControls` of the orientation, and each a cursor of the
//! well's Geometry group, which runs it on each click on the photo (decision 161). It leaves
//! out darktable's guides widget (`IOP_FLAGS_GUIDES_WIDGET`): the Toolbar's Guides is the
//! one guides overlay. darktable's presets are not built in: each is one orientation, Reset
//! or the buttons' (`docs/ports/flip.md`, Tool binding notes).

use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ActionEnd, ButtonIcon, Control, ControlKind, CursorDef, CursorDoes, CursorGroup, End, Face,
    LineStart, ProcessingDefinition, Reset, Row, Surface, Tab, ToolCursor, ToolDefinition,
};
use crate::{
    Base, ControlValue, Controls, MenuEntry, MenuItem, Owned, Place, ProcessingTool,
    PublishedValues, Section, Setting, ToolValues, ToolbarItem,
};

pub struct Orientation;

/// The tool's id.
pub const ORIENTATION: &str = "orientation";

/// The operation it drives.
const FLIP: &str = "flip";

/// The control, Transform: darktable's stored orientation, the operation's parameter
/// `orientation` (`ORIENTATION_PARAM`).
pub const TRANSFORM: &str = "transform";

/// The operation's parameter Transform binds.
const ORIENTATION_PARAM: &str = "orientation";

/// darktable's `dt_image_orientation_t` values, from -1, as the operation's choices name
/// them (`apertrust_operations::flip::ORIENTATIONS`, which names the first, second, seventh
/// and eighth `auto`, `none`, `rotate_cw_90` and `rotate_ccw_90`): autodetect, no rotation,
/// flip vertically, flip horizontally, rotate 180°, transpose, rotate −90°, rotate 90° and
/// transverse. The option at index `i` is darktable's value `i - 1`.
pub const ORIENTATIONS: [&str; 9] = [
    "autodetect",
    "no_rotation",
    "flip_vertically",
    "flip_horizontally",
    "rotate_180",
    "transpose",
    "rotate_minus_90",
    "rotate_90",
    "transverse",
];

/// darktable's buttons, in `gui_init`'s order.
pub const ACTIONS: [&str; 4] = [
    "rotate_90_anticlockwise",
    "rotate_90_clockwise",
    "flip_horizontally",
    "flip_vertically",
];

/// The stored orientation, auto by default, darktable's `reload_defaults`.
static CONTROLS: [Control; 1] = [Control {
    id: TRANSFORM,
    kind: ControlKind::Choice {
        options: &ORIENTATIONS,
        default: 0,
        unported: &[],
    },
    unit: None,
    unported: false,
}];

/// One of the transform row's buttons: `id`, an icon action.
const fn button(id: &'static str, icon: ButtonIcon) -> End {
    End::Action(ActionEnd {
        id,
        face: Face::Icon(icon),
        menu: &[],
        reads: &[],
        unported: false,
    })
}

/// The cursor that runs the button `id` on each click on the photo (decision 161), with its
/// icon, `icon`, at `order` in the Geometry group, after Rotate and Perspective's, with no
/// key; named as the button is, `tool-orientation-cursor-<id>` its words.
const fn cursor(id: &'static str, icon: &'static str, order: u16) -> ToolCursor {
    ToolCursor {
        cursor: CursorDef {
            id,
            group: CursorGroup::Geometry,
            icon,
            key: None,
            order,
            gestures: &[],
            surfaces: &[Surface::Viewer],
            options: &[],
        },
        does: CursorDoes::Action(id),
        unported: false,
    }
}

/// Its four turns as cursors, in its buttons' order, after Freehand rotation and Straighten.
static CURSORS: [ToolCursor; 4] = [
    cursor(ACTIONS[0], "rotate-left", 400),
    cursor(ACTIONS[1], "rotate-right", 500),
    cursor(ACTIONS[2], "flip-horizontal", 600),
    cursor(ACTIONS[3], "flip-vertical", 700),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: ORIENTATION,
        tabs: &[Tab {
            id: None,
            rows: &[Row::Line {
                start: LineStart::Control(TRANSFORM),
                readouts: &[],
                end: &[
                    button(ACTIONS[0], ButtonIcon::RotateLeft),
                    button(ACTIONS[1], ButtonIcon::RotateRight),
                    button(ACTIONS[2], ButtonIcon::FlipHorizontal),
                    button(ACTIONS[3], ButtonIcon::FlipVertical),
                ],
            }],
        }],
        before: &[],
        after: &[],
        main_controls: &[TRANSFORM],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Its four buttons as Orientation ▸ in the photo's menu, after Background ▸
        // (decision 91).
        menus: &[MenuItem {
            place: Place::Photo,
            section: Section::VIEW,
            order: 200,
            entry: MenuEntry::Submenu {
                title: "tool-orientation-title",
                actions: &ACTIONS,
            },
        }],
        header: &[],
        // Its two rotations for the Toolbar, each with its button's icon (decision 92).
        toolbar: &[
            ToolbarItem {
                action: ACTIONS[0],
                icon: None,
            },
            ToolbarItem {
                action: ACTIONS[1],
                icon: None,
            },
        ],
        cursors: &CURSORS,
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/flip.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::Corrective,
        input: Line::LinearRgbSceneReferred,
        process: Line::GeometricRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/flip.c's flags: `IOP_FLAGS_UNSAFE_COPY`, not `_INCLUDE_IN_STYLES`.
    copy_safe: false,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

static OWNS: [Owned; 1] = [Owned::new(FLIP, ORIENTATION_PARAM)];

impl ProcessingTool for Orientation {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// The orientation, written as the operation's choice of the same index, once off
    /// auto.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        values
            .choice(TRANSFORM)
            .filter(|&choice| choice != 0)
            .map(|choice| Setting::new(FLIP, ORIENTATION_PARAM, Value::Choice(choice)))
            .into_iter()
            .collect()
    }

    fn available(&self, _control: &str, _: &Controls, _image: &ImageContext) -> bool {
        true
    }

    /// darktable's buttons on the orientation shown, auto the photo's own: the new
    /// orientation, written by its choice.
    fn action(
        &self,
        action: &str,
        values: &Controls,
        _: &PublishedValues,
        image: &ImageContext,
    ) -> Option<Controls> {
        let shown = match values.get(TRANSFORM) {
            Some(ControlValue::Choice(choice)) => *choice,
            _ => 0,
        };
        let turned = turn(action, shown_bits(shown, image))?;
        let mut writes = Controls::new();
        writes.set(TRANSFORM, ControlValue::Choice(u32::from(turned) + 1));
        Some(writes)
    }
}

/// darktable's flip bits, applied to the unturned image in the order flip x, flip y, swap
/// xy (`flip.c`, `distort_transform`).
pub const FLIP_Y: u8 = 1;
pub const FLIP_X: u8 = 2;
pub const SWAP_XY: u8 = 4;

/// The orientation the option `choice` of the control shows a photo of `image` in, as
/// darktable's flip bits: the photo's own at auto, else darktable's value `choice - 1`.
pub fn shown_bits(choice: u32, image: &ImageContext) -> u8 {
    match choice {
        0 => photo_orientation(image),
        choice => (choice - 1) as u8,
    }
}

/// The photo's own orientation, darktable's `dt_image_orientation`: none for an image
/// that records none or is not a raw.
fn photo_orientation(image: &ImageContext) -> u8 {
    image
        .camera
        .as_ref()
        .map_or(0, |camera| camera.orientation & 7)
}

/// `orientation` after darktable's button `action`: `do_rotate` (`flip.c:525`), the flip
/// along the axis shown then the swap, anticlockwise flipping the columns shown and
/// clockwise the rows; `_flip_h` and `_flip_v` (563 and 579), the columns or the rows
/// shown, the stored axes exchanged where the axes swap. `None` for another action.
pub fn turn(action: &str, orientation: u8) -> Option<u8> {
    let swapped = orientation & SWAP_XY != 0;
    let (columns, rows) = if swapped {
        (FLIP_Y, FLIP_X)
    } else {
        (FLIP_X, FLIP_Y)
    };
    Some(match action {
        "rotate_90_anticlockwise" => (orientation ^ columns) ^ SWAP_XY,
        "rotate_90_clockwise" => (orientation ^ rows) ^ SWAP_XY,
        "flip_horizontally" => orientation ^ columns,
        "flip_vertically" => orientation ^ rows,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use apertrust_operations::OPERATIONS;
    use apertrust_operations::flip as operation;
    use apertrust_plugin::{Kind, Operation};

    use super::*;
    use crate::{ControlValue, check};

    fn images() -> [ImageContext; 2] {
        [crate::testing::image(), ImageContext::full(8, 8)]
    }

    #[test]
    fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
        DEFINITION.check().unwrap();
        let (accepted, rejected) = check::accept(&[&Orientation], OPERATIONS);
        assert!(rejected.is_empty(), "{rejected:?}");
        assert_eq!(accepted.len(), 1);
        for image in images() {
            let problems = check::sweep(&Orientation, OPERATIONS, &image);
            assert!(problems.is_empty(), "{problems:?}");
        }
    }

    /// The options are the operation's choices, darktable's values from -1 in order, and
    /// the tool owns its one parameter.
    #[test]
    fn its_options_are_the_operation_s_and_it_owns_its_parameter() {
        let schema = operation::Flip.schema();
        let Kind::Choice { choices, default } = schema.param(ORIENTATION_PARAM).unwrap().kind
        else {
            panic!("the orientation is a choice");
        };
        // The same nine in the same order, darktable's values; the four options whose
        // labels differ from the operation's names are its `auto`, `none`, `rotate_cw_90`
        // and `rotate_ccw_90`.
        assert_eq!(choices, operation::ORIENTATIONS);
        let renamed = [0, 1, 6, 7];
        assert_eq!(choices.len(), ORIENTATIONS.len());
        for (index, (ours, theirs)) in ORIENTATIONS.iter().zip(choices).enumerate() {
            assert_eq!(ours == theirs, !renamed.contains(&index), "{ours}");
        }
        assert_eq!(default, 0);
        let params: Vec<&str> = schema.params.iter().map(|p| p.name).collect();
        assert_eq!(params, [ORIENTATION_PARAM]);
    }

    /// Its four turns are cursors of the Geometry group, after Rotate and Perspective's, in
    /// the order of its buttons, each running its button's action on a click with its
    /// button's icon and no key (decision 161), and it has no well items; the check accepts
    /// them.
    #[test]
    fn its_four_actions_are_cursors_of_geometry() {
        let cursors: Vec<_> = (DEFINITION.tool.cursors.iter())
            .map(|own| {
                let def = own.cursor;
                (def.id, def.group, def.order, def.icon, def.key, own.does)
            })
            .collect();
        let expected: Vec<_> = (ACTIONS.iter().zip([400, 500, 600, 700]))
            .zip([
                "rotate-left",
                "rotate-right",
                "flip-horizontal",
                "flip-vertical",
            ])
            .map(|((&action, order), icon)| {
                let does = CursorDoes::Action(action);
                (action, CursorGroup::Geometry, order, icon, None, does)
            })
            .collect();
        assert_eq!(cursors, expected);
        assert!(DEFINITION.tool.well.is_empty());
        assert_eq!(DEFINITION.check(), Ok(()));
    }

    /// Row F3: auto writes nothing; every other option writes the operation's choice of
    /// the same index.
    #[test]
    fn f3_each_option_writes_the_operation_s_choice() {
        for image in images() {
            let base = Base::new(OPERATIONS, &image);
            for (index, _) in ORIENTATIONS.iter().enumerate() {
                let mut values = ToolValues::new();
                values.set(TRANSFORM, ControlValue::Choice(index as u32));
                let values = values
                    .off_defaults(&Orientation.defaults(&image, &Base::new(OPERATIONS, &image)));
                let written = Orientation.bind(&values, &image, &base);
                let expected = (index != 0)
                    .then(|| Setting::new(FLIP, ORIENTATION_PARAM, Value::Choice(index as u32)));
                assert_eq!(written, expected.into_iter().collect::<Vec<_>>());
            }
        }
    }

    /// darktable's page without its guides widget: the transform row with its four
    /// buttons inline, and nothing else.
    #[test]
    fn its_page_is_the_transform_row_alone() {
        let rows: Vec<&Row> = DEFINITION.rows().collect();
        let [
            Row::Line {
                start: LineStart::Control(control),
                readouts: [],
                end,
            },
        ] = rows[..]
        else {
            panic!("{rows:?}");
        };
        assert_eq!(*control, TRANSFORM);
        let ids: Vec<&str> = end.iter().map(End::id).collect();
        assert_eq!(ids, ACTIONS);
    }

    /// darktable's `do_rotate`, `_flip_h` and `_flip_v`, restated line for line from
    /// `flip.c` with its `dt_image_orientation_t` values.
    fn darktable(action: &str, mut orientation: u8) -> u8 {
        const ORIENTATION_FLIP_Y: u8 = 1;
        const ORIENTATION_FLIP_X: u8 = 2;
        const ORIENTATION_SWAP_XY: u8 = 4;
        const ORIENTATION_FLIP_VERTICALLY: u8 = ORIENTATION_FLIP_Y;
        const ORIENTATION_FLIP_HORIZONTALLY: u8 = ORIENTATION_FLIP_X;
        let do_rotate = |mut orientation: u8, cw: u32| {
            if cw == 0 {
                if orientation & ORIENTATION_SWAP_XY != 0 {
                    orientation ^= ORIENTATION_FLIP_Y;
                } else {
                    orientation ^= ORIENTATION_FLIP_X;
                }
            } else if orientation & ORIENTATION_SWAP_XY != 0 {
                orientation ^= ORIENTATION_FLIP_X;
            } else {
                orientation ^= ORIENTATION_FLIP_Y;
            }
            orientation ^ ORIENTATION_SWAP_XY
        };
        match action {
            "rotate_90_anticlockwise" => do_rotate(orientation, 0),
            "rotate_90_clockwise" => do_rotate(orientation, 1),
            "flip_horizontally" => {
                if orientation & ORIENTATION_SWAP_XY != 0 {
                    orientation ^= ORIENTATION_FLIP_VERTICALLY;
                } else {
                    orientation ^= ORIENTATION_FLIP_HORIZONTALLY;
                }
                orientation
            }
            "flip_vertically" => {
                if orientation & ORIENTATION_SWAP_XY != 0 {
                    orientation ^= ORIENTATION_FLIP_HORIZONTALLY;
                } else {
                    orientation ^= ORIENTATION_FLIP_VERTICALLY;
                }
                orientation
            }
            other => panic!("{other}"),
        }
    }

    /// Row F6: each button on each of the eight orientations writes darktable's, and on
    /// auto composes with the photo's own, as darktable reads `ORIENTATION_NULL`.
    #[test]
    fn f6_each_button_composes_as_darktable_s() {
        let photo = |bits: u8| {
            let mut image = crate::testing::image();
            image.camera.as_mut().unwrap().orientation = bits;
            image
        };
        for action in ACTIONS {
            for bits in 0..8u8 {
                assert_eq!(
                    turn(action, bits),
                    Some(darktable(action, bits)),
                    "{action} {bits}"
                );
                // Shown as itself, or as auto on a photo whose EXIF gives it.
                for (choice, image) in [(u32::from(bits) + 1, photo(0)), (0, photo(bits))] {
                    let mut values = Orientation.defaults(&image, &Base::new(OPERATIONS, &image));
                    values.set(TRANSFORM, ControlValue::Choice(choice));
                    let read = PublishedValues::new();
                    let writes = Orientation.action(action, &values, &read, &image).unwrap();
                    let expected = u32::from(darktable(action, bits)) + 1;
                    assert_eq!(
                        writes.get(TRANSFORM),
                        Some(&ControlValue::Choice(expected)),
                        "{action} on {choice}"
                    );
                    assert_eq!(writes.iter().count(), 1);
                }
            }
        }
        assert_eq!(turn("auto_tune", 0), None);
        // A quarter turn four times, or a mirror twice, comes back.
        for bits in 0..8u8 {
            let four = (0..4).fold(bits, |o, _| turn("rotate_90_clockwise", o).unwrap());
            assert_eq!(four, bits);
            let back = turn(
                "rotate_90_anticlockwise",
                turn("rotate_90_clockwise", bits).unwrap(),
            )
            .unwrap();
            assert_eq!(back, bits);
        }
    }
}
