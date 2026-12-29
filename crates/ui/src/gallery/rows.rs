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

//! The rows a page is made of: the Settings controls, setting rows, line rows, the fields
//! row, field rows, fact lists, tags and the timeline rail.

use egui::{Align2, Color32, FontId, Frame, RichText, Sense, Ui, pos2, vec2};

use crate::Icon;
use crate::components::{
    EndItem, Fact, FactCut, FactEnd, FactList, FieldWell, FieldsRow, Fix, LineReadout, LineRow,
    LineStart, PathChoice, PathRow, PickerButton, Problem, Rail, RailLine, RailNode, Returned,
    RowField, Tag, TextFieldRow, ToggleRow, Variable,
};
use crate::i18n::Args;
use crate::popup::{Entry, Item};
use crate::theme::Theme;

/// The Import tool's rows in the sample sheet's column: Folder, Subfolder with a problem
/// that warns, and Import name, whose Return presses the sheet's primary button; `rows`
/// holds what they hold, as typed.
pub(super) fn setting_rows_of(ui: &mut Ui, rows: &mut [String; 3], returned: &mut Returned) {
    const FIX_MONTH: [Fix; 1] = [Fix {
        id: "use-month",
        text: "Use $(MONTH)",
    }];
    let base = ui.scope_id();
    let id = |name: &str| base.with(name);
    ui.spacing_mut().item_spacing.y = 0.0;
    let folder = PathRow::new(id("folder"), "Folder", &rows[0], &PATH_VARIABLES)
        .folder("Choose a folder")
        .show(ui);
    let subfolder = PathRow::new(id("subfolder"), "Subfolder", &rows[1], &PATH_VARIABLES)
        .choices("Subfolders", &SUBFOLDER_CHOICES)
        .problem(Some(
            Problem::new("Two imports on one day go into one folder").fixes(&FIX_MONTH),
        ))
        .show(ui);
    let name = TextFieldRow::new(id("name"), "Import name", &rows[2]).show(ui);
    returned.0 |= name.returned;
    for (row, text) in [folder.text, subfolder.text, name.text]
        .into_iter()
        .enumerate()
    {
        if let Some(text) = text {
            rows[row] = text;
        }
    }
}

/// The variables the setting rows' path fields offer.
const PATH_VARIABLES: [Variable; 5] = [
    Variable {
        insert: "DAY",
        spelled: "$(DAY)",
        description: "day of the month",
    },
    Variable {
        insert: "IMPORT.NAME",
        spelled: "$(IMPORT.NAME)",
        description: "the import's name",
    },
    Variable {
        insert: "MONTH",
        spelled: "$(MONTH)",
        description: "month",
    },
    Variable {
        insert: "FOLDER.PICTURES",
        spelled: "$(FOLDER.PICTURES)",
        description: "the pictures folder",
    },
    Variable {
        insert: "YEAR",
        spelled: "$(YEAR)",
        description: "year",
    },
];

/// Subfolder's choices in its ⌄'s menu: two patterns, one chosen, and one not yet built.
const SUBFOLDER_CHOICES: [PathChoice; 3] = [
    PathChoice {
        id: "by-day",
        name: "By day, with the import's name",
        pattern: Some("$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)"),
        chosen: true,
        disabled: None,
    },
    PathChoice {
        id: "by-month",
        name: "By month",
        pattern: Some("$(YEAR)/$(MONTH)"),
        chosen: false,
        disabled: None,
    },
    PathChoice {
        id: "by-camera",
        name: "By camera",
        pattern: Some("$(EXIF.MAKER)/$(EXIF.MODEL)"),
        chosen: false,
        disabled: Some("Comes in a later version"),
    },
];

