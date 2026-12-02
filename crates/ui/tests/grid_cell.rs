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

//! The grid cell and the Browser's cells (`docs/gui.md`, The Browser, The cell): the
//! picture fitted or filling its square, the rings round it, the corner marks that always
//! show, the caption and its first line's clicks, the No preview yet plate, what screen
//! readers hear, and the panel's keys.

use apertrust_ui::components::{
    Browser, BrowserAction, CellAction, CellPicture, CellRating, CellStatus, ColourLabel,
    ColourLabels, GridCell, RatingNotes, Thumb, set_rating_notes,
};
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::{HasPopup, Role, Toggled};
use egui::{Key, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

fn install(ctx: &egui::Context) {
    apertrust_ui::install(ctx, Theme::default());
}

/// What a cell was given, to draw one.
#[derive(Clone, Copy)]
struct Cell {
    edited: bool,
    view_only: bool,
    /// On a camera card.
    card: bool,
    unreadable: bool,
    selected: bool,
    active: bool,
    labels: bool,
    side: f32,
    rating: Option<CellRating>,
    reject_activation: bool,
    /// The thumbnail came with no picture.
    no_preview: bool,
    /// Square thumbnails.
    square: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            edited: false,
            view_only: false,
            card: false,
            unreadable: false,
            selected: false,
            active: false,
            labels: true,
            side: GridCell::MEDIUM,
            rating: None,
            reject_activation: false,
            no_preview: false,
            square: false,
        }
    }
}

/// Three stars, not rejected, red and blue.
fn rated() -> Option<CellRating> {
    Some(CellRating {
        stars: 3,
        rejected: false,
        labels: ColourLabels::of([ColourLabel::Red, ColourLabel::Blue]),
    })
}

/// A cell drawn as `state` says, 10 points in, and what its first line reported.
fn cell(state: Cell) -> Harness<'static, Vec<CellAction>> {
    named_cell(state, RatingNotes::default())
}

/// [`cell`] with the person's `notes` for the ratings and labels.
fn named_cell(state: Cell, notes: RatingNotes) -> Harness<'static, Vec<CellAction>> {
    Harness::builder()
        .with_size(egui::vec2(160.0, 200.0))
        .with_context_setup(move |ctx| {
            install(ctx);
            set_rating_notes(ctx, notes);
        })
        .build_ui_state(
            move |ui, actions: &mut Vec<CellAction>| {
                let status = if state.unreadable {
                    Some(CellStatus::Unreadable("not an Apertrust edit"))
                } else if state.view_only {
                    Some(CellStatus::ViewOnly)
                } else if state.card {
                    Some(CellStatus::Card)
                } else {
                    None
                };
                ui.add_space(10.0);
                let output = GridCell::new("IMG_2041.ARW")
                    .side(state.side)
                    .labels(state.labels)
                    .rating(state.rating)
                    .edited(state.edited)
                    .status(status)
                    .selected(state.selected)
                    .active(state.active)
                    .show(ui);
                actions.extend(output.action);
                if state.reject_activation {
                    assert!(
                        !output.response.clicked() && !output.response.double_clicked(),
                        "caption button activated its parent cell"
                    );
                }
            },
            Vec::new(),
        )
}

/// The texts the harness painted, in order.
fn painted<T>(harness: &Harness<'_, T>) -> Vec<String> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

/// The pictures painted: icons and thumbnails.
fn meshes<T>(harness: &Harness<'_, T>) -> usize {
    harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| matches!(clipped.shape, Shape::Mesh(_)))
        .count()
}

/// The rings round the picture: their rectangles, widths and colours, the strokes painted
/// outside a rectangle.
fn rings<T>(harness: &Harness<'_, T>) -> Vec<(egui::Rect, f32, egui::Color32)> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect)
                if rect.stroke_kind == egui::StrokeKind::Outside && rect.stroke.width > 0.0 =>
            {
                Some((rect.rect, rect.stroke.width, rect.stroke.color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_corner_marks_show_always_with_labels_on_or_off_and_nothing_more_on_hover() {
    // The pencil, the lock and the warning each one more picture than a plain cell has.
    let count = |state: Cell| {
        let mut harness = cell(state);
        harness.run();
        meshes(&harness)
    };
    for labels in [true, false] {
        let plain = count(Cell {
            labels,
            ..Cell::default()
        });
        for state in [
            Cell {
                edited: true,
                labels,
                ..Cell::default()
            },
            Cell {
                view_only: true,
                labels,
                ..Cell::default()
            },
            Cell {
                unreadable: true,
                labels,
                ..Cell::default()
            },
        ] {
            assert_eq!(count(state), plain + 1, "labels {labels}");
        }
        assert_eq!(
            count(Cell {
                edited: true,
                view_only: true,
                labels,
                ..Cell::default()
            }),
            plain + 2
        );
    }
    // On hover the cell shows no more than at rest: no file type, no row of marks.
    let mut harness = cell(Cell {
        edited: true,
        ..Cell::default()
    });
    harness.run();
    let (texts, pictures) = (painted(&harness), meshes(&harness));
    harness.get_by_label("IMG_2041.ARW").hover();
    harness.run();
    assert_eq!(meshes(&harness), pictures);
    // The tooltip follows the pointer; the cell's own texts come first.
    assert_eq!(painted(&harness)[..texts.len()], texts[..]);
    assert!(!painted(&harness).iter().any(|text| text == "ARW"));
}

/// A cell drawn with a thumbnail `size` pixels made into a texture, or with none, filling
/// its square or not, and the texture's id.
fn pictured(
    size: Option<[usize; 2]>,
    square: bool,
    state: Cell,
) -> (Harness<'static, ()>, egui::TextureId) {
    let texture = std::sync::Arc::new(std::sync::OnceLock::<egui::TextureHandle>::new());
    let made = std::sync::Arc::clone(&texture);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(160.0, 200.0))
        .with_context_setup(install)
        .build_ui(move |ui| {
            let [w, h] = size.unwrap_or([3, 2]);
            let handle = made.get_or_init(|| {
                let image = egui::ColorImage::new([w, h], vec![egui::Color32::RED; w * h]);
                ui.ctx()
                    .load_texture("thumbnail", image, egui::TextureOptions::LINEAR)
            });
            let picture = size.map(|_| CellPicture {
                texture: handle.id(),
                size: handle.size_vec2(),
            });
            ui.add_space(10.0);
            GridCell::new("IMG_2041.ARW")
                .picture(picture)
                .no_preview(state.no_preview)
                .square(square)
                .selected(state.selected)
                .active(state.active)
                .labels(state.labels)
                .show(ui);
        });
    harness.run();
    let id = texture.get().expect("made on the first frame").id();
    (harness, id)
}

/// The rectangles meshes of `texture` cover, and the part of the texture each draws.
fn drawn(harness: &Harness<'_, ()>, texture: egui::TextureId) -> Vec<(egui::Rect, egui::Rect)> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) if mesh.texture_id == texture => {
                let (mut lo, mut hi) = (egui::pos2(1.0, 1.0), egui::pos2(0.0, 0.0));
                for vertex in &mesh.vertices {
                    lo = lo.min(vertex.uv);
                    hi = hi.max(vertex.uv);
                }
                Some((mesh.calc_bounds(), egui::Rect::from_min_max(lo, hi)))
            }
            _ => None,
        })
        .collect()
}

