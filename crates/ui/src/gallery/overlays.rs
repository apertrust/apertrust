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

//! What is drawn over the photo: on-photo overlays, a reading photo mode's tone marks, view
//! marks and the pickers with their labels.

use egui::emath::GuiRounding as _;
use egui::{Align2, Color32, FontId, RichText, Sense, Ui, pos2, vec2};

use crate::Icon;
use crate::components::{
    ButtonState, ColourSwatch, Patch, Patches, PickerButton, PickerMarks, PickerPlace, Reference,
    ReferenceRow, ViewMarks, WarningRow,
};
use crate::i18n::Args;
use crate::overlay::Overlay;
use crate::theme::Theme;

/// The on-photo overlay's primitives (`docs/gui.md`, On-photo overlays), each row over a
/// light, a dark and a busy photo made here: the line's three weights, the handles, the
/// point marks, a point's centre once a frame pixel spans 10 points, the secondary weight
/// with labels, and the focus ring.
pub(super) fn overlays(ui: &mut Ui, t: &Theme) {
    use crate::overlay::{Mark, Point, Weight};

    let rows: [(&str, bool, OverPhoto); 6] = [
        ("The line: normal, selected, secondary", false, |o, _, _| {
            for (weight, y) in Weight::ALL.into_iter().zip([0.25, 0.5, 0.75]) {
                o.stroke(&Mark::new(weight).line([pos2(0.08, y), pos2(0.92, y)]));
            }
        }),
        (
            "Handles: an area's squares, circles; normal and selected",
            false,
            |o, _, t| {
                let area = egui::Rect::from_min_max(pos2(0.1, 0.2), pos2(0.55, 0.8));
                o.stroke(&Mark::new(Weight::Normal).rect(area).corners(area));
                let radius = t.overlay.handle / 2.0;
                for (weight, x) in [(Weight::Normal, 0.72), (Weight::Selected, 0.88)] {
                    o.stroke(&Mark::new(weight).circle(pos2(x, 0.3), radius));
                    o.stroke(&Mark::new(weight).square(pos2(x, 0.72)));
                }
            },
        ),
        (
            "Points: the active picker, a stored sample, the one selected",
            false,
            |o, photo, _| {
                let marks = [
                    (0.12, Point::Active, Weight::Normal),
                    (0.34, Point::Stored, Weight::Normal),
                    (0.76, Point::Stored, Weight::Selected),
                ];
                for (x, point, weight) in marks {
                    let at = pos2(x, 0.5);
                    o.point(at, point, photo.sample(at), weight);
                }
            },
        ),
        (
            "Zoomed in, a frame pixel 10 points across: the pixel sampled",
            true,
            |o, photo, _| {
                let at = pos2(6.5 / 18.0, 5.5 / 11.0);
                o.point(at, Point::Active, photo.sample(at), Weight::Normal);
                let area = egui::Rect::from_min_max(
                    pos2(11.0 / 18.0, 2.0 / 11.0),
                    pos2(16.0 / 18.0, 8.0 / 11.0),
                );
                o.stroke(&Mark::new(Weight::Secondary).rect(area));
            },
        ),
        ("Labels over secondary marks", false, |o, photo, t| {
            let area = egui::Rect::from_min_max(pos2(0.08, 0.3), pos2(0.42, 0.78));
            o.stroke(&Mark::new(Weight::Secondary).rect(area));
            let above = vec2(0.0, -t.spacing.xs);
            o.label(area.left_top(), above, Align2::LEFT_BOTTOM, "1");
            let at = pos2(0.7, 0.5);
            o.point(at, Point::Stored, photo.sample(at), Weight::Secondary);
            let beside = vec2(
                o.reach(Point::Stored, Weight::Secondary) + t.spacing.xs,
                0.0,
            );
            o.label(at, beside, Align2::LEFT_BOTTOM, "2");
        }),
        (
            "The focus ring: round a focused area, round a focused point",
            false,
            |o, photo, _| {
                let area = egui::Rect::from_min_max(pos2(0.1, 0.25), pos2(0.5, 0.75));
                o.stroke(&Mark::new(Weight::Normal).rect(area).corners(area));
                o.focus_rect(area, Weight::Normal);
                let at = pos2(0.76, 0.5);
                o.point(at, Point::Active, photo.sample(at), Weight::Normal);
                o.focus_circle(at, o.reach(Point::Active, Weight::Normal), Weight::Normal);
            },
        ),
    ];
    over_photos(ui, t, &rows);
}