/// The setting rows the Tools panel lacks (`docs/gui.md`, The rows the tool panel lacks),
/// `width` points wide, as the Import tool's form has them: path rows at rest, with a
/// problem that warns and one that stops the job, a long pattern scrolling in its field,
/// and disabled; then text field rows the same.
pub(super) fn setting_rows(ui: &mut Ui, width: f32) {
    const FIX_MONTH: [Fix; 1] = [Fix {
        id: "use-month",
        text: "Use $(MONTH)",
    }];
    const FIX_FOLDER: [Fix; 1] = [Fix {
        id: "choose-folder",
        text: "Choose a folder…",
    }];
    let later = "Comes in a later version";
    ui.push_id(("setting rows", width as u32), |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let base = ui.scope_id();
            let id = |name: &str| base.with(name);
            PathRow::new(
                id("folder"),
                "Folder",
                "$(FOLDER.PICTURES)/Apertrust",
                &PATH_VARIABLES,
            )
            .folder("Choose a folder")
            .tip("~/Pictures/Apertrust")
            .show(ui);
            PathRow::new(
                id("subfolder"),
                "Subfolder",
                "$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)",
                &PATH_VARIABLES,
            )
            .choices("Subfolders", &SUBFOLDER_CHOICES)
            .problem(Some(
                Problem::new("Two imports on one day go into one folder").fixes(&FIX_MONTH),
            ))
            .show(ui);
            PathRow::new(id("broken"), "Subfolder", "$(YEAR)$(MONT)", &PATH_VARIABLES)
                .choices("Subfolders", &SUBFOLDER_CHOICES)
                .problem(Some(
                    Problem::new("Unknown variable $(MONT)")
                        .stops(true)
                        .fixes(&FIX_MONTH),
                ))
                .show(ui);
            PathRow::new(
                id("long"),
                "Folder",
                "/Volumes/Photos NAS/Clients/2026/Weddings/$(YEAR)$(MONTH)$(DAY)_$(IMPORT.NAME)",
                &PATH_VARIABLES,
            )
            .problem(Some(
                Problem::new("Photos NAS is not connected").fixes(&FIX_FOLDER),
            ))
            .folder("Choose a folder")
            .show(ui);
            PathRow::new(
                id("file name"),
                "File name",
                "$(FILE.NAME).$(FILE.EXTENSION)",
                &PATH_VARIABLES,
            )
            .choices("File names", &SUBFOLDER_CHOICES)
            .problem(Some(Problem::new("Not drawn while disabled")))
            .disabled(later)
            .show(ui);
            TextFieldRow::new(id("name"), "Import name", "Wedding")
                .tip("Fills $(IMPORT.NAME)")
                .show(ui);
            TextFieldRow::new(id("empty name"), "Import name", "")
                .hint("Optional")
                .problem(Some(Problem::new(
                    "Without a name, today's imports share a folder",
                )))
                .show(ui);
            TextFieldRow::new(id("bad name"), "Import name", "Wed/ding")
                .problem(Some(Problem::new("A name cannot hold /").stops(true)))
                .show(ui);
            TextFieldRow::new(
                id("job code"),
                "A label longer than its line can hold",
                "Wedding",
            )
            .disabled(later)
            .show(ui);
        });
    });
}

/// The fields row's three looks, each at the Tools panel's row width or under its least.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fold {
    /// One line, at the Tools panel's 320 points less its gutters.
    Line,
    /// Folded, 140 points wide, under its least width.
    Folded,
    /// One line, the height given for the run, drawn disabled.
    Given,
}

/// The fields row (decision 107): Export's size in pixels on one line, the same folded
/// below its least width, and with one field given for the run.
pub(super) fn fields_rows(ui: &mut Ui, t: &Theme, demo: &mut [f64; 2]) {
    for (fold, about) in [
        (
            Fold::Line,
            "One line, the fields sharing its width, no label: Size in pixels.",
        ),
        (
            Fold::Folded,
            "Below its least width, a labelled row per field, its unit after it.",
        ),
        (
            Fold::Given,
            "A field --conf gives: disabled, saying so in its tooltip.",
        ),
    ] {
        ui.label(RichText::new(about).color(t.colors.text_secondary));
        fields_row(ui, demo, fold);
        ui.add_space(t.spacing.s);
    }
}

/// The lens line's looks: Lens Correction's focal length, aperture and distance, typed
/// numbers whose labels are their units, `[50] mm  f/ [5.6]  [1000] m`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lens {
    /// One line, each field holding a value.
    Line,
    /// One line, a photo recording no focal length or aperture: both 0, in the warning state.
    Unknown,
    /// Folded, 200 points wide, under its least width, into three labelled rows.
    Folded,
}