/// The cell's square: its top, as wide as it is.
fn square_of(harness: &Harness<'_, ()>) -> egui::Rect {
    let cell = harness.get_by_label("IMG_2041.ARW").rect();
    egui::Rect::from_min_size(cell.min, egui::vec2(cell.width(), cell.width()))
}

#[test]
fn a_picture_is_fitted_at_its_square_s_bottom_centre_with_no_frame_round_it() {
    let near = |a: egui::Rect, b: egui::Rect| {
        (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01
    };
    // A landscape picture is as wide as the square and sits on its bottom.
    let (harness, texture) = pictured(Some([3, 2]), false, Cell::default());
    let [(picture, uv)] = drawn(&harness, texture)[..] else {
        panic!("the thumbnail drawn once: {:?}", drawn(&harness, texture));
    };
    let square = square_of(&harness);
    let expected = egui::Rect::from_min_max(
        egui::pos2(square.left(), square.bottom() - 80.0),
        square.max,
    );
    assert!(near(picture, expected), "{picture:?} in {square:?}");
    assert!(near(
        uv,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
    ));
    // Nothing is painted round it: no box, no border, no ring while not selected.
    assert!(rings(&harness).is_empty(), "{:?}", rings(&harness));
    // A filled box would lie inside the window's own ground.
    let cell = harness.get_by_label("IMG_2041.ARW").rect().expand(8.0);
    let boxes: Vec<egui::Rect> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill != egui::Color32::TRANSPARENT => Some(rect.rect),
            _ => None,
        })
        .filter(|rect| cell.contains_rect(*rect))
        .collect();
    assert!(boxes.is_empty(), "a box behind the picture: {boxes:?}");
    // A portrait one is as tall as the square, centred across it.
    let (harness, texture) = pictured(Some([2, 3]), false, Cell::default());
    let [(picture, _)] = drawn(&harness, texture)[..] else {
        panic!("drawn once");
    };
    let square = square_of(&harness);
    assert!(
        (picture.height() - 120.0).abs() < 0.01 && (picture.width() - 80.0).abs() < 0.01,
        "{picture:?}"
    );
    assert!((picture.center().x - square.center().x).abs() < 0.01);
    assert_eq!(picture.bottom(), square.bottom());

    // With square thumbnails it fills the square, cut evenly at its longer sides.
    let (harness, texture) = pictured(Some([3, 2]), true, Cell::default());
    let [(picture, uv)] = drawn(&harness, texture)[..] else {
        panic!("drawn once");
    };
    assert!(near(picture, square_of(&harness)), "{picture:?}");
    assert!(
        (uv.min.x - 1.0 / 6.0).abs() < 0.01 && (uv.max.x - 5.0 / 6.0).abs() < 0.01,
        "{uv:?}"
    );
    assert!((uv.min.y, uv.max.y) == (0.0, 1.0), "{uv:?}");

    // The picture stands in for the name in its square; the caption still names it.
    let (harness, _) = pictured(Some([3, 2]), false, Cell::default());
    assert_eq!(painted(&harness), ["IMG_2041.ARW"]);
    // Without one the name stands in a box of the square's size, and in the caption.
    let (harness, texture) = pictured(None, false, Cell::default());
    assert!(drawn(&harness, texture).is_empty());
    assert_eq!(painted(&harness), ["IMG_2041.ARW", "IMG_2041.ARW"]);
}

/// A cell for the file `name` drawn as `state` says in the theme `which`, with no picture,
/// 10 points in, its tooltip shown at once, and whether each frame's click picked the
/// photo or was on its empty space.
fn plated(which: Builtin, name: &'static str, state: Cell) -> Harness<'static, Vec<(bool, bool)>> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(state.side + 40.0, state.side + 80.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            move |ui, clicks: &mut Vec<(bool, bool)>| {
                ui.add_space(10.0);
                let output = GridCell::new(name)
                    .no_preview(state.no_preview)
                    .side(state.side)
                    .labels(state.labels)
                    .square(state.square)
                    .edited(state.edited)
                    .selected(state.selected)
                    .active(state.active)
                    .show(ui);
                if output.clicked || output.empty {
                    clicks.push((output.clicked, output.empty));
                }
            },
            Vec::new(),
        );
    harness.run();
    harness
}