/// A reading photo mode's marks (decision 139), each row over a light, a dark and a busy
/// photo: darktable's exposure cursor at a tone raised, at one lowered, at one above 0 EV,
/// hatched, and with nothing read; a fixed tone's pin, read and not; and a fixed range.
pub(super) fn tone_marks(ui: &mut Ui, t: &Theme) {
    use crate::overlay::Tones;

    fn tones(before: f32, after: f32) -> Option<Tones> {
        Some(Tones { before, after })
    }

    let rows: [(&str, bool, OverPhoto); 6] = [
        ("The cursor at a tone raised by 1.2 EV", false, |o, _, _| {
            o.tone(pos2(0.32, 0.5), tones(-5.0, -3.8), "−5.0 EV");
        }),
        ("At a tone lowered by 0.6 EV", false, |o, _, _| {
            o.tone(pos2(0.32, 0.5), tones(-1.4, -2.0), "−1.4 EV");
        }),
        (
            "At a tone above 0 EV, hatched, lowered by 1 EV",
            false,
            |o, _, _| {
                o.tone(pos2(0.32, 0.5), tones(1.5, 0.5), "1.5 EV");
            },
        ),
        ("With nothing read: empty, and a dash", false, |o, _, _| {
            o.tone(pos2(0.32, 0.5), None, "–");
        }),
        ("A fixed tone, read and not", false, |o, _, _| {
            o.pin(pos2(0.18, 0.3), tones(-6.3, -5.9), "−6.3 EV");
            o.pin(pos2(0.18, 0.72), None, "–");
        }),
        (
            "A fixed range, its darkest to brightest zones",
            false,
            |o, _, _| {
                let area = egui::Rect::from_min_max(pos2(0.12, 0.38), pos2(0.7, 0.86));
                let shown = egui::Rect::from_min_max(
                    o.to_screen(pos2(0.0, 0.0)),
                    o.to_screen(pos2(1.0, 1.0)),
                );
                o.range(area, "−1.8 to −0.4 EV", shown);
            },
        ),
    ];
    over_photos(ui, t, &rows);
}

/// The zoomed view's position marks (`docs/gui.md`, Where the view is): a zoomed photo's
/// part shown at its corner, in its middle and at its far end, each in a slot of the
/// surround with the usual margin, the marks in it along the bottom and the end.
pub(super) fn view_marks(ui: &mut Ui, t: &Theme) {
    const MARGIN: f32 = 12.0;
    let ctx = ui.ctx().clone();
    let photo = overlay_photo(&ctx, Ground::Busy, false);
    let spans = [
        ("A corner", 0.0..=0.3),
        ("The middle", 0.35..=0.65),
        ("The far end", 0.7..=1.0),
    ];
    ui.horizontal(|ui| {
        for (name, span) in spans {
            ui.vertical(|ui| {
                ui.label(RichText::new(name).color(t.colors.text_secondary));
                // Smaller than the overlays' photos, so three fit the page's width.
                let size = OVERLAY_PHOTO * 0.8 + vec2(2.0, 2.0) * MARGIN;
                let (slot, _) = ui.allocate_exact_size(size, Sense::hover());
                let slot = slot.round_to_pixels(ui.pixels_per_point());
                ui.painter().rect_filled(slot, 0.0, t.colors.photo_surround);
                let area = slot.shrink(MARGIN);
                let span = egui::Rangef::from(span);
                let uv = egui::Rect::from_x_y_ranges(span, span);
                ui.painter()
                    .image(photo.texture.id(), area, uv, Color32::WHITE);
                ViewMarks::new(area, MARGIN)
                    .across(Some(span))
                    .down(Some(span))
                    .paint(ui.painter(), t, false);
            });
        }
    });
    ui.label(
        RichText::new(
            "In the margin, the part of each overflowing axis shown; gone a second after a \
             move.",
        )
        .color(t.colors.text_secondary),
    );
}