/// One of the lens line's looks, `look`, over the focal length, aperture and distance `demo`
/// holds, which a value typed in the line changes.
pub(super) fn lens_row(ui: &mut Ui, demo: &mut [f64; 3], look: Lens) {
    const REFUSED: &str = "A value above 0, please";
    const UNKNOWN: [&str; 2] = ["Focal length unknown: type it", "Aperture unknown: type it"];
    let width = if look == Lens::Folded { 200.0 } else { 296.0 };
    let shown = if look == Lens::Unknown {
        [0.0, 0.0, demo[2]]
    } else {
        *demo
    };
    let focal = RowField::new("Focal length", shown[0], 0.0..=10_000.0)
        .decimals(1)
        .trimmed()
        .unit("mm")
        .above(0.0, REFUSED);
    let aperture = RowField::new("Aperture", shown[1], 0.0..=1000.0)
        .decimals(2)
        .trimmed()
        .before("f/")
        .above(0.0, REFUSED);
    let distance = RowField::new("Distance", shown[2], 0.0..=1000.0)
        .decimals(2)
        .trimmed()
        .unit("m")
        .above(0.0, REFUSED);
    let [focal, aperture] = if look == Lens::Unknown {
        [focal.warning(UNKNOWN[0]), aperture.warning(UNKNOWN[1])]
    } else {
        [focal, aperture]
    };
    let fields = [focal, aperture, distance];
    ui.push_id(("lens row", look as u8), |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            let id = ui.make_persistent_id("lens");
            let line = FieldsRow::new(id, "Focal length, aperture and distance", &fields);
            if let Some((at, value)) = line.show(ui) {
                demo[at] = value;
            }
        });
    });
}

/// One of the fields row's looks, `fold`, over the width and height `demo` holds.
pub(super) fn fields_row(ui: &mut Ui, demo: &mut [f64; 2], fold: Fold) {
    let width = if fold == Fold::Folded { 140.0 } else { 296.0 };
    let mut args = Args::new();
    args.set("flag", "--conf");
    let given = crate::translator(ui.ctx()).text_with("settings-overridden", Some(&args));
    let mut height = RowField::new("Height", demo[1], 0.0..=100_000.0)
        .before("×")
        .unit("px");
    if fold == Fold::Given {
        height = height.disabled(&given);
    }
    let fields = [
        RowField::new("Width", demo[0], 0.0..=100_000.0).unit("px"),
        height,
    ];
    ui.push_id(("fields row", fold as u8), |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            let id = ui.make_persistent_id("size");
            if let Some((at, value)) = FieldsRow::new(id, "Size in pixels", &fields).show(ui) {
                demo[at] = value.round();
            }
        });
    });
}

/// The Info tool's tags, on the panel and in its well, each saying in its tooltip what it
/// stands for, and its flash beside them, fired and not.
pub(super) fn tags(ui: &mut Ui, t: &Theme) {
    let line = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            Tag::new("AWB").tip("White balance: Auto").show(ui);
            Tag::new("WB").tip("White balance: Manual").show(ui);
            Tag::new("DNG").tip("Digital Negative").show(ui);
            Tag::new("CR3").tip("Canon Raw 3").show(ui);
            let side = vec2(crate::Icon::Flash.size(), crate::Icon::Flash.size());
            let (rect, _) = ui.allocate_exact_size(side, Sense::hover());
            crate::Icon::Flash.paint(ui.painter(), rect, t.colors.text);
            let (rect, _) = ui.allocate_exact_size(side, Sense::hover());
            crate::Icon::FlashOff.paint(ui.painter(), rect, t.colors.text_disabled);
        });
    };
    line(ui);
    ui.add_space(t.spacing.s);
    Frame::new()
        .fill(t.colors.sunken)
        .corner_radius(t.shape.radius)
        .inner_margin(t.spacing.s)
        .show(ui, line);
}