/// The cell drawn as `state` says with no picture and its thumbnail come without one.
fn no_preview(state: Cell) -> Harness<'static, Vec<(bool, bool)>> {
    plated(
        Builtin::Dark,
        "IMG_2041.ARW",
        Cell {
            no_preview: true,
            ..state
        },
    )
}

/// The filled rectangles of `colours` painted inside the cell named `name`: its plate or
/// its name's box.
fn filled<T>(harness: &Harness<'_, T>, name: &str, colours: &[egui::Color32]) -> Vec<egui::Rect> {
    let cell = harness.get_by_label(name).rect().expand(8.0);
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if colours.contains(&rect.fill) => Some(rect.rect),
            _ => None,
        })
        .filter(|rect| cell.contains_rect(*rect))
        .collect()
}

/// The plate, or the name's box: the `sunken` rectangle in the dark theme.
fn plate_of<T>(harness: &Harness<'_, T>) -> egui::Rect {
    let t = Theme::builtin(Builtin::Dark);
    let [plate] = filled(harness, "IMG_2041.ARW", &[t.colors.sunken])[..] else {
        panic!("one plate");
    };
    plate
}

/// The texts painted, each with where it lies.
fn texts<T>(harness: &Harness<'_, T>) -> Vec<(String, egui::Rect)> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                egui::Rect::from_min_size(text.pos, text.galley.size()),
            )),
            _ => None,
        })
        .collect()
}

/// The icons painted: each mesh's bounds.
fn icons<T>(harness: &Harness<'_, T>) -> Vec<egui::Rect> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_cell_with_no_preview_draws_the_plate() {
    let t = Theme::builtin(Builtin::Dark);
    // 3:2, as wide as the square, at its foot, where a fitted landscape picture lands.
    let harness = no_preview(Cell::default());
    let square = square_of_cell(&harness);
    let plate = plate_of(&harness);
    let foot = egui::Rect::from_min_max(
        egui::pos2(square.left(), square.bottom() - 80.0),
        square.max,
    );
    assert_eq!(plate, foot, "in {square:?}");
    // With square thumbnails, the whole square.
    let harness = no_preview(Cell {
        square: true,
        ..Cell::default()
    });
    assert_eq!(plate_of(&harness), square_of_cell(&harness));

    // Centred on it, the image glyph and under it the file's type, from Medium up; the
    // caption names the photo as for a picture.
    for (side, glyph) in [(84.0, 16.0), (120.0, 16.0), (176.0, 20.0), (256.0, 24.0)] {
        let harness = no_preview(Cell {
            side,
            ..Cell::default()
        });
        let plate = plate_of(&harness);
        let [icon] = icons(&harness)[..] else {
            panic!("one glyph at {side}: {:?}", icons(&harness));
        };
        assert_eq!(icon.size(), egui::vec2(glyph, glyph), "at {side}");
        assert!(
            (icon.center().x - plate.center().x).abs() <= 0.5,
            "at {side}"
        );
        let texts = texts(&harness);
        let names: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        if side < GridCell::MEDIUM {
            assert_eq!(names, ["IMG_2041.ARW"], "at {side}");
            assert!((icon.center().y - plate.center().y).abs() <= 0.5);
        } else {
            assert_eq!(names, ["ARW", "IMG_2041.ARW"], "at {side}");
            let kind = texts[0].1;
            assert!(
                kind.top() > icon.bottom() && plate.contains_rect(kind),
                "at {side}"
            );
            assert!(
                (kind.center().x - plate.center().x).abs() <= 1.0,
                "at {side}"
            );
            // The two together centred on the plate.
            let middle = (icon.top() + kind.bottom()) / 2.0;
            assert!((middle - plate.center().y).abs() <= 0.5, "at {side}");
        }
    }

    // Under the pointer it takes `hover`, as the name's box does.
    let mut harness = no_preview(Cell::default());
    harness.get_by_label("IMG_2041.ARW").hover();
    harness.run();
    assert_eq!(filled(&harness, "IMG_2041.ARW", &[t.colors.hover]).len(), 1);

    // Outlined in `border` only where `sunken` is the panel's `surface`: High contrast.
    let outlines = |which: Builtin| {
        let harness = plated(
            which,
            "IMG_2041.ARW",
            Cell {
                no_preview: true,
                ..Cell::default()
            },
        );
        let border = Theme::builtin(which).colors.border;
        let outlined: Vec<egui::Rect> = (harness.output().shapes.iter())
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(rect)
                    if rect.stroke_kind == egui::StrokeKind::Inside
                        && rect.stroke.width == 1.0
                        && rect.stroke.color == border =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        outlined
    };
    let contrast = Theme::builtin(Builtin::HighContrast);
    assert_eq!(contrast.colors.sunken, contrast.colors.surface);
    assert_eq!(outlines(Builtin::HighContrast).len(), 1);
    for which in [Builtin::Dark, Builtin::Grey, Builtin::Light] {
        let colours = Theme::builtin(which).colors;
        assert_ne!(colours.sunken, colours.surface);
        assert!(outlines(which).is_empty(), "{which:?}");
    }

    // The rings hug it, 2 points out, and the marks sit at its bottom right.
    let harness = no_preview(Cell {
        active: true,
        selected: true,
        edited: true,
        ..Cell::default()
    });
    let plate = plate_of(&harness);
    let [(ring, width, _)] = rings(&harness)[..] else {
        panic!("one ring: {:?}", rings(&harness));
    };
    assert_eq!((ring, width), (plate.expand(2.0), 3.0));
    let chip = filled(&harness, "IMG_2041.ARW", &[t.colors.thumb_scrim]);
    let [chip] = chip[..] else {
        panic!("one mark: {chip:?}");
    };
    assert_eq!(chip.max, plate.max - egui::vec2(4.0, 4.0));
}