/// How a row of the overlay sections draws over each photo.
type OverPhoto = fn(&Overlay, &OverlayPhoto, &Theme);

/// `rows` of marks, each over a light, a dark and a busy photo, under the photos' names: a
/// row's title, whether its photos are zoomed in, and what it draws.
fn over_photos(ui: &mut Ui, t: &Theme, rows: &[(&str, bool, OverPhoto)]) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        for ground in ["Light", "Dark", "Busy"] {
            let size = vec2(OVERLAY_PHOTO.x, t.sizes.row);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                ground,
                FontId::proportional(t.text.body),
                t.colors.text_secondary,
            );
        }
    });
    for &(title, zoomed, draw) in rows {
        ui.label(title);
        ui.horizontal(|ui| {
            for ground in Ground::ALL {
                let photo = overlay_photo(&ctx, ground, zoomed);
                let (rect, _) = ui.allocate_exact_size(OVERLAY_PHOTO, Sense::hover());
                let rect = rect.round_to_pixels(ui.pixels_per_point());
                let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter()
                    .image(photo.texture.id(), rect, uv, Color32::WHITE);
                let zoom = OVERLAY_PHOTO.x / photo.size[0] as f32;
                draw(&Overlay::new(ui.painter(), rect, zoom), &photo, t);
            }
        });
        ui.add_space(t.spacing.xs);
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one gallery demo, a sample of each state"
)]
pub(super) fn pickers(ui: &mut Ui, t: &Theme) {
    const COLUMN: f32 = 84.0;
    let opening = {
        let mut args = Args::new();
        args.set("name", "IMG_2041");
        crate::translator(ui.ctx()).text_with("controls-opening", Some(&args))
    };
    let states: [(&str, bool, ButtonState); 6] = [
        ("Off", false, ButtonState::Rest),
        ("Hover", false, ButtonState::Hover),
        ("Held", false, ButtonState::Pressed),
        ("On", true, ButtonState::Rest),
        ("Focus", false, ButtonState::Focus),
        ("Disabled", false, ButtonState::Disabled),
    ];
    ui.push_id("pickers", |ui| {
        ui.horizontal(|ui| {
            for (name, on, state) in states {
                ui.allocate_ui(vec2(COLUMN, t.sizes.toolbar - 14.0), |ui| {
                    ui.set_width(COLUMN);
                    ui.horizontal(|ui| {
                        let full = format!("Exposure: pick from the photo, {name}");
                        let mut button = PickerButton::new(&full, on).state(state);
                        if state == ButtonState::Disabled {
                            button = button.disabled(&opening);
                        }
                        button.show(ui);
                        ui.label(RichText::new(name).color(t.colors.text_secondary));
                    });
                });
            }
        });
    });
    ui.label(
        RichText::new(
            "18 by 18, as in a slider's quad, with no plate: the filled pipette while on, \
             dimmed while disabled with its tooltip saying why.",
        )
        .color(t.colors.text_secondary),
    );
    // A picker's patches before a pick, and after one at L 45.2 %.
    ui.push_id("patches", |ui| {
        let target = Patch {
            heading: "Target",
            colour: Some(Color32::from_gray(119)),
            tip: "The desired target exposure after mapping.",
            readout: None,
        };
        let lch = "These LCh coordinates are computed from CIE Lab 1976 coordinates.";
        for (colour, readout) in [
            (None, "L: N/A"),
            (Some(Color32::from_gray(108)), "L: 45.2%"),
            (
                Some(Color32::from_rgb(132, 104, 82)),
                "L: 45.2%\nh: 62.0 °\nc: 18.4",
            ),
        ] {
            Patches::new(
                Patch {
                    heading: "Input",
                    colour,
                    tip: "The input colour that should be mapped to the target.",
                    readout: Some((readout, lch)),
                },
                target,
            )
            .show(ui);
        }
    });
    ui.label(
        RichText::new(
            "Patches: the input before a pick, outlined, and after one, beside the target; \
             with an L, h and c a line each, as Colour calibration's.",
        )
        .color(t.colors.text_secondary),
    );
    // Colour calibration's readout row: the light's colour as a square, the CCT, and the
    // picker at its end.
    ui.push_id("swatch", |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(t.sizes.panel_line);
            let tip = "This is the colour of the scene illuminant before chromatic adaptation.";
            ColourSwatch::new(Color32::from_rgb(255, 190, 120), tip)
                .square()
                .show(ui);
            ui.add(egui::Label::new("≈ 3200 K (black body)").selectable(false));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                PickerButton::new("Set white balance to detected from area", false).show(ui);
            });
        });
    });
    ui.label(
        RichText::new(
            "Colour swatch: a colour the tool computes, a square before its text, as \
             Colour calibration's readout, or a bar at least two quads wide.",
        )
        .color(t.colors.text_secondary),
    );
    // Exposure's reference row (decision 88) in each state: none, measuring, measured on
    // this photo, on another, and on one no longer there.
    ui.push_id("references", |ui| {
        let grey = Color32::from_gray(150);
        let set = |photo, gone| Reference::Set {
            patch: grey,
            value: "L 62 %",
            photo: Some(photo),
            gone,
        };
        let gone = "The photo it was measured on is no longer there";
        let rows = [
            ("none", Reference::None("none"), false),
            ("measuring", Reference::Measuring("measuring…"), true),
            ("this photo", set("· this photo", None), false),
            ("another", set("· IMG_2041", None), false),
            ("gone", set("· IMG_2041", Some(gone)), false),
        ];
        for (id, reference, on) in rows {
            ui.push_id(id, |ui| {
                let picker = PickerButton::new("Set the reference from an area", on)
                    .tip("Set the reference from an area");
                ReferenceRow::new(
                    "Reference",
                    reference,
                    picker,
                    (
                        "Reference options",
                        "Clear Reference",
                        "Set Reference from an Area",
                    ),
                )
                .show(ui);
            });
        }
    });
    // Exposure's pick warnings (decision 88).
    ui.push_id("pick warnings", |ui| {
        WarningRow::new("The area has clipped pixels")
            .tip("Its lightness reads low: pick an area with no clipped highlights")
            .show(ui);
        WarningRow::new("Exposure at +18 EV: the area is L 12 %, not 50 %")
            .tip("Exposure reached its end of +18 EV")
            .show(ui);
    });
    ui.label(
        RichText::new(
            "Reference rows: none, measuring, this photo, another photo, a photo gone, dimmed. \
             Then the warnings a pick gives.",
        )
        .color(t.colors.text_secondary),
    );
    ui.add_space(t.spacing.xs);
    let marks: [(&str, bool, OverPhoto); 4] = [
        (
            "The active area, a square handle on each corner",
            false,
            |o, _, _| {
                PickerMarks::new(PickerPlace::Area(PICKER_AREA)).paint(o);
            },
        ),
        (
            "The active point, its sampled colour at its centre",
            false,
            |o, photo, _| {
                let at = pos2(0.5, 0.5);
                let colour = photo.sample(at);
                PickerMarks::new(PickerPlace::Point { at, colour }).paint(o);
            },
        ),
        ("The area focused, after a key", false, |o, _, _| {
            PickerMarks::new(PickerPlace::Area(PICKER_AREA))
                .focused(true)
                .paint(o);
        }),
        ("The point focused, after a key", false, |o, photo, _| {
            let at = pos2(0.5, 0.5);
            let colour = photo.sample(at);
            PickerMarks::new(PickerPlace::Point { at, colour })
                .focused(true)
                .paint(o);
        }),
    ];
    over_photos(ui, t, &marks);
    picker_labels(ui, t);
}