/// The Metadata tool's facts (decision 110): a file name cut in its middle keeping its
/// extension, a folder with its end item, a name, a value with none, its "—" saying why,
/// and a disabled row; then the same at 240 points, a long label cut at its 40% cap.
pub(super) fn fact_lists(ui: &mut Ui, t: &Theme) {
    let fact = |label, value, tip, cut| Fact {
        label,
        value,
        tip,
        cut,
        end: None,
        enabled: true,
        different: None,
    };
    let facts = [
        fact(
            "File name",
            Some("R0001225-a-very-long-name-for-a-photo.DNG"),
            "~/Pictures/2026-07 Lisbon/R0001225-a-very-long-name-for-a-photo.DNG",
            FactCut::File,
        ),
        Fact {
            end: Some(FactEnd {
                icon: crate::Icon::ShowInFolder,
                name: "Show in Finder",
                enabled: true,
                tip: None,
            }),
            ..fact(
                "Folder",
                Some("~/Pictures/2026-07 Lisbon/Day two/Morning"),
                "~/Pictures/2026-07 Lisbon/Day two/Morning",
                FactCut::Middle,
            )
        },
        fact(
            "Make",
            Some("RICOH IMAGING COMPANY, LTD."),
            "Make, EXIF 0x010F",
            FactCut::End,
        ),
        fact(
            "Subject distance",
            None,
            "The camera recorded no subject distance",
            FactCut::End,
        ),
        Fact {
            enabled: false,
            ..fact("Aperture", None, "Select a photo", FactCut::End)
        },
        // Several photos that differ in it: the word in `text_secondary`.
        Fact {
            different: Some("12 photos, 3 different lenses"),
            ..fact(
                "Lens",
                Some("Different"),
                "Summicron 28 mm · 7\nSummilux 35 mm · 4\nSummarit 50 mm · 1",
                FactCut::End,
            )
        },
        fact(
            "Image description (camera’s)",
            Some("A view over the river"),
            "ImageDescription, EXIF 0x010E",
            FactCut::End,
        ),
    ];
    for width in [296.0, 240.0] {
        ui.push_id(("fact list", width as u32), |ui| {
            ui.allocate_ui(vec2(width, 0.0), |ui| {
                ui.set_width(width);
                FactList::new("Basic", &facts).show(ui);
            });
        });
        ui.add_space(t.spacing.s);
    }
}

/// Field rows (decision 110), `width` points wide: a value at rest, one cut at three lines,
/// an empty one, a copy's name with its place after it, a pull-down, a disabled one and one
/// whose write failed, its warning button at its end. Each edits as the app's.
pub(super) fn field_wells(ui: &mut Ui, width: f32) {
    const COPYRIGHT: [(&str, &str); 3] = [
        ("", "Unknown"),
        ("True", "Copyrighted"),
        ("False", "Public domain"),
    ];
    let failed = || {
        vec![
            Entry::Item(Item::new("reason", "The disk is full").enabled(false)),
            Entry::Item(Item::new("try-again", "Try Again")),
        ]
    };
    ui.push_id(("field rows", width as u32), |ui| {
        ui.allocate_ui(vec2(width, 0.0), |ui| {
            ui.set_width(width);
            let column = FactList::column(ui, ["Description", "Copyright status"]);
            let base = ui.scope_id();
            let id = |name: &str| base.with(name);
            let rows = [
                ("Title", "Morning market, Alfama"),
                (
                    "Description",
                    "Fish stalls before the crowd, the light coming in low over the river, \
                     the gulls already about, the first trams climbing towards the castle.",
                ),
                ("Notes", ""),
            ];
            for (label, text) in rows {
                FieldWell::new(id(label), label, text, column)
                    .lines(label != "Title")
                    .show(ui);
            }
            FieldWell::new(id("Copy"), "Copy", "Black and white", column)
                .after("2 of 3")
                .show(ui);
            FieldWell::new(id("Copyright status"), "Copyright status", "True", column)
                .choice(&COPYRIGHT)
                .show(ui);
            // Twelve photos holding two titles and none: Different, its ⌄ the values.
            let values = vec![
                Entry::Item(Item::new("value-0", "Morning market, Alfama").shortcut("7")),
                Entry::Item(Item::new("value-1", "Alfama, before the crowd").shortcut("4")),
                Entry::Separator,
                Entry::Item(Item::new("clear", "Clear on 12 Photos")),
            ];
            FieldWell::new(id("Headline"), "Headline", "", column)
                .different(
                    "Different",
                    "12 photos, 2 different headlines. Typing replaces them all.",
                )
                .values("Headlines of the 12 photos", values)
                .tip("Headline of 12 photos")
                .show(ui);
            FieldWell::new(id("Creator"), "Creator", "Ana Sousa", column)
                .enabled(false)
                .tip("Every selected photo is view-only")
                .show(ui);
            FieldWell::new(
                id("Copyright notice"),
                "Copyright notice",
                "© 2026 Ana Sousa",
                column,
            )
            .warning("Copyright notice was not saved", failed())
            .show(ui);
        });
    });
}

