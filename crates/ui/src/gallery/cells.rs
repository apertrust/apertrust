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

//! Photo cells: the Browser's grid cells and the Import sheet.

use egui::{Color32, Ui, vec2};

use crate::Icon;
use crate::components::{
    ButtonOrder, COLUMN_WIDTH, CellMark, CellPicture, CellRating, CellStatus, CheckGesture, Checks,
    ColourLabel, ColourLabels, GridCell, PanelEdgeAction, Section, SelectButton, Sheet, SheetCell,
    SheetOutput, Summary,
};
use crate::theme::Theme;

use super::rows::setting_rows_of;

/// The sample sheet, Import's: forty photos of a card, the first eight imported before,
/// dimmed while unchecked and marked, its column holding the Import tool's setting rows,
/// drawn as a window's content where `in_window` says. It applies what the sheet reports, as
/// its caller does.
pub(super) fn sheet(
    ui: &mut Ui,
    demo: &mut SheetDemo,
    at_start: bool,
    in_window: bool,
) -> SheetOutput<()> {
    const SELECT: [SelectButton; 3] = [
        SelectButton {
            id: "new",
            text: "Select new",
        },
        SelectButton {
            id: "all",
            text: "Select all",
        },
        SelectButton {
            id: "none",
            text: "Select none",
        },
    ];
    let ctx = ui.ctx().clone();
    let names: Vec<String> = (0..SHEET_PHOTOS)
        .map(|i| format!("DSCF{}.RAF", 1001 + i))
        .collect();
    let check_names: Vec<String> = names.iter().map(|n| format!("Import {n}")).collect();
    let checks = &demo.checks;
    let checked = checks.checked_count();
    let grid_name = format!("EOS_DIGITAL, {SHEET_PHOTOS} photos, {checked} checked");
    let said = format!("{checked} checked");
    let lead = format!("{checked} of {SHEET_PHOTOS} photos · 1.2 GB of 412 GB free → ");
    let primary = format!("&Import {checked} photos");
    let imported = |i: usize| i < IMPORTED_BEFORE;
    let mark = CellMark {
        icon: Icon::Import,
        words: "Imported before",
    };
    let wide = sample_picture(&ctx, true);
    let tall = sample_picture(&ctx, false);
    let out = Sheet::new(
        "Import · EOS_DIGITAL",
        "Import, EOS_DIGITAL",
        SHEET_PHOTOS,
        checks.active(),
        |i| SheetCell {
            name: &names[i],
            picture: Some(if i % 5 == 3 { tall } else { wide }),
            no_preview: false,
            checked: checks.is_checked(i),
            check_name: &check_names[i],
            check_description: "",
            dimmed: imported(i) && !checks.is_checked(i),
            mark: imported(i).then_some(mark),
            tip: None,
        },
    )
    .counts("40 photos, 8 imported before")
    .bar_name("Import grid bar")
    .select(&SELECT)
    .grid_name(&grid_name, &said)
    .column(demo.column, at_start)
    .summary(Summary {
        lead: &lead,
        path: "~/Pictures/Apertrust/20261115_Wedding",
        tail: ", a new folder",
        tip: Some("~/Pictures/Apertrust/20261115_Wedding on Macintosh HD"),
        note: "Copies only; nothing on EOS_DIGITAL is changed.",
        warning: false,
    })
    .primary(&primary, (checked == 0).then_some("No photos checked"))
    .in_window(in_window)
    .order(demo.order)
    .show(ui, |ui, returned| {
        let rows = &mut demo.rows;
        Section::new("Import", true)
            .utility_reset("Reset import settings")
            .reset(false)
            .utility_presets("Import presets")
            .presets(false)
            .options(false)
            .show(ui, |ui| setting_rows_of(ui, rows, returned));
    });
    if let Some(gesture) = out.gesture {
        demo.checks.apply(gesture);
    }
    match out.select.as_deref() {
        Some("all") => demo.checks.apply(CheckGesture::All),
        Some("none") => demo.checks.apply(CheckGesture::None),
        Some("new") => {
            for photo in 0..SHEET_PHOTOS {
                demo.checks.set(photo, !imported(photo));
            }
        }
        _ => {}
    }
    match out.column {
        Some(PanelEdgeAction::Resize(width)) => demo.column = width,
        Some(PanelEdgeAction::Reset) => demo.column = COLUMN_WIDTH,
        None => {}
    }
    out
}