/// The active picker's label naming its tool, by its area or point, and the pointer's
/// badge (`docs/pickers.md`, On the photo), over a light, a dark and a busy photo: in
/// place, focused, near each edge and in the corner where nothing else fits. A small
/// crosshair stands in for the system pointer the badge sits beside, the badge the
/// fallback's, sized from the platform's default pointer.
pub(super) fn picker_labels(ui: &mut Ui, t: &Theme) {
    use crate::overlay::{Labelled, Mark, Weight};

    /// The photo on screen, the part shown.
    fn shown(o: &Overlay) -> egui::Rect {
        egui::Rect::from_min_max(o.to_screen(pos2(0.0, 0.0)), o.to_screen(pos2(1.0, 1.0)))
    }
    fn area(o: &Overlay, area: egui::Rect, focused: bool, text: &str) {
        PickerMarks::new(PickerPlace::Area(area))
            .focused(focused)
            .paint(o);
        o.mark_label(Labelled::Area { area, focused }, text, shown(o));
    }
    fn point(o: &Overlay, photo: &OverlayPhoto, at: egui::Pos2, text: &str) {
        let colour = photo.sample(at);
        PickerMarks::new(PickerPlace::Point { at, colour }).paint(o);
        o.mark_label(Labelled::Point(at), text, shown(o));
    }
    let rows: [(&str, bool, OverPhoto); 5] = [
        (
            "The label above the area, and over the ring while focused",
            false,
            |o, _, _| {
                let at = |l, t, r, b| egui::Rect::from_min_max(pos2(l, t), pos2(r, b));
                area(o, at(0.08, 0.4, 0.4, 0.85), false, "Exposure");
                area(o, at(0.55, 0.45, 0.9, 0.85), true, "White balance");
            },
        ),
        (
            "Near the top, below the area; near the right, right-aligned",
            false,
            |o, _, _| {
                let at = |l, t, r, b| egui::Rect::from_min_max(pos2(l, t), pos2(r, b));
                area(o, at(0.08, 0.06, 0.4, 0.45), false, "Exposure");
                area(o, at(0.75, 0.5, 0.94, 0.85), false, "White balance");
            },
        ),
        (
            "Where nothing else fits, inside the corner",
            false,
            |o, _, _| {
                let whole = egui::Rect::from_min_max(pos2(0.06, 0.05), pos2(0.94, 0.95));
                area(o, whole, false, "Exposure · Reference");
            },
        ),
        (
            "A point's label to its right, and to its left near the edge",
            false,
            |o, photo, _| {
                point(o, photo, pos2(0.2, 0.3), "Exposure");
                point(o, photo, pos2(0.86, 0.7), "White balance");
            },
        ),
        (
            "The pointer's badge, flipped near the right and the bottom",
            false,
            |o, _, t| {
                let pointers = [
                    (0.25, 0.3, Icon::PickWhiteBalance),
                    (0.94, 0.3, Icon::PickExposure),
                ];
                let corner = (0.6, 0.9, Icon::PickExposure);
                // Sized from the system pointer's box, the platform's default.
                let ppp = o.painter.pixels_per_point();
                let size = crate::pointer::env(o.painter.ctx()).fallback_badge(ppp);
                for (x, y, icon) in pointers.into_iter().chain([corner]) {
                    let at = pos2(x, y);
                    let reach = t.overlay.handle / 2.0;
                    o.stroke(&Mark::new(Weight::Normal).crosshair(at, reach));
                    o.badge(icon, o.to_screen(at), shown(o), size, size);
                }
            },
        ),
    ];
    over_photos(ui, t, &rows);
}