/// The picker button's states (`docs/pickers.md`, The picker button), pinned as the
/// buttons' strip pins them, then the active picker's marks over a light, a dark and a busy
/// photo: an area with its handles, a point with its sampled colour, and each focused.
/// Decision 107's line rows, each one line, a tool panel's width, with a toggle's end
/// items: a label with a picker and an icon button, as AgX's Auto tune levels and Read
/// exposure; a control's reset label with icon buttons, as Orientation's; a readout with
/// its swatch and a picker, as Colour Calibration's CCT; a label with a text button; a
/// label with a menu button; and a toggle with a text button after its switch, as AgX's
/// Reverse all and Copy from before.
pub(super) fn line_rows(ui: &mut Ui, t: &Theme, reverse_all: &mut bool) {
    ui.push_id("line rows", |ui| {
        ui.set_width(296.0);
        LineRow::new(
            LineStart::Label("Auto tune levels"),
            vec![
                EndItem::Picker(PickerButton::new(
                    "Auto tune levels: pick from the photo",
                    false,
                )),
                EndItem::Icon {
                    icon: Icon::Camera,
                    name: "Read exposure",
                    promise: Some("Read exposure from the metadata and the Exposure tool."),
                    enabled: true,
                },
            ],
        )
        .show(ui);
        LineRow::new(
            LineStart::Control {
                label: "Orientation",
                name: "Orientation",
                promise: Some("Double-click to reset."),
                enabled: true,
            },
            vec![
                EndItem::Icon {
                    icon: Icon::RotateLeft,
                    name: "Rotate 90° anticlockwise",
                    promise: None,
                    enabled: true,
                },
                EndItem::Icon {
                    icon: Icon::RotateRight,
                    name: "Rotate 90° clockwise",
                    promise: None,
                    enabled: true,
                },
            ],
        )
        .show(ui);
        LineRow::new(
            LineStart::Readouts(vec![LineReadout {
                text: "CCT: 5003 K (daylight)",
                promise: "The illuminant's correlated colour temperature.",
                swatch: Some((Color32::from_rgb(255, 244, 229), "The illuminant's colour")),
                widest: &[],
            }]),
            vec![EndItem::Picker(PickerButton::new(
                "Illuminant: pick from the photo",
                true,
            ))],
        )
        .show(ui);
        LineRow::new(
            LineStart::Label("Exposure range"),
            vec![EndItem::Text {
                label: "Read exposure",
                name: "Read exposure",
                promise: Some("Read exposure from the metadata and the Exposure tool."),
                enabled: true,
            }],
        )
        .show(ui);
        LineRow::new(
            LineStart::Label("Reset primaries"),
            vec![EndItem::Menu {
                icon: Icon::PrimariesMenu,
                name: "Reset primaries",
                promise: Some("Reset primaries to a predefined configuration."),
                enabled: true,
                entries: ["Blender-like", "Smooth", "Unmodified"]
                    .into_iter()
                    .map(|text| Entry::Item(Item::new(text, text)))
                    .collect(),
            }],
        )
        .show(ui);
        let (toggled, _) = ToggleRow::new("Reverse all", *reverse_all)
            .end(vec![EndItem::Text {
                label: "Set from above",
                name: "Set from above",
                promise: Some("Set parameters to completely reverse primaries modifications."),
                enabled: !*reverse_all,
            }])
            .show_with_end(ui);
        if let Some(on) = toggled {
            *reverse_all = on;
        }
    });
    ui.label(
        RichText::new(
            "One 26-point line: a label, a control's reset label or a readout, then the end \
             items, pickers, 18-point icon buttons, text buttons and menu buttons, 4 points \
             apart; a toggle draws them after its switch.",
        )
        .color(t.colors.text_secondary),
    );
}