/// The cell's square: its top, as wide as it is.
fn square_of_cell<T>(harness: &Harness<'_, T>) -> egui::Rect {
    let cell = harness.get_by_label("IMG_2041.ARW").rect();
    egui::Rect::from_min_size(cell.min, egui::vec2(cell.width(), cell.width()))
}

#[test]
fn a_cell_coming_keeps_the_name_box() {
    for square in [false, true] {
        let harness = plated(
            Builtin::Dark,
            "IMG_2041.ARW",
            Cell {
                square,
                ..Cell::default()
            },
        );
        // The name in a box of the square's size, and in the caption; no glyph, no type.
        assert_eq!(plate_of(&harness), square_of_cell(&harness));
        assert_eq!(painted(&harness), ["IMG_2041.ARW", "IMG_2041.ARW"]);
        assert!(icons(&harness).is_empty());
        // With no marks, egui's description is the tooltip's: the name alone.
        let item = harness.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
        let said = item.accesskit_node().description();
        assert_eq!(said.as_deref(), Some("IMG_2041.ARW"));
    }
}

#[test]
fn a_picture_wins_over_no_preview() {
    let state = Cell {
        no_preview: true,
        ..Cell::default()
    };
    for square in [false, true] {
        let (with, texture) = pictured(Some([3, 2]), square, state);
        let (without, plain) = pictured(Some([3, 2]), square, Cell::default());
        assert_eq!(drawn(&with, texture), drawn(&without, plain));
        assert_eq!(painted(&with), ["IMG_2041.ARW"]);
        assert_eq!(meshes(&with), 1, "the picture alone, no glyph");
        let item = with.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
        let said = item.accesskit_node().description();
        assert_eq!(said.as_deref(), Some("IMG_2041.ARW"), "the tooltip's alone");
    }
}

#[test]
fn no_preview_with_labels_off_puts_the_name_on_the_plate() {
    let t = Theme::builtin(Builtin::Dark);
    for side in [84.0, 120.0, 176.0, 256.0] {
        let harness = no_preview(Cell {
            side,
            labels: false,
            ..Cell::default()
        });
        // No caption: the name, in place of the type, under the glyph on the plate; at
        // Small cut in its middle.
        let plate = plate_of(&harness);
        let [(name, at)] = &texts(&harness)[..] else {
            panic!("the name alone at {side}: {:?}", texts(&harness));
        };
        if side < GridCell::MEDIUM {
            assert!(name.starts_with("IMG") && name.ends_with(".ARW"), "{name}");
        } else {
            assert_eq!(name, "IMG_2041.ARW", "at {side}");
        }
        assert!(plate.contains_rect(*at), "at {side}");
        let [icon] = icons(&harness)[..] else {
            panic!("one glyph");
        };
        assert!(at.top() > icon.bottom(), "at {side}");
    }
    // A long one cut in its middle to the plate's width, less `xs` each side.
    let harness = plated(
        Builtin::Dark,
        "Wedding_2026-10-31_ceremony_0042.ORF",
        Cell {
            side: 84.0,
            labels: false,
            no_preview: true,
            ..Cell::default()
        },
    );
    let [(name, at)] = &texts(&harness)[..] else {
        panic!("the name alone: {:?}", texts(&harness));
    };
    assert!(
        name.contains('…') && name.starts_with("We") && name.ends_with(".ORF"),
        "{name}"
    );
    let cell = harness
        .get_by_label("Wedding_2026-10-31_ceremony_0042.ORF")
        .rect();
    assert!(at.width() <= cell.width() - 2.0 * t.spacing.xs, "{at:?}");
}

#[test]
fn a_click_on_the_plate_picks_and_beside_it_is_empty() {
    let mut harness = no_preview(Cell::default());
    let plate = plate_of(&harness);
    let square = square_of_cell(&harness);
    click_at(&mut harness, plate.center(), egui::Modifiers::NONE);
    assert_eq!(*harness.state(), [(true, false)]);
    harness.state_mut().clear();
    // Above the plate, in the square: the cell's empty space.
    let above = egui::pos2(square.center().x, square.top() + 10.0);
    assert!(!plate.contains(above));
    click_at(&mut harness, above, egui::Modifiers::NONE);
    assert_eq!(*harness.state(), [(false, true)]);
}

#[test]
fn no_preview_is_in_the_description_and_tooltip() {
    let tip = "No preview in this file yet. Apertrust makes one when you open it.";
    let description = |harness: &Harness<'_, _>| {
        let item = harness.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
        item.accesskit_node().description()
    };
    let tooltip = |harness: &mut Harness<'_, _>| {
        harness.get_by_label("IMG_2041.ARW").hover();
        harness.run();
        painted(harness).last().cloned()
    };
    // After the name, before the marks; in the tooltip, a line after the name and marks.
    let mut harness = no_preview(Cell::default());
    assert_eq!(description(&harness).as_deref(), Some("No preview yet"));
    assert_eq!(tooltip(&mut harness), Some(format!("IMG_2041.ARW\n{tip}")));
    let mut harness = no_preview(Cell {
        edited: true,
        ..Cell::default()
    });
    assert_eq!(
        description(&harness).as_deref(),
        Some("No preview yet. Edited")
    );
    assert_eq!(
        tooltip(&mut harness),
        Some(format!("IMG_2041.ARW\nEdited\n{tip}"))
    );
    // Coming: neither, egui's description the tooltip's.
    let mut harness = plated(Builtin::Dark, "IMG_2041.ARW", Cell::default());
    assert_eq!(description(&harness).as_deref(), Some("IMG_2041.ARW"));
    assert_eq!(tooltip(&mut harness).as_deref(), Some("IMG_2041.ARW"));
}