/// The grid cell's states, as it draws them at rest, with a sample picture or with none:
/// plain, selected, active, edited, with a status mark and with a long name, each with a
/// sample rating and labels, so the whole caption shows; then with labels off and with
/// square thumbnails.
pub(super) fn grid_cells(ui: &mut Ui, t: &Theme) {
    use ColourLabel::*;
    let ctx = ui.ctx().clone();
    let (wide, tall) = (sample_picture(&ctx, true), sample_picture(&ctx, false));
    let rating = |stars, rejected, labels: &[ColourLabel]| {
        Some(CellRating {
            stars,
            rejected,
            labels: ColourLabels::of(labels.iter().copied()),
        })
    };
    ui.spacing_mut().item_spacing = vec2(t.spacing.m, t.spacing.m);
    // Rows of cells from the top, so cells with and without captions line up.
    let rows = egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true);
    ui.with_layout(rows, |ui| {
        let cell = |name| GridCell::new(name);
        cell("IMG_2041.ARW")
            .picture(Some(wide))
            .rating(rating(3, false, &[Red, Yellow, Green]))
            .show(ui);
        cell("IMG_2042.ARW")
            .picture(Some(tall))
            .selected(true)
            .rating(rating(1, false, &[Red]))
            .show(ui);
        cell("IMG_2043.ARW")
            .picture(Some(tall))
            .active(true)
            .selected(true)
            .edited(true)
            .rating(rating(2, false, &[Blue, Purple]))
            .show(ui);
        cell("IMG_2044.CR3")
            .picture(Some(wide))
            .status(Some(CellStatus::ViewOnly))
            .rating(rating(4, true, &[]))
            .show(ui);
        cell("IMG_2045.NEF")
            .status(Some(CellStatus::Unreadable("not an Apertrust edit")))
            .rating(rating(0, false, &[]))
            .show(ui);
        cell("Wedding_2026-10-31_ceremony_0042.DNG")
            .picture(Some(wide))
            .rating(rating(5, false, &[Green]))
            .show(ui);
    });
    ui.with_layout(rows, |ui| {
        let cell = |name| GridCell::new(name);
        // Without a rating, as the library has none yet: the name alone.
        cell("IMG_2046.ARW").picture(Some(wide)).show(ui);
        // Labels off: the picture alone, the corner marks kept.
        cell("IMG_2047.ARW")
            .picture(Some(tall))
            .edited(true)
            .labels(false)
            .active(true)
            .show(ui);
        // Square thumbnails: each fills its square, the ring round the square.
        cell("IMG_2048.ARW")
            .picture(Some(wide))
            .square(true)
            .selected(true)
            .show(ui);
        cell("IMG_2049.ARW")
            .picture(Some(tall))
            .square(true)
            .edited(true)
            .show(ui);
        // Small: the name alone, cut in its middle.
        cell("P1044066.RW2")
            .side(84.0)
            .picture(Some(wide))
            .rating(rating(3, false, &[Red]))
            .show(ui);
    });
}

/// A sample thumbnail for the gallery's cells, 3:2 or 2:3: a sky over a field, made once.
fn sample_picture(ctx: &egui::Context, landscape: bool) -> CellPicture {
    let id = egui::Id::unique(if landscape {
        "gallery wide picture"
    } else {
        "gallery tall picture"
    });
    let handle = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id));
    let handle = handle.unwrap_or_else(|| {
        let [w, h] = if landscape { [30, 20] } else { [20, 30] };
        let pixels = (0..w * h)
            .map(|i| {
                if i / w < h * 3 / 5 {
                    Color32::from_rgb(122, 147, 168)
                } else {
                    Color32::from_rgb(90, 107, 78)
                }
            })
            .collect();
        let image = egui::ColorImage::new([w, h], pixels);
        let handle = ctx.load_texture("gallery sample", image, egui::TextureOptions::NEAREST);
        ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
        handle
    });
    CellPicture {
        texture: handle.id(),
        size: handle.resolution_vec2(),
    }
}

/// The sheet's state, which its caller keeps (`docs/gui.md`, Sheets): its photos' checks,
/// the eight imported before left unchecked and the rest checked, the first new one active,
/// and its column's width.
#[derive(Clone, Debug)]
pub(super) struct SheetDemo {
    pub(super) checks: Checks,
    column: f32,
    /// The Import tool's rows: Folder, Subfolder and Import name, as typed.
    rows: [String; 3],
    /// The order of its buttons: the platform's, unless a test chooses one.
    pub(super) order: ButtonOrder,
}

/// The sample sheet's photos, and how many of the first were imported before.
const SHEET_PHOTOS: usize = 40;
const IMPORTED_BEFORE: usize = 8;

impl Default for SheetDemo {
    fn default() -> Self {
        let mut checks = Checks::new(SHEET_PHOTOS);
        for photo in IMPORTED_BEFORE..SHEET_PHOTOS {
            checks.set(photo, true);
        }
        checks.set_active(Some(IMPORTED_BEFORE));
        SheetDemo {
            checks,
            column: COLUMN_WIDTH,
            rows: [
                "$(FOLDER.PICTURES)/Apertrust".to_owned(),
                "$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)".to_owned(),
                "Wedding".to_owned(),
            ],
            order: ButtonOrder::platform(),
        }
    }
}