/// The rail History draws its steps on (`Rail`), as a list of rows with no space between
/// them, so the rail runs through: an undone group, hollow, and an undone step on a
/// dashed rail; the end, the larger filled dot, on the chosen band; a step; Reset's glyph,
/// then Reset at the end, ringed; a group at the end and a group, squares; and a step
/// drawn disabled, where the rail ends.
pub(super) fn rails(ui: &mut Ui, t: &Theme) {
    use RailLine::{Dashed, Solid};
    let group = |end, undone| RailNode::Group { end, undone };
    let rows: [(&str, RailNode, RailLine, RailLine, bool); 9] = [
        (
            "Group, undone",
            group(false, true),
            RailLine::None,
            Dashed,
            true,
        ),
        ("Undone", RailNode::Undone, Dashed, Dashed, true),
        ("End", RailNode::End, Dashed, Solid, true),
        ("Step", RailNode::Step, Solid, Solid, true),
        ("Reset", RailNode::Reset { end: false }, Solid, Solid, true),
        (
            "Reset, the end",
            RailNode::Reset { end: true },
            Solid,
            Solid,
            true,
        ),
        ("Group, the end", group(true, false), Solid, Solid, true),
        ("Group", group(false, false), Solid, Solid, true),
        ("Disabled", RailNode::End, Solid, RailLine::None, false),
    ];
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (name, node, above, below, enabled) in rows {
            let (rect, _) = ui.allocate_exact_size(vec2(220.0, t.sizes.panel_line), Sense::hover());
            let painter = ui.painter();
            let end = enabled
                && matches!(
                    node,
                    RailNode::End
                        | RailNode::Reset { end: true }
                        | RailNode::Group { end: true, .. }
                );
            let ground = if end {
                t.colors.list_chosen
            } else {
                t.colors.panel
            };
            painter.rect_filled(rect, if end { t.shape.radius } else { 0.0 }, ground);
            let rail = Rail { node, above, below };
            rail.paint(painter, rect, rect.left() + 12.0, ground, enabled, t);
            let ink = match (end, enabled) {
                (_, false) => t.colors.text_disabled,
                (true, true) => t.colors.text_strong,
                (false, true) => t.colors.text,
            };
            painter.text(
                pos2(rect.left() + 28.0, rect.center().y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(t.text.body),
                ink,
            );
        }
    });
}

/// The Settings controls' sample values, a row of each kind as General shows them, and
/// those no setting has yet: a text area, a pattern, a folder, a readout and an action.
#[derive(Clone, Debug)]
pub(super) struct SettingsDemo {
    theme: usize,
    /// The accent chosen; none for the theme's own, the default.
    accent: Option<egui::Color32>,
    locale: usize,
    scale: f64,
    marker: usize,
    menu: usize,
    reopen: bool,
    keep_log: bool,
    domains: [bool; 9],
    note: String,
    budget: f64,
    pattern: String,
    folder: String,
    search: String,
    /// The notes of a rating of 3 stars and of the purple label.
    notes: [String; 2],
}

impl Default for SettingsDemo {
    fn default() -> Self {
        SettingsDemo {
            theme: 0,
            accent: None,
            locale: 0,
            scale: 110.0,
            marker: 2,
            menu: 0,
            reopen: true,
            keep_log: false,
            domains: [true, true, true, true, false, true, true, true, false],
            note: "Before and after the driver update".to_owned(),
            budget: 4096.0,
            pattern: "$(FILE.FOLDER)/darktable_exported/$(FILE.NAME)".to_owned(),
            folder: "~/Pictures/Export".to_owned(),
            search: String::new(),
            notes: ["Print candidates".to_owned(), String::new()],
        }
    }
}