#[test]
fn the_rings_hug_the_picture_two_points_out_thin_for_selected_and_thick_for_active() {
    let t = Theme::default();
    let ring = |square: bool, state: Cell| {
        let (harness, texture) = pictured(Some([3, 2]), square, state);
        let (picture, _) = drawn(&harness, texture)[0];
        let [ring] = rings(&harness)[..] else {
            panic!("one ring: {:?}", rings(&harness));
        };
        (picture, ring)
    };
    let selected = Cell {
        selected: true,
        ..Cell::default()
    };
    let active = Cell {
        active: true,
        selected: true,
        ..Cell::default()
    };
    for square in [false, true] {
        let (picture, (rect, width, colour)) = ring(square, selected);
        assert_eq!((width, colour), (1.0, t.colors.frame_ring));
        assert_eq!(rect, picture.expand(2.0), "square {square}");
        let (picture, (rect, width, colour)) = ring(square, active);
        assert_eq!((width, colour), (3.0, t.colors.frame_ring));
        assert_eq!(rect, picture.expand(2.0), "square {square}");
    }
    // The icons' grey; never the accent.
    assert_ne!(t.colors.frame_ring, t.colors.accent);
    assert_ne!(t.colors.frame_ring, t.colors.accent_text);
}

#[test]
fn the_caption_shows_the_name_under_the_square_at_medium_and_the_name_alone_at_small() {
    // Medium with a rating: the first line's buttons, then the name, under the square.
    let mut harness = cell(Cell {
        rating: rated(),
        ..Cell::default()
    });
    harness.run();
    let item = harness
        .get_by_role_and_label(Role::ListItem, "IMG_2041.ARW")
        .rect();
    assert_eq!(item.size(), egui::vec2(120.0, 160.0));
    let reject = harness.get_by_role_and_label(Role::Button, "Reject").rect();
    let star = harness
        .get_by_role_and_label(Role::Button, "Rate 1 star")
        .rect();
    let circle = harness
        .get_by_role_and_label(Role::Button, "Colour labels")
        .rect();
    // The first line 10 points under the square, the reject at its start, the circle at its
    // end, the five stars centred between, all 12 points.
    let square_bottom = item.top() + 120.0;
    for mark in [reject, star, circle] {
        assert_eq!(mark.top(), square_bottom + 10.0);
        assert_eq!(mark.size(), egui::vec2(12.0, 12.0));
    }
    assert_eq!(reject.left(), item.left() + 4.0);
    assert_eq!(circle.right(), item.right() - 4.0);
    let last = harness
        .get_by_role_and_label(Role::Button, "Rate 5 stars")
        .rect();
    assert!((star.left() - item.left() - (item.right() - last.right())).abs() < 0.01);
    // The square's name, then the caption's.
    assert_eq!(painted(&harness), ["IMG_2041.ARW", "IMG_2041.ARW"]);

    // Without a rating the first line is not drawn and the name takes its place.
    let mut harness = cell(Cell::default());
    harness.run();
    assert!(harness.query_by_label("Reject").is_none());
    assert!(harness.query_by_label("Rate 1 star").is_none());
    assert_eq!(painted(&harness), ["IMG_2041.ARW", "IMG_2041.ARW"]);

    // Small: a 20-point caption of the name alone, whatever the rating.
    let mut harness = cell(Cell {
        side: 84.0,
        rating: rated(),
        ..Cell::default()
    });
    harness.run();
    let item = harness
        .get_by_role_and_label(Role::ListItem, "IMG_2041.ARW")
        .rect();
    assert_eq!(item.size(), egui::vec2(84.0, 104.0));
    assert!(harness.query_by_label("Reject").is_none());
    assert_eq!(painted(&harness).len(), 2);

    // Labels off: the square alone.
    let mut harness = cell(Cell {
        labels: false,
        rating: rated(),
        ..Cell::default()
    });
    harness.run();
    let item = harness
        .get_by_role_and_label(Role::ListItem, "IMG_2041.ARW")
        .rect();
    assert_eq!(item.size(), egui::vec2(120.0, 120.0));
    assert!(harness.query_by_label("Reject").is_none());
    assert_eq!(painted(&harness), ["IMG_2041.ARW"]);
}

#[test]
fn a_long_name_is_cut_in_its_middle_keeping_its_extension() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(160.0, 200.0))
        .with_context_setup(install)
        .build_ui(|ui| {
            GridCell::new("Wedding_2026-10-31_ceremony_0042.DNG").show(ui);
        });
    harness.run();
    let caption = painted(&harness).pop().unwrap();
    assert!(
        caption.contains('…') && caption.starts_with("Wedd") && caption.ends_with("42.DNG"),
        "{caption}"
    );
}