/// The gallery's active area, in the photo's coordinates.
const PICKER_AREA: egui::Rect = egui::Rect {
    min: pos2(0.2, 0.22),
    max: pos2(0.8, 0.78),
};

/// The overlay section's photos, in points.
pub(super) const OVERLAY_PHOTO: egui::Vec2 = vec2(180.0, 110.0);

/// What a synthetic photo under the overlays shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Ground {
    /// Bright and smooth: a pale sky to a sunlit wall.
    Light,
    /// Deep shadow, near black.
    Dark,
    /// Noise over stripes of light and dark, with some colour: no part of it plain.
    Busy,
}

impl Ground {
    pub(super) const ALL: [Ground; 3] = [Ground::Light, Ground::Dark, Ground::Busy];
}

/// A synthetic photo for the overlay section, made in code and kept in the context.
#[derive(Clone)]
pub(super) struct OverlayPhoto {
    pub(super) texture: egui::TextureHandle,
    size: [usize; 2],
    pixels: std::sync::Arc<Vec<Color32>>,
}

impl OverlayPhoto {
    /// The colour of the pixel at `at`, in the photo's coordinates: what a picker there
    /// would sample.
    fn sample(&self, at: egui::Pos2) -> Color32 {
        let [w, h] = self.size;
        let x = ((at.x * w as f32) as usize).min(w - 1);
        let y = ((at.y * h as f32) as usize).min(h - 1);
        self.pixels[y * w + x]
    }
}