/// Each Settings control in its row, the column at the row's end (`docs/gui.md`, The
/// Settings dialog): a combo changed from its default and one at it, the accent's
/// swatches, a slider, two segmented choices, switches on, off and disabled,
/// chips, a text area, a number waiting for a restart, a pattern, two texts after a glyph,
/// a star's and a label's, a folder, a readout and an action; then the switch in each
/// state.
#[expect(
    clippy::too_many_lines,
    reason = "one gallery demo, a sample of each state"
)]
pub(super) fn settings_controls(ui: &mut Ui, t: &Theme, demo: &mut SettingsDemo) {
    use crate::components::settings::{
        Button as SettingButton, Chips, Combo, Folder, Number, Picked, Readout, RowGlyph, Search,
        Segmented as Segments, SettingRow, Slider, Swatch, Swatches, Switch as SettingSwitch, Text,
        TextArea,
    };
    use crate::components::{ButtonState as State, ColourLabel, Variable};
    let themes = ["Dark", "Grey", "Light", "High contrast"];
    let locales = ["English (UK)", "English (US)", "Українська", "Polski"];
    let shapes = ["Triangle", "Circle", "Square"];
    let menus = ["Apertrust icon", "Menu"];
    let domains = [
        "GPU",
        "Raw",
        "Pipe",
        "Performance",
        "Memory",
        "Settings",
        "Control",
        "Events",
        "Verbose",
    ];
    let variables = [
        Variable {
            insert: "FILE.FOLDER",
            spelled: "$(FILE.FOLDER)",
            description: "folder containing the input image",
        },
        Variable {
            insert: "FILE.NAME",
            spelled: "$(FILE.NAME)",
            description: "basename of the input image",
        },
    ];
    egui::Frame::new().fill(t.colors.panel).show(ui, |ui| {
        ui.set_width(ui.available_width().min(560.0));
        ui.push_id("settings controls", |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut row = SettingRow::new("theme", "Theme");
            if demo.theme != 0 {
                row = row.changed("Dark");
            }
            let out = row.show(ui, |ui| {
                Combo::new("Theme", &themes, Some(demo.theme)).show(ui)
            });
            if let Some(i) = out.inner {
                demo.theme = i;
            }
            if out.reset {
                demo.theme = 0;
            }
            let mut row = SettingRow::new("accent", "Accent colour");
            if demo.accent.is_some() {
                row = row.changed("theme default");
            }
            // The theme's own, then the accents Settings offers, named in the language shown.
            let words = crate::translator(ui.ctx());
            let own = words.text("accent-theme-default");
            let default = Swatch {
                colour: t.colors.accent,
                name: &own,
            };
            let names =
                crate::theme::OFFERED_ACCENTS.map(|(id, _)| words.text(&format!("accent-{id}")));
            let offered: Vec<Swatch> = (crate::theme::OFFERED_ACCENTS.iter().zip(&names))
                .map(|((_, colour), name)| Swatch {
                    colour: *colour,
                    name,
                })
                .collect();
            let out = row.show(ui, |ui| {
                let shown = demo.accent.unwrap_or(t.colors.accent);
                Swatches::new("accent", "Accent colour", shown, &offered)
                    .with_default(default, demo.accent.is_none())
                    .show(ui)
            });
            match out.inner {
                Some(Picked::Colour(colour)) => demo.accent = Some(colour),
                Some(Picked::Default) => demo.accent = None,
                None => {}
            }
            if out.reset {
                demo.accent = None;
            }
            let out = SettingRow::new("locale", "Language").show(ui, |ui| {
                Combo::new("Language", &locales, Some(demo.locale)).show(ui)
            });
            if let Some(i) = out.inner {
                demo.locale = i;
            }
            let mut row = SettingRow::new("scale", "Interface size");
            if demo.scale != 100.0 {
                row = row.changed("100 %");
            }
            let out = row.show(ui, |ui| {
                Slider::new("scale", "Interface size", demo.scale, 50.0..=300.0)
                    .step(10.0)
                    .unit("%")
                    .show(ui)
            });
            if let Some(value) = out.inner {
                demo.scale = value;
            }
            if out.reset {
                demo.scale = 100.0;
            }
            let out = SettingRow::new("marker", "Slider marker").show(ui, |ui| {
                Segments::new("Slider marker", &shapes, Some(demo.marker))
                    .icons_with_words(&[
                        Some(Icon::MarkerTriangle),
                        Some(Icon::MarkerCircle),
                        Some(Icon::MarkerSquare),
                    ])
                    .show(ui)
            });
            if let Some(i) = out.inner {
                demo.marker = i;
            }
            let out = SettingRow::new("menu", "Menu button").show(ui, |ui| {
                Segments::new("Menu button", &menus, Some(demo.menu))
                    .icons_with_words(&[Some(Icon::AppIcon), Some(Icon::Menu)])
                    .show(ui)
            });
            if let Some(i) = out.inner {
                demo.menu = i;
            }
            let out = SettingRow::new("reopen", "Reopen what was open last")
                .whole_row(true)
                .show(ui, |ui| {
                    SettingSwitch::new(&mut demo.reopen, "Reopen what was open last")
                        .show(ui)
                        .changed()
                });
            if out.clicked {
                demo.reopen = !demo.reopen;
            }
            let mut row = SettingRow::new("keep log", "Keep a log of this session").whole_row(true);
            if demo.keep_log {
                row = row.changed("Off");
            }
            let out = row.show(ui, |ui| {
                SettingSwitch::new(&mut demo.keep_log, "Keep a log of this session")
                    .show(ui)
                    .changed()
            });
            if out.clicked {
                demo.keep_log = !demo.keep_log;
            }
            if out.reset {
                demo.keep_log = false;
            }
            SettingRow::new("overridden", "Square thumbnails")
                .disabled("Set by --conf for this run")
                .show(ui, |ui| {
                    SettingSwitch::new(&mut true, "Square thumbnails").show(ui)
                });
            let out = SettingRow::new("domains", "Log categories").show(ui, |ui| {
                Chips::new("Log categories", &domains, &demo.domains).show(ui)
            });
            if let Some((i, on)) = out.inner {
                demo.domains[i] = on;
            }
            let out = SettingRow::new("note", "Note in each log").show(ui, |ui| {
                TextArea::new("note", "Note in each log", &demo.note).show(ui)
            });
            if let Some(text) = out.inner {
                demo.note = text;
            }
            let mut row = SettingRow::new("budget", "Memory budget").after_restart(true);
            if demo.budget != 2048.0 {
                row = row.changed("2048 MiB");
            }
            let out = row.show(ui, |ui| {
                Number::new("budget", "Memory budget", demo.budget, 256.0..=65536.0)
                    .step(256.0)
                    .unit("MiB")
                    .show(ui)
            });
            if let Some(value) = out.inner {
                demo.budget = value;
            }
            if out.reset {
                demo.budget = 2048.0;
            }
            let out = SettingRow::new("pattern", "File name").show(ui, |ui| {
                Text::new("pattern", "File name", &demo.pattern)
                    .variables(&variables)
                    .show(ui)
            });
            if let Some(text) = out.inner {
                demo.pattern = text;
            }
            let glyphs = [
                ("3 stars", RowGlyph::Icon(crate::Icon::StarFilled)),
                ("Purple", RowGlyph::Label(ColourLabel::Purple)),
            ];
            for ((label, glyph), name) in glyphs.into_iter().zip(&mut demo.notes) {
                let mut row = SettingRow::new(label, label).glyph(glyph);
                if !name.is_empty() {
                    row = row.changed("empty");
                }
                let out = row.show(ui, |ui| {
                    Text::new(label, label, name).hint("Add a note").show(ui)
                });
                if let Some(text) = out.inner {
                    *name = text;
                }
                if out.reset {
                    name.clear();
                }
            }
            let out = SettingRow::new("folder", "Export to").show(ui, |ui| {
                Folder::new("folder", "Export to", &demo.folder, "Choose folder").show(ui)
            });
            if let Some(text) = out.inner.text {
                demo.folder = text;
            }
            SettingRow::new("user data", "User data").show(ui, |ui| {
                Readout::new("~/.local/share/apertrust/a/rather/long/path/to/settings")
                    .path(true)
                    .button(SettingButton::new("Show").name("Show user data"))
                    .show(ui)
            });
            SettingRow::new("thumbnails", "Thumbnails").show(ui, |ui| {
                SettingButton::new("Clear")
                    .name("Clear thumbnails")
                    .fact("2,345 thumbnails, 120 MB")
                    .show(ui)
            });
        });
    });
    ui.add_space(t.spacing.m);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.spacing.m;
        for state in [
            State::Rest,
            State::Hover,
            State::Pressed,
            State::Focus,
            State::Disabled,
        ] {
            for on in [false, true] {
                let mut on = on;
                ui.allocate_ui(
                    vec2(
                        t.sizes.target_of(t.sizes.setting_switch_width),
                        t.sizes.setting_control,
                    ),
                    |ui| {
                        SettingSwitch::new(&mut on, "Sample").state(state).show(ui);
                    },
                );
            }
        }
    });
    // The toolbar's Find a setting, empty and holding a word.
    ui.add_space(t.spacing.m);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.spacing.m;
        for (i, held) in [demo.search.clone(), "log".to_owned()]
            .into_iter()
            .enumerate()
        {
            ui.allocate_ui(vec2(180.0, t.sizes.setting_control), |ui| {
                let typed = Search::new(("gallery search", i), "Find a setting", &held).show(ui);
                if let (0, Some(typed)) = (i, typed) {
                    demo.search = typed;
                }
            });
        }
    });
}

/// The rows' sample state.
#[derive(Clone, Debug)]
pub(super) struct RowsDemo {
    /// The line rows' Reverse all, which dims Set from above while on.
    pub(super) reverse_all: bool,
    /// The fields row's width and height in pixels.
    pub(super) fields: [f64; 2],
    /// The lens line's focal length in millimetres, aperture and distance in metres.
    pub(super) lens: [f64; 3],
    /// The Settings controls' values.
    pub(super) settings: SettingsDemo,
}

impl Default for RowsDemo {
    fn default() -> Self {
        RowsDemo {
            reverse_all: false,
            fields: [2048.0, 1365.0],
            lens: [50.0, 5.6, 1000.0],
            settings: SettingsDemo::default(),
        }
    }
}