#[test]
fn the_first_line_s_clicks_rate_reject_and_open_the_labels_list() {
    let mut harness = cell(Cell {
        rating: rated(),
        reject_activation: true,
        ..Cell::default()
    });
    harness.run();
    // The stars, each a button, on while within the rating.
    let star = |harness: &Harness<'_, Vec<CellAction>>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .toggled()
    };
    assert_eq!(star(&harness, "Rate 3 stars"), Some(Toggled::True));
    assert_eq!(star(&harness, "Rate 4 stars"), Some(Toggled::False));
    harness
        .get_by_role_and_label(Role::Button, "Rate 4 stars")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Reject")
        .click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [CellAction::Rate(4), CellAction::ToggleReject]
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, "Reject")
            .accesskit_node()
            .toggled(),
        Some(Toggled::False)
    );

    // The circle: a button with a menu, its value the labels set.
    let circle = harness.get_by_role_and_label(Role::Button, "Colour labels");
    assert_eq!(
        circle.accesskit_node().value().as_deref(),
        Some("Red, Blue")
    );
    assert_eq!(
        circle.accesskit_node().data().has_popup(),
        Some(HasPopup::Menu)
    );
    circle.click();
    harness.run();
    let line = |harness: &Harness<'_, Vec<CellAction>>, name: &str| {
        let node = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
        node.accesskit_node().toggled()
    };
    for (name, on) in [
        ("Red", true),
        ("Yellow", false),
        ("Green", false),
        ("Blue", true),
        ("Purple", false),
    ] {
        let toggled = if on { Toggled::True } else { Toggled::False };
        assert_eq!(line(&harness, name), Some(toggled), "{name}");
    }
    // darktable's keys shown, F1 to F5.
    let red = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Red");
    assert_eq!(red.accesskit_node().data().keyboard_shortcut(), Some("F1"));
    let purple = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Purple");
    assert_eq!(
        purple.accesskit_node().data().keyboard_shortcut(),
        Some("F5")
    );
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Green")
        .click();
    harness.run();
    assert_eq!(
        harness.state().last(),
        Some(&CellAction::ToggleLabel(ColourLabel::Green))
    );
    // Clear labels, after a separator.
    harness
        .get_by_role_and_label(Role::Button, "Colour labels")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Clear labels")
        .click();
    harness.run();
    assert_eq!(harness.state().last(), Some(&CellAction::ClearLabels));
    // The harness checks the parent's activation response on every caption click.
}

/// The person's notes follow the marks they name, to screen readers and in the marks'
/// tooltips, which marks with none do without: the stars, Reject, the circle's value and
/// its list, and the cell's description.
#[test]
fn the_first_line_s_marks_carry_the_person_s_notes() {
    let mut notes = RatingNotes::default();
    notes.stars[2] = "Print candidates".to_owned();
    notes.labels[3] = "Sent to client".to_owned();
    let mut harness = named_cell(
        Cell {
            rating: rated(),
            ..Cell::default()
        },
        notes,
    );
    harness.run();
    let three = "Rate 3 stars · Print candidates";
    harness.get_by_role_and_label(Role::Button, three).hover();
    harness.run();
    assert!(painted(&harness).iter().any(|text| text == three));
    harness
        .get_by_role_and_label(Role::Button, "Rate 4 stars")
        .hover();
    harness.run();
    assert!(
        !painted(&harness)
            .iter()
            .any(|text| text.starts_with("Rate 4"))
    );
    harness.get_by_role_and_label(Role::Button, "Reject");
    let item = harness.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("3 stars · Print candidates. Colour labels: Red, Blue · Sent to client")
    );
    let circle = harness.get_by_role_and_label(Role::Button, "Colour labels");
    let value = "Red, Blue · Sent to client";
    assert_eq!(circle.accesskit_node().value().as_deref(), Some(value));
    circle.click();
    harness.run();
    harness.get_by_role_and_label(Role::MenuItemCheckBox, "Blue · Sent to client");
    harness.get_by_role_and_label(Role::MenuItemCheckBox, "Purple");
}

#[test]
fn a_cell_is_a_list_item_named_by_its_file_with_its_marks_in_its_description() {
    let mut harness = cell(Cell {
        edited: true,
        unreadable: true,
        selected: true,
        ..Cell::default()
    });
    harness.run();
    let item = harness.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
    let node = item.accesskit_node();
    assert_eq!(node.toggled(), Some(Toggled::True));
    assert_eq!(
        node.description().as_deref(),
        Some("Edited. Its edit could not be read: not an Apertrust edit")
    );

    let mut view_only = cell(Cell {
        view_only: true,
        ..Cell::default()
    });
    view_only.run();
    let item = view_only.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
    assert_eq!(item.accesskit_node().toggled(), Some(Toggled::False));
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("View only: a newer Apertrust wrote its edit")
    );
    let mut card = cell(Cell {
        card: true,
        ..Cell::default()
    });
    card.run();
    let item = card.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("View only: on a camera card")
    );

    // The rating, reject and labels, whatever the caption shows.
    for labels in [true, false] {
        let mut harness = cell(Cell {
            labels,
            rating: rated(),
            ..Cell::default()
        });
        harness.run();
        let item = harness.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
        assert_eq!(
            item.accesskit_node().description().as_deref(),
            Some("3 stars. Colour labels: Red, Blue"),
            "labels {labels}"
        );
    }
    let mut rejected = cell(Cell {
        rating: Some(CellRating {
            rejected: true,
            ..CellRating::default()
        }),
        ..Cell::default()
    });
    rejected.run();
    let item = rejected.get_by_role_and_label(Role::ListItem, "IMG_2041.ARW");
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("Rejected")
    );
    assert_eq!(
        rejected
            .get_by_role_and_label(Role::Button, "Reject")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );
}

/// The panel with `count` photos, the one at `active` open, and what it reported.
fn panel(count: usize, active: Option<usize>) -> Harness<'static, Vec<BrowserAction>> {
    Harness::builder()
        .with_size(egui::vec2(700.0, 200.0))
        .with_context_setup(install)
        .build_ui_state(
            move |ui, actions: &mut Vec<BrowserAction>| {
                let names: Vec<String> = (0..count).map(|i| format!("IMG_{i:04}.ARW")).collect();
                let thumb = |i: usize| Thumb {
                    name: &names[i],
                    edited: i.is_multiple_of(3),
                    status: None,
                    selected: false,
                    picture: None,
                    no_preview: false,
                    rating: None,
                };
                if let Some(action) = Browser::new(count, active, thumb).show(ui).action {
                    actions.push(action);
                }
            },
            Vec::new(),
        )
}

