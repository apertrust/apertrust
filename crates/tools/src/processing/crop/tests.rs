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

use apertrust_operations::OPERATIONS;
use apertrust_operations::crop::Crop as Operation;
use apertrust_plugin::{Kind, Operation as _};

use super::*;
use crate::check;
use crate::testing::DarktableSlider;

/// A colour raw's context whose crop input is `width` × `height`.
fn photo(width: u32, height: u32) -> ImageContext {
    let mut image = crate::testing::image();
    image.width = width;
    image.height = height;
    image.region = [0, 0, width, height];
    image.stage = Some([width, height]);
    image
}

/// Every control, the tool's defaults with `set` over them.
fn every(set: &[(&'static str, f32)]) -> Controls {
    static BASE: std::sync::OnceLock<Base> = std::sync::OnceLock::new();
    let image = photo(6000, 4000);
    let base = BASE.get_or_init(|| Base::new(OPERATIONS, &image));
    let mut values = Crop.defaults(&image, base);
    for (control, value) in set {
        values.set(control, ControlValue::Number(*value));
    }
    values
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&Crop], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [
        crate::testing::image(),
        ImageContext::full(8, 8),
        photo(6000, 4000),
        photo(4000, 6000),
    ] {
        let problems = check::sweep(&Crop, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// While Crop is off its photo mode's drag starts from its defaults, here the whole
/// photo, with the aspect's terms it keeps, as its Aspect row shows them.
#[test]
fn off_its_frame_is_whole_at_its_terms() {
    let image = ImageContext::full(6000, 4000);
    let mut kept = Crop.defaults(&image, &Base::new(OPERATIONS, &image));
    for (control, value) in [
        ("left", 20.0),
        ("right", 20.0),
        (RATIO_D, 3.0),
        (RATIO_N, 2.0),
    ] {
        kept.set(control, ControlValue::Number(value));
    }
    let mut off = Crop.defaults(&image, &Base::new(OPERATIONS, &image));
    off.set(RATIO_D, ControlValue::Number(3.0));
    off.set(RATIO_N, ControlValue::Number(2.0));
    assert_eq!(
        Crop.off_values(&kept, &image, &Base::new(OPERATIONS, &image)),
        off
    );
}

/// Its frame on the photo (decision 124): the photo mode `crop`, crop's `uncropped` view,
/// a drag and a right-click, the guides by Show guides; its cursor in the Crop group on C;
/// its button after the flip at the Aspect row's end. The check accepts them.
#[test]
fn its_photo_mode_has_a_cursor_and_a_button() {
    assert_eq!(
        DEFINITION.adjust,
        [AdjustDef {
            id: "crop",
            operation: "crop",
            view: Some("uncropped"),
            gestures: &[Gesture::Area],
            secondary: &[Gesture::Area],
            guides: Some("show_guides"),
            level_grid: false,
            reads: None,
            scroll: false,
        }]
    );
    assert!(Operation.manifest().photo_mode_views.contains(&"uncropped"));
    let [cursor] = DEFINITION.tool.cursors else {
        panic!("one cursor: {:?}", DEFINITION.tool.cursors);
    };
    assert_eq!(
        (cursor.cursor.id, cursor.does, cursor.cursor.group),
        ("crop", CursorDoes::Mode("crop"), CursorGroup::Crop)
    );
    assert_eq!((cursor.cursor.key, cursor.cursor.order), (Some("C"), 100));
    assert_eq!(cursor.cursor.icon, "crop");
    let Row::Preset { end, .. } = &ROWS[0] else {
        panic!("the Aspect row first");
    };
    assert!(matches!(
        end,
        [
            End::Action(ActionEnd { id: FLIP, .. }),
            End::Mode(ModeEnd {
                id: "crop",
                icon: ButtonIcon::Crop,
                unported: false
            })
        ]
    ));
}

/// It owns every parameter of the operation, under its field's name.
#[test]
fn it_owns_every_parameter() {
    let params: Vec<&str> = Operation.schema().params.iter().map(|p| p.name).collect();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    assert_eq!(owned, params);
    let Kind::Int { default, .. } = Operation.schema().param(RATIO_D_PARAM).unwrap().kind else {
        panic!("ratio_d is a whole number");
    };
    assert_eq!(default, -1);
}

/// The sliders against darktable's (`gui_init`, `crop.c:1417-1443`): each margin's range
/// darktable's 0 to 1 as `commit_params` clamps it, 0.99 at most for Left and Top and
/// 0.01 at least for Right and Bottom, shown by 100, Right and Bottom by −100 and 100; four
/// digits less the two `%` takes; the soft range following the opposite margin, here at
/// its default.
#[test]
fn its_sliders_are_darktable_s() {
    let darktable = [
        DarktableSlider::new("left", (0.0, 0.99), 2)
            .soft(0.0, 0.99)
            .shown_as(100.0, 0.0),
        DarktableSlider::new("right", (0.01, 1.0), 2)
            .soft(0.01, 1.0)
            .shown_as(-100.0, 100.0),
        DarktableSlider::new("top", (0.0, 0.99), 2)
            .soft(0.0, 0.99)
            .shown_as(100.0, 0.0),
        DarktableSlider::new("bottom", (0.01, 1.0), 2)
            .soft(0.01, 1.0)
            .shown_as(-100.0, 100.0),
    ];
    let differences = crate::testing::slider_differences(&Crop, &DEFINITION.defaults(), &darktable);
    assert!(differences.is_empty(), "{differences:#?}");
    // Right at 30 %: Left's soft top is darktable's right edge less 1 %, 69 %.
    let moved = [
        DarktableSlider::new("left", (0.0, 0.99), 2)
            .soft(0.0, 0.69)
            .shown_as(100.0, 0.0),
        DarktableSlider::new("right", (0.01, 1.0), 2)
            .soft(0.01, 1.0)
            .shown_as(-100.0, 100.0),
        DarktableSlider::new("top", (0.0, 0.99), 2)
            .soft(0.0, 0.99)
            .shown_as(100.0, 0.0),
        DarktableSlider::new("bottom", (0.01, 1.0), 2)
            .soft(0.01, 1.0)
            .shown_as(-100.0, 100.0),
    ];
    let range = Crop.range("left", &every(&[("right", 30.0)])).unwrap();
    assert_eq!((range.min, range.max, range.soft), (0.0, 69.0, (0.0, 69.0)));
    assert_eq!(range.step, moved[0].step());
}

/// darktable's aspects, 22 and 5.8's 1.91:1, in its sorted order, from freehand and the
/// original image to the least square, each pair once.
#[test]
fn the_aspect_list_is_darktables_in_its_order() {
    assert_eq!(OPTIONS.len(), 23);
    let ratios: Vec<f32> = ASPECTS[2..]
        .iter()
        .map(|(_, [d, n])| (*d).max(*n) as f32 / (*d).min(*n) as f32)
        .collect();
    assert!(
        ratios.windows(2).all(|pair| pair[0] < pair[1]),
        "{ratios:?}"
    );
    for (id, [d, n]) in ASPECTS {
        let written = Crop.preset(ASPECT, id, &photo(6000, 4000)).unwrap();
        assert_eq!(ratio(&written), [d, n], "{id}");
        assert_eq!(
            Crop.matching(ASPECT, &written, &photo(6000, 4000))
                .as_deref(),
            Some(id)
        );
    }
}

/// An option matches by `ratio_d`'s magnitude, so the flip shows the same option; −1:−1
/// is freehand, what the operation renders; any other pair is Custom.
#[test]
fn matching_ignores_the_flip_and_takes_minus_one_as_freehand() {
    let image = photo(6000, 4000);
    let at = |d: f32, n: f32| every(&[(RATIO_D, d), (RATIO_N, n)]);
    assert_eq!(
        Crop.matching(ASPECT, &at(3.0, 2.0), &image).as_deref(),
        Some("ratio_3_2")
    );
    assert_eq!(
        Crop.matching(ASPECT, &at(-3.0, 2.0), &image).as_deref(),
        Some("ratio_3_2")
    );
    assert_eq!(
        Crop.matching(ASPECT, &at(-1.0, 0.0), &image).as_deref(),
        Some("original_image")
    );
    assert_eq!(
        Crop.matching(ASPECT, &at(-1.0, -1.0), &image).as_deref(),
        Some("freehand")
    );
    assert_eq!(
        Crop.matching(ASPECT, &at(7.0, 3.0), &image).as_deref(),
        None
    );
    assert_eq!(
        Crop.custom(ASPECT, &at(-7.0, 3.0), &image),
        Some(vec![("d", 7.0), ("n", 3.0)])
    );
}

/// A follow write on a frame already at its aspect and aligned changes nothing, whatever
/// moved: the frame at 3:2, 16:9 and 7:5, landscape and portrait, after each margin and
/// each term.
#[test]
fn follow_writes_nothing_on_a_frame_at_its_aspect() {
    for (stage, ratio) in [
        ([6000, 4000], [3, 2]),
        ([6000, 4000], [16, 9]),
        ([4000, 6000], [16, 9]),
        ([6000, 4000], [-16, 9]),
        ([6001, 4003], [7, 5]),
    ] {
        let image = photo(stage[0], stage[1]);
        let mut values = every(&[(RATIO_D, ratio[0] as f32), (RATIO_N, ratio[1] as f32)]);
        // The frame an option sets, then settled once more, as a drag's first step does.
        for _ in 0..2 {
            for (control, value) in Crop.follow(RATIO_D, &values, &image).iter() {
                values.set(control, value.clone());
            }
        }
        for control in MARGINS.into_iter().chain([RATIO_D, RATIO_N]) {
            let writes = Crop.follow(control, &values, &image);
            assert!(
                writes.is_empty(),
                "{ratio:?} on {stage:?} after {control}: {writes:?}"
            );
        }
    }
}

/// Freehand and −1:−1 hold no frame: nothing follows.
#[test]
fn in_freehand_nothing_follows() {
    let image = photo(6000, 4000);
    for ratio in [[0.0, 0.0], [-1.0, -1.0]] {
        let values = every(&[(RATIO_D, ratio[0]), (RATIO_N, ratio[1]), ("left", 20.0)]);
        for control in MARGINS.into_iter().chain([RATIO_D, RATIO_N]) {
            assert!(Crop.follow(control, &values, &image).is_empty());
        }
    }
}

/// A margin moved at 3:2 sets the other two at the aspect about the frame's centre, itself
/// left where the aspect keeps it, darktable's `gui_changed` then `_commit_box`.
#[test]
fn a_margin_moved_at_an_aspect_sets_the_other_two() {
    let image = photo(6000, 4000);
    let values = every(&[(RATIO_D, 3.0), (RATIO_N, 2.0), ("left", 20.0)]);
    let writes = Crop.follow("left", &values, &image);
    let mut moved: Vec<&str> = writes.iter().map(|(control, _)| control).collect();
    moved.sort_unstable();
    assert_eq!(moved, ["bottom", "top"]);
    // A width of 4800 at 3:2 is 3200 high, 400 from each edge of 4000: 10 %.
    for margin in ["top", "bottom"] {
        assert!((writes.number(margin) - 10.0).abs() < 1e-3, "{writes:?}");
    }
}

/// Each control off its default sets its parameter: a margin its edge, Right and Bottom
/// from the far edge; a term as a whole number. At the defaults nothing.
#[test]
fn it_binds_each_margin_as_its_edge() {
    let image = photo(6000, 4000);
    let base = Base::new(OPERATIONS, &image);
    assert!(Crop.bind(&ToolValues::new(), &image, &base).is_empty());
    let mut values = ToolValues::new();
    for (control, value) in [
        ("left", 10.0),
        ("right", 20.0),
        ("bottom", 5.0),
        (RATIO_D, -3.0),
    ] {
        values.set(control, ControlValue::Number(value));
    }
    let values = values.off_defaults(&Crop.defaults(&image, &Base::new(OPERATIONS, &image)));
    let bound = Crop.bind(&values, &image, &base);
    assert_eq!(
        bound,
        [
            Setting::new(CROP, "cx", Value::Float(0.1)),
            Setting::new(CROP, "cw", Value::Float(0.8)),
            Setting::new(CROP, "ch", Value::Float(0.95)),
            Setting::new(CROP, "ratio_d", Value::Int(-3)),
        ]
    );
}

/// The flip runs at an aspect; its button shows the frame's way up.
#[test]
fn the_flip_needs_an_aspect_and_shows_the_frame_s_way_up() {
    let image = photo(6000, 4000);
    for ratio in [[0.0, 0.0], [-1.0, -1.0]] {
        let values = every(&[(RATIO_D, ratio[0]), (RATIO_N, ratio[1])]);
        assert!(!Crop.available(FLIP, &values, &image));
        let read = PublishedValues::new();
        assert_eq!(Crop.action(FLIP, &values, &read, &image), None);
    }
    let landscape = every(&[(RATIO_D, 3.0), (RATIO_N, 2.0)]);
    assert!(Crop.available(FLIP, &landscape, &image));
    assert_eq!(Crop.action_on(FLIP, &landscape, &image), Some(false));
    let tall = every(&[("left", 40.0), ("right", 40.0)]);
    assert_eq!(Crop.action_on(FLIP, &tall, &image), Some(true));
}

/// The last aspect's two settings and Show guides', as the schema declares them: each term
/// a whole number from 0 to 2²⁴, 1:0 at first, the original image; Show guides off,
/// darktable's unset `autoshow`.
#[test]
fn crop_s_settings_are_the_schemas() {
    use apertrust_base::settings::Kind;
    for (term, first) in REMEMBERED.into_iter().zip(ORIGINAL) {
        let declared = crate::settings::setting(CROP, term).unwrap();
        let Kind::Number(number) = declared.kind() else {
            panic!("{term} is no number");
        };
        assert_eq!((number.min, number.max), (Some(0.0), Some(TERMS)));
        assert_eq!((number.step, number.decimals), (Some(1.0), Some(0)));
        // A whole number, kept as TOML's integer.
        assert_eq!(
            declared.default_value().and_then(|v| v.as_integer()),
            Some(i64::from(first))
        );
    }
    let guides = crate::settings::setting(CROP, SHOW_GUIDES).unwrap();
    assert!(matches!(guides.kind(), Kind::Boolean));
    assert_eq!(
        guides.default_value().and_then(|v| v.as_bool()),
        Some(false)
    );
    assert!(DEFINITION.tool.setting(SHOW_GUIDES).is_some());
}

/// darktable's `_crop_handle_flip` (`crop.c:1235-1250`) restated on the operation's
/// fractions, `[cx, cy, cw, ch]`, in f32 as darktable computes them.
fn crop_handle_flip(p: [f32; 4], action: &str) -> [f32; 4] {
    let [cx, cy, cw, ch] = p;
    match action {
        "flip_horizontally" => [1.0 - cw, cy, 1.0 - cx, ch],
        "flip_vertically" => [cx, 1.0 - ch, cw, 1.0 - cy],
        "rotate_90_clockwise" => [1.0 - ch, cx, 1.0 - cy, cw],
        "rotate_90_anticlockwise" => [cy, 1.0 - cw, ch, 1.0 - cx],
        _ => unreachable!("{action}"),
    }
}

/// The margins, `MARGINS`' order, that `set` gives on a grid: each margin 0, 7.5, 20 and
/// 41 %, each pair kept from passing.
fn grid() -> Vec<[f32; 4]> {
    let steps = [0.0, 7.5, 20.0, 41.0];
    let mut margins = Vec::new();
    for left in steps {
        for right in steps {
            for top in steps {
                for bottom in steps {
                    margins.push([left, right, top, bottom]);
                }
            }
        }
    }
    margins
}

/// Each of Orientation's four actions on a grid of margins moves the edges as darktable's
/// `_crop_handle_flip` does, to an f32 step of the fractions.
#[test]
fn turned_is_crop_handle_flip() {
    for margins in grid() {
        let set: Vec<_> = MARGINS.into_iter().zip(margins).collect();
        let [left, top, right, bottom] = edges(&every(&set));
        let p = [left, top, right, bottom];
        for action in orientation::ACTIONS {
            let turned = turned(margins, action).unwrap();
            let set: Vec<_> = MARGINS.into_iter().zip(turned).collect();
            let expected = crop_handle_flip(p, action);
            for (got, expected) in edges(&every(&set)).iter().zip(expected) {
                assert!(
                    (got - expected).abs() <= 1e-6,
                    "{action} of {margins:?}: {turned:?}"
                );
            }
        }
    }
    assert_eq!(turned([1.0, 2.0, 3.0, 4.0], "spin"), None);
}

/// A turn and its inverse, and each mirror twice, give the margins back exactly.
#[test]
fn turned_and_back_is_the_identity() {
    for margins in grid() {
        let twice = |first, second| turned(turned(margins, first).unwrap(), second).unwrap();
        assert_eq!(
            twice("rotate_90_clockwise", "rotate_90_anticlockwise"),
            margins
        );
        assert_eq!(
            twice("rotate_90_anticlockwise", "rotate_90_clockwise"),
            margins
        );
        assert_eq!(twice("flip_horizontally", "flip_horizontally"), margins);
        assert_eq!(twice("flip_vertically", "flip_vertically"), margins);
    }
}

/// A whole frame, at any aspect, as a crop never edited or off is, is left alone, as
/// darktable's early return leaves it; so is any action not Orientation's.
#[test]
fn a_whole_frame_is_left_alone() {
    let image = photo(6000, 4000);
    for ratio in [[-1.0, -1.0], [0.0, 0.0], [3.0, 2.0]] {
        let values = every(&[(RATIO_D, ratio[0]), (RATIO_N, ratio[1])]);
        for action in orientation::ACTIONS {
            let writes = Crop.after_action(orientation::ORIENTATION, action, &values, &image);
            assert_eq!(writes, None, "{ratio:?} {action}");
        }
    }
    let values = every(&[("left", 20.0)]);
    let image = &image;
    assert_eq!(
        Crop.after_action("exposure", "rotate_90_clockwise", &values, image),
        None
    );
    assert_eq!(
        Crop.after_action(orientation::ORIENTATION, "spin", &values, image),
        None
    );
}

/// 3:2 off centre on a landscape photo, after `rotate_90_clockwise`, writes every margin at
/// `_crop_handle_flip`'s, the terms kept: darktable's `_commit_box` returns at once inside
/// the `gui_update` that follows, so its crop is stored unaligned on the portrait stage
/// and lies there at 2:3, the frame's way up turned with the photo.
#[test]
fn after_action_writes_darktable_s_margins_unaligned() {
    let image = photo(6000, 4000);
    let set = [
        (RATIO_D, 3.0),
        (RATIO_N, 2.0),
        ("left", 10.0),
        ("right", 30.0),
        ("top", 12.5),
        ("bottom", 27.5),
    ];
    let values = every(&set);
    let writes = Crop
        .after_action(
            orientation::ORIENTATION,
            "rotate_90_clockwise",
            &values,
            &image,
        )
        .unwrap();
    let written: Vec<(&str, f32)> = (writes.iter())
        .map(|(control, value)| match value {
            ControlValue::Number(value) => (control, *value),
            other => panic!("{control}: {other:?}"),
        })
        .collect();
    assert_eq!(
        written,
        [
            ("bottom", 30.0),
            ("left", 27.5),
            ("right", 12.5),
            ("top", 10.0)
        ]
    );
    // 3600 × 2400 of 6000 × 4000, turned: 2400 × 3600 of 4000 × 6000, 2:3 within the
    // window's truncation to whole pixels and the export's alignment to 2 and 3.
    let mut after = values.clone();
    for (control, value) in writes.iter() {
        after.set(control, value.clone());
    }
    let portrait = photo(4000, 6000);
    let [_, _, width, height] = exported(&after, &portrait);
    assert!(
        2400 - width <= 2 && 3600 - height <= 3,
        "{width} × {height}"
    );
    assert_eq!(Crop.action_on(FLIP, &after, &portrait), Some(true));
}

/// Its way up and its aspects are in the Crop group's list, the way up first as the
/// wireframe draws them (decision 161); the check accepts them.
#[test]
fn its_well_items_are_the_way_up_then_the_aspects() {
    assert_eq!(
        DEFINITION.tool.well,
        [
            WellItem {
                group: CursorGroup::Crop,
                order: 100,
                entry: WellEntry::Action(FLIP),
            },
            WellItem {
                group: CursorGroup::Crop,
                order: 200,
                entry: WellEntry::Preset(ASPECT),
            },
        ]
    );
    assert_eq!(DEFINITION.check(), Ok(()));
}