/// `ground` as a photo of a pixel a point at the section's size, or `zoomed`, of a pixel
/// 10 points across. The same every run: the busy one's noise has a fixed seed.
pub(super) fn overlay_photo(ctx: &egui::Context, ground: Ground, zoomed: bool) -> OverlayPhoto {
    let id = egui::Id::unique(("gallery overlay photo", ground, zoomed));
    if let Some(photo) = ctx.data(|d| d.get_temp::<OverlayPhoto>(id)) {
        return photo;
    }
    let scale = if zoomed { 10.0 } else { 1.0 };
    let [w, h] = [
        (OVERLAY_PHOTO.x / scale) as usize,
        (OVERLAY_PHOTO.y / scale) as usize,
    ];
    // Grain two points across at the section's size, in four steps of ±42: busy, the same
    // on every machine, and small in the snapshots.
    let block = if zoomed { 1 } else { 2 };
    let grain = |x: usize, y: usize| {
        let mut h = ((x / block) as u32).wrapping_mul(0x9E37_79B9)
            ^ ((y / block) as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        ((h >> 30) as f32 - 1.5) * 28.0
    };
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            // Where the pixel is, 0 to 1 across and down, the same at either scale.
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
                Color32::from_rgb(
                    (a[0] + (b[0] - a[0]) * t) as u8,
                    (a[1] + (b[1] - a[1]) * t) as u8,
                    (a[2] + (b[2] - a[2]) * t) as u8,
                )
            };
            let pixel = match ground {
                Ground::Light => mix([214.0, 228.0, 240.0], [248.0, 242.0, 230.0], v),
                Ground::Dark => mix([10.0, 12.0, 16.0], [42.0, 34.0, 28.0], u * 0.6 + v * 0.4),
                Ground::Busy => {
                    // Diagonal stripes 14 points wide, light and dark, a warm and a cool.
                    let stripe = ((u * OVERLAY_PHOTO.x + v * OVERLAY_PHOTO.y) / 14.0) as u32 % 4;
                    let base: [f32; 3] = match stripe {
                        0 => [236.0, 232.0, 220.0],
                        1 => [40.0, 44.0, 52.0],
                        2 => [196.0, 120.0, 64.0],
                        _ => [70.0, 110.0, 150.0],
                    };
                    let n = grain(x, y);
                    let at = |c: f32| (c + n).clamp(0.0, 255.0);
                    Color32::from_rgb(at(base[0]) as u8, at(base[1]) as u8, at(base[2]) as u8)
                }
            };
            pixels.push(pixel);
        }
    }
    let image = egui::ColorImage::new([w, h], pixels.clone());
    let texture = ctx.load_texture(
        "gallery overlay photo",
        image,
        egui::TextureOptions::NEAREST,
    );
    let photo = OverlayPhoto {
        texture,
        size: [w, h],
        pixels: std::sync::Arc::new(pixels),
    };
    ctx.data_mut(|d| d.insert_temp(id, photo.clone()));
    photo
}