#[test]
fn the_arrow_keys_move_between_cells_and_enter_opens_the_one_focused() {
    let mut harness = panel(40, Some(0));
    harness.run();
    harness.get_by_label("IMG_0001.ARW").focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press(Key::ArrowLeft);
    harness.run();
    // Enter on the cell reached: two steps right and one left from IMG_0001.
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), vec![BrowserAction::Open(2)]);

    // End goes to the last cell, scrolling to it; Home comes back.
    harness.key_press(Key::End);
    harness.run();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().last(), Some(&BrowserAction::Open(39)));
    harness.key_press(Key::Home);
    harness.run();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().last(), Some(&BrowserAction::Open(0)));
}

/// The panel with three rated photos, IMG_0000 landscape, IMG_0001 portrait and IMG_0002
/// with no thumbnail yet, IMG_0000 active and selected, and what it reported.
fn pictured_panel() -> Harness<'static, Vec<BrowserAction>> {
    let textures = std::sync::Arc::new(std::sync::OnceLock::<[egui::TextureHandle; 2]>::new());
    Harness::builder()
        .with_size(egui::vec2(700.0, 200.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click (0.3 s).
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(install)
        .build_ui_state(
            move |ui, actions: &mut Vec<BrowserAction>| {
                let [landscape, portrait] = textures.get_or_init(|| {
                    [[3, 2], [2, 3]].map(|[w, h]| {
                        let image = egui::ColorImage::new([w, h], vec![egui::Color32::RED; w * h]);
                        ui.ctx()
                            .load_texture("thumbnail", image, egui::TextureOptions::LINEAR)
                    })
                });
                let names: Vec<String> = (0..3).map(|i| format!("IMG_{i:04}.ARW")).collect();
                let thumb = |i: usize| Thumb {
                    name: &names[i],
                    edited: false,
                    status: None,
                    selected: i == 0,
                    picture: [landscape, portrait].get(i).map(|handle| CellPicture {
                        texture: handle.id(),
                        size: handle.size_vec2(),
                    }),
                    no_preview: false,
                    rating: rated(),
                };
                if let Some(action) = Browser::new(3, Some(0), thumb).show(ui).action {
                    actions.push(action);
                }
            },
            Vec::new(),
        )
}

/// A click of the primary button at `pos` with `modifiers` held, in frames of its own.
fn click_at<T>(harness: &mut Harness<'_, T>, pos: egui::Pos2, modifiers: egui::Modifiers) {
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.hover_at(pos);
    harness.step();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        });
    }
    harness.step();
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.step();
}

/// Only a click on a photo's picture, or on the name's box until the picture comes, picks
/// it (`docs/gui.md`, The pointer): the square round a fitted picture is empty space, where
/// a click or a double-click selects nothing and Ctrl or Cmd-click and Shift-click do
/// nothing; a click on the name does nothing.
#[test]
fn only_a_click_on_a_photo_s_picture_selects_it() {
    let mut harness = pictured_panel();
    harness.run();
    let cell = harness.get_by_label("IMG_0001.ARW").rect();
    let square = egui::Rect::from_min_size(cell.min, egui::vec2(cell.width(), cell.width()));
    // The portrait picture is two thirds of the square wide, centred: a sixth either side
    // is empty.
    let beside = [
        egui::pos2(square.left() + 8.0, square.center().y),
        egui::pos2(square.right() - 8.0, square.top() + 8.0),
    ];
    // The name, the caption's second line, at its bottom.
    let name = egui::pos2(cell.center().x, cell.bottom() - 6.0);
    let command = egui::Modifiers::COMMAND;
    let shift = egui::Modifiers::SHIFT;
    let none = egui::Modifiers::NONE;
    let clear = [BrowserAction::ClearSelection];
    for (at, modifiers, reported) in [
        (beside[0], none, &clear[..]),
        (beside[1], none, &clear),
        (name, none, &[]),
        (beside[0], command, &[]),
        (name, command, &[]),
        (beside[1], shift, &[]),
        (name, shift, &[]),
    ] {
        click_at(&mut harness, at, modifiers);
        assert_eq!(
            harness.state(),
            reported,
            "{at:?} {modifiers:?}: {:?}",
            harness.state()
        );
        harness.state_mut().clear();
    }
    // A double-click beside the picture: each click selects nothing.
    click_at(&mut harness, beside[0], none);
    click_at(&mut harness, beside[0], none);
    assert_eq!(*harness.state(), [clear, clear].concat());
    harness.state_mut().clear();

    // On the picture, a click opens the photo, and so does one on the name's box of a photo
    // whose picture has yet to come.
    click_at(&mut harness, square.center(), none);
    assert_eq!(*harness.state(), [BrowserAction::Open(1)]);
    let waiting = harness.get_by_label("IMG_0002.ARW").rect();
    click_at(
        &mut harness,
        waiting.left_top() + egui::vec2(8.0, 8.0),
        none,
    );
    assert_eq!(harness.state().last(), Some(&BrowserAction::Open(2)));
    click_at(&mut harness, square.center(), command);
    assert_eq!(
        harness.state().last(),
        Some(&BrowserAction::ToggleSelected(1))
    );
    click_at(&mut harness, square.center(), shift);
    assert_eq!(harness.state().last(), Some(&BrowserAction::SelectRange(1)));
}

/// The picture is judged where the button was released, not where the pointer went after
/// it in the same frame: released beside the picture and moved onto it picks nothing,
/// selecting nothing; released on it and moved off it picks the photo.
#[test]
fn a_click_is_judged_where_the_button_was_released() {
    let mut harness = pictured_panel();
    harness.run();
    let cell = harness.get_by_label("IMG_0001.ARW").rect();
    let square = egui::Rect::from_min_size(cell.min, egui::vec2(cell.width(), cell.width()));
    let beside = egui::pos2(square.left() + 8.0, square.center().y);
    let on = square.center();
    let click_then_move = |harness: &mut Harness<'_, _>, at: egui::Pos2, to: egui::Pos2| {
        harness.hover_at(at);
        harness.step();
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
        // The release and a move after it, in one frame.
        let events = &mut harness.input_mut().events;
        events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        events.push(egui::Event::PointerMoved(to));
        harness.step();
        harness.step();
    };
    click_then_move(&mut harness, beside, on);
    assert_eq!(*harness.state(), [BrowserAction::ClearSelection]);
    click_then_move(&mut harness, on, beside);
    assert_eq!(
        *harness.state(),
        [BrowserAction::ClearSelection, BrowserAction::Open(1)]
    );
}

#[test]
fn the_cells_hang_under_the_browser_s_list_so_a_screen_reader_hears_n_items() {
    let mut harness = panel(4, Some(0));
    harness.run();
    let list = harness.get_by_role_and_label(Role::List, "Browser");
    // Under the list, through the layout's own containers, which a reader skips.
    assert_eq!(list.query_all_by_role(Role::ListItem).count(), 4);
    // And no cell hangs anywhere else.
    assert_eq!(harness.query_all_by_role(Role::ListItem).count(), 4);
    let cell = harness.get_by_label("IMG_0000.ARW");
    let mut ancestor = cell.parent();
    let mut under_list = false;
    while let Some(node) = ancestor {
        under_list |= node.accesskit_node().role() == Role::List;
        ancestor = node.parent();
    }
    assert!(under_list);
}

#[test]
fn the_active_photo_is_scrolled_into_view() {
    // 40 cells are 5,000 points of cells in 700; the active one, far along, is drawn.
    let mut harness = panel(40, Some(30));
    harness.run();
    harness.run();
    assert!(harness.query_by_label("IMG_0030.ARW").is_some());
    assert!(harness.query_by_label("IMG_0001.ARW").is_none());
}

#[test]
fn the_panel_reports_the_photos_whose_cells_it_drew() {
    let shown = |count: usize, active: Option<usize>| {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 200.0))
            .with_context_setup(install)
            .build_ui_state(
                move |ui, shown: &mut std::ops::Range<usize>| {
                    let names: Vec<String> =
                        (0..count).map(|i| format!("IMG_{i:04}.ARW")).collect();
                    let thumb = |i: usize| Thumb {
                        name: &names[i],
                        edited: false,
                        status: None,
                        selected: false,
                        picture: None,
                        no_preview: false,
                        rating: None,
                    };
                    *shown = Browser::new(count, active, thumb).show(ui).shown;
                },
                0..0,
            );
        harness.run();
        harness.run();
        harness.state().clone()
    };
    // 700 points, less the browser bar's column, hold four cells of 128 and part of a
    // fifth.
    assert_eq!(shown(40, Some(0)), 0..5);
    // Scrolled to the last, the cells at the end.
    assert_eq!(shown(40, Some(39)).end, 40);
    assert!(shown(40, Some(39)).start > 30);
    // Fewer than fit, and none.
    assert_eq!(shown(3, None), 0..3);
    assert_eq!(shown(0, None), 0..0);
}

#[test]
fn an_empty_panel_says_why_and_a_filled_one_has_no_such_text() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(700.0, 200.0))
        .with_context_setup(install)
        .build_ui(|ui| {
            let none = |_: usize| unreachable!("no photo to ask for");
            Browser::new(0, None, none)
                .empty("No photos available")
                .show(ui);
        });
    harness.run();
    assert!(
        painted_text(&harness)
            .iter()
            .any(|text| text == "No photos available")
    );
    harness.get_by_role_and_label(Role::List, "Browser");
}

fn painted_text(harness: &Harness<'_, ()>) -> Vec<String> {
    painted(harness)
}

#[test]
fn the_cell_s_states_are_photographed_in_the_light_and_dark_themes() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Light, "grid-cell-states-light"),
        (Builtin::Dark, "grid-cell-states-dark"),
    ] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(700.0, 200.0))
            .with_context_setup(move |ctx| {
                apertrust_ui::install(ctx, Theme::builtin(which));
                apertrust_ui::set_locale(ctx, Locale::EnGb);
            })
            .build_ui(|ui| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.surface;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let rating = |stars, rejected, labels: &[ColourLabel]| {
                        Some(CellRating {
                            stars,
                            rejected,
                            labels: ColourLabels::of(labels.iter().copied()),
                        })
                    };
                    GridCell::new("IMG_2041.ARW")
                        .rating(rating(3, false, &[ColourLabel::Red, ColourLabel::Yellow]))
                        .show(ui);
                    GridCell::new("IMG_2042.ARW")
                        .selected(true)
                        .rating(rating(0, false, &[]))
                        .show(ui);
                    GridCell::new("IMG_2043.ARW")
                        .active(true)
                        .selected(true)
                        .edited(true)
                        .rating(rating(5, false, &ColourLabel::ALL))
                        .show(ui);
                    GridCell::new("IMG_2044.CR3")
                        .status(Some(CellStatus::ViewOnly))
                        .rating(rating(2, true, &[ColourLabel::Blue]))
                        .show(ui);
                    GridCell::new("IMG_2045.NEF")
                        .status(Some(CellStatus::Unreadable("not an Apertrust edit")))
                        .show(ui);
                });
            });
        harness.run();
        harness.snapshot(name);
        results.extend(harness.take_snapshot_results());
    }
}
