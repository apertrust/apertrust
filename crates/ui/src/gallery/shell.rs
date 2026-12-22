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

//! The shell around the photo: the Toolbar and its customising, the cursor well, the
//! menu button's menu, the viewer bar, the Browser, in Touch mode Select mode's batch bar,
//! and jobs.

use egui::{Frame, RichText, Sense, Ui, vec2};

use crate::components::{
    BatchBar, Browser, BrowserAction, ButtonState, CaptionStyle, CellRating, CellStatus,
    ColourLabel, ColourLabels, CursorWell, CursorWellAction, Customising, FileManager, Job,
    JobFailure, JobMessage, JobPhase, Jobs, Margin, MenuButtonStyle, Overlays, PhotoCaption,
    PhotoFrame, SaveState, Thumb, Toggle, Toolbar, ToolbarAction, ToolbarButton, ToolbarEntry,
    ViewerBar, ViewerBarAction, WellCursor, WellGroup, WellOption, WellSetting, Zoom,
};
use crate::i18n::Args;
use crate::popup::{self, Answer, Entry, Item, Request, Submenu};
use crate::theme::Theme;
use crate::{Icon, Mode, mode};

use super::Demo;

/// The cursors' well (decision 104; `docs/cursors.md`, The well): Phase 2's Select and
/// Pick, live, the gallery keeping what the app keeps; Pick's face in each state, pinned;
/// then what later phases bring, a group of one with a setting and a chosen cursor with
/// amounts, its triangle at its face's corner.
#[expect(
    clippy::too_many_lines,
    reason = "the section's sample groups, one after the other"
)]
pub(super) fn cursor_wells(ui: &mut Ui, t: &Theme, demo: &mut CursorsDemo) {
    const COLUMN: f32 = 84.0;
    let select = [WellCursor::new(Icon::Select, "Select")
        .key("Esc")
        .how("Click a mark to select it, drag to move it; drag elsewhere to pan a zoomed photo")];
    let picks = [
        WellCursor::new(Icon::PickWhiteBalance, "White balance picker")
            .key("K")
            .how("Click a neutral area, or drag one"),
        WellCursor::new(Icon::PickExposure, "Exposure picker")
            .how("Click an area for Exposure's target, or drag one"),
    ];
    let pick_settings = [WellSetting::Toggle {
        name: "Show the last pick on the photo",
        on: !demo.hide_last_pick,
    }];
    let groups = [
        WellGroup::new("Select", &select, 0),
        WellGroup::new("Pick", &picks, demo.pick).settings(&pick_settings),
    ];
    ui.push_id("cursor well", |ui| {
        let action = CursorWell::new(&groups).chosen(demo.chosen).show(ui);
        match action {
            Some(CursorWellAction::Cursor { group, cursor }) => {
                demo.chosen = group;
                if group == 1 {
                    demo.pick = cursor;
                }
            }
            Some(CursorWellAction::Toggle { on, .. }) => demo.hide_last_pick = !on,
            _ => {}
        }
    });
    ui.label(
        RichText::new(
            "Phase 2's well, 71 points: Select and Pick on a sunken track, the chosen \
             cursor's icon in the accent and heavier, no plates; Pick's chevron lists its \
             cursors, then its setting.",
        )
        .color(t.colors.text_secondary),
    );
    let pick = [WellGroup::new("Pick", &picks, 0).settings(&pick_settings)];
    let states: [(&str, Option<ButtonState>, bool); 6] = [
        ("Rest", None, false),
        ("Hover", Some(ButtonState::Hover), false),
        ("Held", Some(ButtonState::Pressed), false),
        ("Chosen", None, true),
        ("Focus", Some(ButtonState::Focus), false),
        ("Disabled", None, false),
    ];
    ui.push_id("cursor well states", |ui| {
        ui.horizontal(|ui| {
            for (name, state, chosen) in states {
                // The well, 30 points, and its name under it.
                let size = vec2(COLUMN, t.sizes.toolbar + t.sizes.row);
                let layout = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(size, layout, |ui| {
                    ui.set_width(COLUMN);
                    ui.push_id(name, |ui| {
                        let mut well = CursorWell::new(&pick);
                        if let Some(state) = state {
                            well = well.state(0, state);
                        }
                        if chosen {
                            well = well.chosen(0);
                        }
                        if name == "Disabled" {
                            well = well.disabled("No photo is shown");
                        }
                        well.show(ui);
                        ui.label(RichText::new(name).color(t.colors.text_secondary));
                    });
                });
            }
        });
    });
    // Later: Copy and apply, a group of one with a setting, and a Brush with amounts, which
    // the pencil stands in for.
    let apply = [WellCursor::new(Icon::Apply, "Copy and apply")
        .how("Click a photo to apply the copied edit; Alt-click copies")];
    let what = [
        WellOption::new("The whole edit"),
        WellOption::new("The parts chosen in Copy Parts…"),
    ];
    let apply_settings = [WellSetting::Choice {
        heading: Some("A click applies"),
        options: &what,
        chosen: Some(0),
        disabled: None,
    }];
    // A group of one whose list holds two choices with no headings, then actions, one
    // disabled: a crop's frame orientation, its ratio and what a person does with it.
    let orientation = [
        WellOption::new("Landscape orientation"),
        WellOption::new("Portrait orientation").key("X"),
    ];
    let ratios = [
        WellOption::new("Free"),
        WellOption::new("Original"),
        WellOption::new("Square"),
        WellOption::new("16:9"),
    ];
    let crop_settings = [
        WellSetting::Choice {
            heading: None,
            options: &orientation,
            chosen: Some(0),
            disabled: None,
        },
        WellSetting::Choice {
            heading: None,
            options: &ratios,
            chosen: Some(0),
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::RotateRight,
            name: "Rotate the frame",
            key: Some("R"),
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::FlipHorizontal,
            name: "Flip the photo",
            key: None,
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::Straighten,
            name: "Straighten to a line",
            key: None,
            disabled: Some("The crop is off"),
        },
    ];
    let crop = [WellCursor::new(Icon::Crop, "Crop").key("C")];
    let brush = [WellCursor::new(Icon::Edited, "Brush")
        .key("B")
        .how("Paint the layer's mask; Alt subtracts")
        .amounts(true)];
    // Geometry's: two cursors, then four actions straight after them, no separator.
    let geometry = [
        WellCursor::new(Icon::Straighten, "Straighten"),
        WellCursor::new(Icon::Crop, "Perspective"),
    ];
    let turns = [
        WellSetting::Action {
            icon: Icon::RotateLeft,
            name: "Rotate 90° anticlockwise",
            key: None,
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::RotateRight,
            name: "Rotate 90° clockwise",
            key: None,
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::FlipHorizontal,
            name: "Flip horizontally",
            key: None,
            disabled: None,
        },
        WellSetting::Action {
            icon: Icon::FlipVertical,
            name: "Flip vertically",
            key: None,
            disabled: None,
        },
    ];
    let later = [
        WellGroup::new("Mask", &brush, 0),
        WellGroup::new("Copy and apply", &apply, 0).settings(&apply_settings),
        WellGroup::new("Geometry", &geometry, 0).settings(&turns),
        WellGroup::new("Crop", &crop, 0).settings(&crop_settings),
    ];
    ui.push_id("cursor well later", |ui| {
        CursorWell::new(&later).chosen(0).show(ui);
    });
    ui.label(
        RichText::new(
            "Later: a chosen cursor with amounts, its triangle at the corner, and a group of \
             one whose chevron holds its settings and actions alone.",
        )
        .color(t.colors.text_secondary),
    );
}

/// The cursors' well's state, which the app keeps (`docs/cursors.md`, A cursor): the chosen
/// group, Pick's active cursor and its setting.
#[derive(Clone, Debug, Default)]
pub(super) struct CursorsDemo {
    /// Select's at every start.
    chosen: usize,
    pick: usize,
    hide_last_pick: bool,
}

/// A sample of the menus as the menu button opens them, with access keys at the top,
/// submenus, keys, check marks, separators and disabled items. The words stand in for the
/// app's.
fn sample_menu(anchor: egui::Rect) -> Request {
    let entries = vec![
        Submenu::new(
            "file",
            "&File",
            vec![
                Item::new("open", "Open…").shortcut("Ctrl+O").into(),
                Submenu::new(
                    "open-recent",
                    "Open Recent",
                    vec![
                        Item::new("recent-1", "Holidays 2026").into(),
                        Item::new("recent-2", "Studio").into(),
                    ],
                )
                .into(),
                Entry::Separator,
                Item::new("export", "Export…")
                    .shortcut("Ctrl+E")
                    .enabled(false)
                    .into(),
                Entry::Separator,
                Item::new("quit", "Quit").shortcut("Ctrl+Q").into(),
            ],
        )
        .into(),
        Submenu::new(
            "edit",
            "&Edit",
            vec![
                Item::new("undo", "Undo").shortcut("Ctrl+Z").into(),
                Item::new("redo", "Redo")
                    .shortcut("Ctrl+Shift+Z")
                    .enabled(false)
                    .into(),
                Entry::Separator,
                Item::new("settings", "Settings…").shortcut("Ctrl+,").into(),
            ],
        )
        .into(),
        Submenu::new(
            "view",
            "&View",
            vec![
                Item::new("guides", "Guides")
                    .shortcut("G")
                    .checked(true)
                    .into(),
                Item::new("proof-margin", "Proof Margin")
                    .checked(false)
                    .into(),
                Item::new("before-after", "Before and After")
                    .shortcut("\\")
                    .checked(false)
                    .enabled(false)
                    .into(),
                Entry::Separator,
                Submenu::new(
                    "interface-size",
                    "Interface Size",
                    vec![
                        Item::new("larger", "Larger").shortcut("Ctrl+=").into(),
                        Item::new("smaller", "Smaller").shortcut("Ctrl+-").into(),
                    ],
                )
                .into(),
                Entry::Separator,
                Item::new("full-screen", "Full Screen")
                    .shortcut("F11")
                    .checked(false)
                    .into(),
            ],
        )
        .into(),
        Submenu::new(
            "help",
            "&Help",
            vec![Item::new("about", "About Apertrust").into()],
        )
        .into(),
    ];
    Request::pull_down(anchor, "Menu", entries)
}

/// The jobs spinner's states, as the Toolbar draws them: turning while jobs run, and with
/// none running the warning sign where one failed, nothing where none did; then the jobs
/// window's content, newest first, a row in each state the wireframe draws.
pub(super) fn jobs_section(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let mut failed = sample_jobs();
    failed.retain(|job| !job.phase.active());
    ui.horizontal(|ui| {
        for (i, jobs) in [sample_jobs(), failed].iter().enumerate() {
            ui.push_id(("spinner", i), |ui| {
                if let Some(spinner) = Jobs::new(jobs).spinner(ui)
                    && spinner.clicked()
                {
                    demo.last = "Jobs spinner: opened".to_owned();
                }
            });
            ui.add_space(t.spacing.l);
        }
    });
    ui.add_space(t.spacing.m);
    let jobs = sample_jobs();
    let mut asked = None;
    Frame::popup(ui.style())
        .fill(t.colors.panel)
        .inner_margin(t.spacing.m)
        .show(ui, |ui| {
            ui.set_width(380.0);
            asked = Jobs::new(&jobs)
                .file_manager(FileManager::Finder)
                .window(ui);
        });
    if let Some(action) = asked {
        demo.last = format!("Jobs window: {action:?}");
    }
}

/// Sample jobs, as the app would mirror them from the session: the oldest first, a
/// finished export, a failed one, a folder being read with no total, a running export with
/// another waiting.
fn sample_jobs() -> Vec<Job> {
    let folder = "~/Pictures/apertrust_exported";
    let wedding = "~/Pictures/Wedding/apertrust_exported";
    let title = |number: f64, total: f64| {
        JobMessage::new("job-export-photo")
            .number("number", number)
            .number("total", total)
            .text("storage", "disk")
    };
    let export = |id, phase, done: u64, total: u64| {
        Job::new(id, phase, title(done as f64, total as f64))
            .kind("export")
            .progress(done, Some(total))
    };
    // 14:02 on the local clock, whatever the time zone the gallery is drawn in.
    let two = chrono::NaiveDate::from_ymd_opt(2026, 10, 14)
        .and_then(|day| day.and_hms_opt(14, 2, 0))
        .and_then(|at| at.and_local_timezone(chrono::Local).single())
        .map_or(std::time::SystemTime::UNIX_EPOCH, Into::into);
    vec![
        export(1, JobPhase::Finished, 8, 8)
            .destination(folder)
            .outcome(
                JobMessage::new("job-export-finished")
                    .number("written", 8.0)
                    .number("skipped", 0.0)
                    .number("total", 8.0),
            )
            .ended_at(two),
        export(2, JobPhase::Failed, 11, 12)
            .destination(folder)
            .outcome(
                JobMessage::new("job-export-failed-outcome")
                    .number("written", 11.0)
                    .number("total", 12.0),
            )
            .failure(JobFailure {
                item: "IMG_2047.ARW".to_owned(),
                file: "IMG_2047.jpg".to_owned(),
                cause: "the disk is full".to_owned(),
            })
            .retry(true),
        Job::new(
            3,
            JobPhase::Running,
            JobMessage::new("job-folder").text("folder", "2026-10 Lisbon"),
        )
        .kind("folder")
        .progress(120, None)
        .cancellable(true),
        export(4, JobPhase::Running, 3, 12)
            .cancellable(true)
            .detail(
                JobMessage::new("job-export-now")
                    .number("done", 3.0)
                    .number("total", 12.0)
                    .text("photo", "IMG_2044.ARW"),
            )
            .destination(folder),
        export(5, JobPhase::Queued, 0, 5)
            .cancellable(true)
            .detail(
                JobMessage::new("job-export-queued")
                    .number("count", 5.0)
                    .text("folder", wedding),
            )
            .destination(wedding),
    ]
}

/// The Toolbar's entries as the app draws the complete workspace's list (decision 92), each
/// button named in `ctx`'s language with its `.toolbar` word as its label, those
/// `disabled` names drawn disabled: Browser, on, as the Browser at the left shows it
/// (decision 37), Grid, off, Import…, Export…, Reset, Undo and Redo, which fold last, the
/// cursors' well, the jobs and the save state between two flexible spaces, then Guides, a
/// space, Copy edit, Apply edit, Learn and Tools, on, as the Tools panel at the right shows
/// it: the list `data/workspaces/complete.toml` holds, as a test of the app's checks.
/// Guides' list is [`guides`]'s, Auto adjust's [`auto_adjust`]'s; Clipping warnings, placeable,
/// is [`clipping`]'s. Every button but Browser, Grid, Import…,
/// Guides, Learn and Tools, the app's own, is a tool's item, Export's or History's, which
/// folds first. The gallery and the design
/// system's tests draw it.
pub fn toolbar_entries(ctx: &egui::Context, disabled: &[&str]) -> Vec<ToolbarEntry> {
    let words = crate::translator(ctx);
    let made = |id: &'static str, icon: Icon| {
        let message = format!("action-{id}");
        let name = words.text(&message);
        let label = words
            .attribute(&message, "toolbar")
            .unwrap_or_else(|| name.clone());
        let button = ToolbarButton::new(id, icon, name).label(label);
        let button = button.enabled(!disabled.contains(&id));
        let own = [
            "browser",
            "browser-grid",
            "import",
            "auto-adjust",
            "guides",
            "clipping",
            "learn",
            "tools-panel",
        ];
        let button = button.folds_first(!own.contains(&id));
        button.folds_last(["undo", "redo"].contains(&id))
    };
    let button = |id: &'static str, icon: Icon| ToolbarEntry::Button(made(id, icon));
    vec![
        ToolbarEntry::Button(made("browser", Icon::BrowserLeft).toggled(true)),
        ToolbarEntry::Button(made("browser-grid", Icon::BrowserGrid).toggled(false)),
        button("import", Icon::Import),
        button("export", Icon::Export),
        button("reset", Icon::Reset),
        button("undo", Icon::Undo),
        button("redo", Icon::Redo),
        ToolbarEntry::Button(auto_adjust(
            made("auto-adjust", Icon::WandSparkles),
            &words,
            &SAMPLE_TOOLS,
        )),
        ToolbarEntry::FlexibleSpace,
        ToolbarEntry::Cursors,
        ToolbarEntry::Jobs,
        ToolbarEntry::SaveState,
        ToolbarEntry::FlexibleSpace,
        ToolbarEntry::Button(guides(made("guides", Icon::Guides), &words)),
        ToolbarEntry::Space,
        button("copy-edit", Icon::Copy),
        button("apply-edit", Icon::Apply),
        button("learn", Icon::Learn),
        ToolbarEntry::Button(made("tools-panel", Icon::ToolsPanelRight).toggled(true)),
    ]
}

/// The tools Auto adjust's list holds in the gallery, each with whether it is checked: the
/// ones the app lists, by their ids, in the pipeline's order.
const SAMPLE_TOOLS: [(&str, bool); 3] = [
    ("exposure", true),
    ("colour_balance", true),
    ("tone_equalizer", false),
];

/// `button`, Auto adjust (decision 143; `docs/gui.md`, Auto adjust), as the app draws it with
/// `tools`, each tool's id with whether it is checked, in the pipeline's order, in the
/// language of `words`: a chevron opening their list, a check item each named by its tool's
/// title, which opens while the face is disabled too; and under » a submenu, Auto adjust,
/// a line, then the same items.
pub fn auto_adjust(
    button: ToolbarButton,
    words: &crate::Translator,
    tools: &[(&'static str, bool)],
) -> ToolbarButton {
    let ids: Vec<&'static str> = tools.iter().map(|(id, _)| *id).collect();
    let checks: Vec<Entry> = (tools.iter())
        .map(|(id, on)| Item::new(*id, words.text(&format!("tool-{id}-title"))).checked(*on))
        .map(Entry::from)
        .collect();
    let face = Item::new(button.id(), button.name().to_owned());
    let mut folded = vec![Entry::from(face), Entry::Separator];
    folded.extend(checks.iter().cloned());
    let name = words.text("toolbar-auto-adjust-options");
    (button.list(name, checks, ids.clone()).list_always()).menu(folded, ids)
}

/// The guide types and flips the gallery's Guides lists, as the app's registry names them:
/// darktable's ten types in its order, then its four flips.
const GUIDE_TYPES: [&str; 10] = [
    "guides-grid",
    "guides-rules-of-thirds",
    "guides-metering",
    "guides-perspective",
    "guides-diagonal-method",
    "guides-harmonious-triangles",
    "guides-golden-sections",
    "guides-golden-spiral",
    "guides-golden-spiral-sections",
    "guides-golden-mean",
];
const GUIDE_FLIPS: [&str; 4] = [
    "guides-flip-none",
    "guides-flip-horizontally",
    "guides-flip-vertically",
    "guides-flip-both",
];

/// `button`, Guides (decision 92; `docs/gui.md`, An action's own list), as the app draws it
/// with the rules of thirds in use and no flip, in the language of `words`: a chevron
/// opening the ten types, the one in use checked, a line, then Flip ▸, its four choices drawn
/// disabled as for a type that takes none; and under » a submenu, Guides, a line, the same
/// types, a line and Flip ▸.
pub fn guides(button: ToolbarButton, words: &crate::Translator) -> ToolbarButton {
    let item = |id: &'static str, on: bool, enabled: bool| {
        let item = Item::new(id, words.text(&format!("action-{id}"))).checked(on);
        Entry::from(Item { enabled, ..item })
    };
    let types = GUIDE_TYPES
        .iter()
        .map(|id| item(id, *id == "guides-rules-of-thirds", true));
    let flips = GUIDE_FLIPS
        .iter()
        .map(|id| item(id, *id == "guides-flip-none", false));
    let flip = Submenu::new(
        "menu-guides-flip",
        words.text("menu-guides-flip"),
        flips.collect(),
    );
    let mut list: Vec<Entry> = types.collect();
    list.extend([Entry::Separator, Entry::from(flip)]);
    let face = Item::new(button.id(), button.name().to_owned()).checked(false);
    let mut folded = vec![Entry::from(face), Entry::Separator];
    folded.extend(list.iter().cloned());
    let ids: Vec<&'static str> = GUIDE_TYPES.iter().chain(&GUIDE_FLIPS).copied().collect();
    let mut all = vec!["guides"];
    all.extend(&ids);
    let name = words.text("toolbar-guides-options");
    button.list(name, list, ids).menu(folded, all)
}

/// `button`, Clipping warnings, as the app draws it with the highlight, shadow and out of
/// gamut overlays `on`: pressed while all three are, its chevron's list checking each, in
/// the language of `words`.
pub fn clipping(button: ToolbarButton, words: &crate::Translator, on: [bool; 3]) -> ToolbarButton {
    let ids = ["clipping-highlights", "clipping-shadows", "clipping-gamut"];
    let entries = (ids.iter().zip(on))
        .map(|(id, on)| {
            let item = Item::new(*id, words.text(&format!("action-{id}"))).checked(on);
            match *id {
                "clipping-gamut" => item.tip(words.text("action-clipping-gamut-tip")),
                _ => item,
            }
        })
        .map(Entry::from)
        .collect();
    let name = words.text("toolbar-clipping-options");
    let button = button.toggled(on == [true; 3]);
    button.list(name, entries, ids.to_vec())
}

/// What the app hands the Toolbar's edit state for `entries` (decision 92), in `ctx`'s
/// language, `selected` the entry selected: each entry's words, its tooltip's lines, and what
/// a release does at each gap. The gallery and the design system's tests draw it.
pub fn customising(
    ctx: &egui::Context,
    entries: &[ToolbarEntry],
    selected: Option<usize>,
) -> Customising {
    let words = crate::translator(ctx);
    let names: Vec<String> = (entries.iter())
        .map(|entry| match entry {
            ToolbarEntry::Button(button) => button.name().to_owned(),
            ToolbarEntry::Space => words.text("toolbar-space"),
            ToolbarEntry::FlexibleSpace => words.text("toolbar-flexible-space"),
            ToolbarEntry::Cursors => words.text("cursor-well"),
            ToolbarEntry::Jobs => words.text("jobs-name"),
            ToolbarEntry::SaveState => words.text("toolbar-save-state"),
        })
        .collect();
    let how = words.text("toolbar-customise-tip");
    let tips = names.iter().map(|name| format!("{name}\n{how}")).collect();
    let mut release = vec![words.text("toolbar-customise-release-start")];
    release.extend(names.iter().map(|name| {
        let mut args = Args::new();
        args.set("item", name.as_str());
        words.text_with("toolbar-customise-release", Some(&args))
    }));
    let mut args = Args::new();
    args.set("workspace", words.text("workspace-complete"));
    let done = words.text_with("toolbar-customise-done-tip", Some(&args));
    Customising::new(names, tips)
        .selected(selected)
        .marked(words.text("toolbar-customise-marked"))
        .release(release)
        .done(done, false)
}

/// Phase 2's well, Select chosen, as the app hands it to the Toolbar, drawn by `draw`.
fn sample_well<R>(draw: impl FnOnce(CursorWell<'_>) -> R) -> R {
    let select = [WellCursor::new(Icon::Select, "Select").key("Esc")];
    let picks = [WellCursor::new(Icon::PickWhiteBalance, "White balance picker").key("K")];
    let groups = [
        WellGroup::new("Select", &select, 0),
        WellGroup::new("Pick", &picks, 0),
    ];
    draw(CursorWell::new(&groups))
}

/// The Toolbar's edit state (decision 92; `docs/gui.md`, The customise mode), the default
/// list as the customise mode draws it, the time pinned: labels on, Undo selected, still;
/// labels off, mid-wiggle; and the empty Toolbar, the bare bar with Done. At the page's width
/// the line scrolls, its fold marks on what the Toolbar at rest would put under ».
pub(super) fn toolbar_customising(ui: &mut Ui, t: &Theme) {
    let ctx = ui.ctx().clone();
    let rows: [(bool, Option<usize>, f64, bool); 3] = [
        (true, Some(5), 1.0, false),
        (false, None, 0.04, false),
        (true, None, 1.0, true),
    ];
    for (at, (labels, selected, since, empty)) in rows.into_iter().enumerate() {
        ui.add_space(t.spacing.s);
        let entries = if empty {
            Vec::new()
        } else {
            toolbar_entries(&ctx, &[])
        };
        let edit = customising(&ctx, &entries, selected).since(since, false);
        ui.push_id(("customising", at), |ui| {
            let bar = Toolbar::new()
                .entries(entries)
                .labels(labels)
                .saved(SaveState::Saved)
                .jobs(Jobs::new(&[]))
                .title_bar(true)
                .customising(edit);
            sample_well(|well| bar.cursors(well).show(ui));
        });
    }
}

/// The shell's parts, with sample state: the Toolbar, the viewer bar, the caption and
/// the Browser.
#[expect(
    clippy::too_many_lines,
    reason = "one gallery demo, a sample of each state"
)]
pub(super) fn shell(ui: &mut Ui, t: &Theme, demo: &mut Demo) {
    let ctx = ui.ctx().clone();
    let disabled = ["redo", "apply-edit"];
    // Undo says what it would undo, its label its word alone.
    let word = crate::translator(&ctx).attribute("action-undo", "toolbar");
    let undo = ToolbarButton::new("undo", Icon::Undo, "Undo Exposure: Brightness +8");
    let undo = undo.label(word.unwrap_or_default());
    let entries = toolbar_entries(&ctx, &disabled)
        .into_iter()
        .map(|entry| match entry {
            ToolbarEntry::Button(button) if button.id() == "undo" => {
                ToolbarEntry::Button(undo.clone().folds_last(true))
            }
            entry => entry,
        });
    let jobs = sample_jobs();
    if let Some(action) = Toolbar::new()
        .entries(entries.collect())
        .labels(true)
        .saved(SaveState::Saved)
        .jobs(Jobs::new(&jobs).file_manager(FileManager::Finder))
        .shortcut(ToolbarAction::Button("export"), "Ctrl+E")
        .shortcut(ToolbarAction::Button("undo"), "Ctrl+Z")
        .show(ui)
    {
        demo.last = format!("Toolbar: {action:?}");
    }
    // As the title bar on Windows and Linux, with the menu button at its start and the
    // window's caption buttons at its end: the window as it is, the button the app's icon,
    // its menu open at first with View expanded where the snapshots photograph it, then
    // maximised, the button ☰ and labels off; the caption buttons in Windows' style, then
    // the same two in Linux's. Without Saved, as with no photo open.
    let menu = Toolbar::menu_popup();
    let rows = [
        (CaptionStyle::Windows, false),
        (CaptionStyle::Windows, true),
        (CaptionStyle::Linux, false),
        (CaptionStyle::Linux, true),
    ];
    for (caption, maximised) in rows {
        // The first row's menu, open at first.
        let opens = caption == CaptionStyle::Windows && !maximised;
        ui.add_space(t.spacing.s);
        let style = if maximised {
            MenuButtonStyle::Menu
        } else {
            MenuButtonStyle::Icon
        };
        let action = Toolbar::new()
            .entries(toolbar_entries(&ctx, &disabled))
            .menu_button(true)
            .menu_button_style(style)
            .labels(!maximised)
            .title_bar(true)
            .caption_buttons(Some(caption))
            .maximised(maximised)
            .shortcut(ToolbarAction::Menu, "F10")
            .show(ui);
        let anchor = Toolbar::menu_anchor(&ctx);
        let first = opens && demo.shell.open_menu;
        if let Some(anchor) = anchor.filter(|_| first || action == Some(ToolbarAction::Menu)) {
            let mut request = sample_menu(anchor);
            if first {
                request = request.expanded("view");
                demo.shell.open_menu = false;
            }
            popup::open(&ctx, menu, request);
        } else if let Some(action) = action {
            demo.last = format!("Toolbar: {action:?}");
        }
        if opens {
            // Room for the menu, so it covers nothing else.
            ui.allocate_space(vec2(ui.available_width(), 210.0));
        }
    }
    popup::show(&ctx);
    match popup::answer(&ctx, menu) {
        Some(Answer::Chosen(id)) => demo.last = format!("Menu: {id}"),
        Some(Answer::Dismissed) => demo.last = "Menu: dismissed".to_owned(),
        Some(Answer::Typed(text)) => demo.last = format!("Menu: typed {text}"),
        Some(Answer::Live(_) | Answer::Set(_) | Answer::Cancelled) | None => {}
    }
    ui.add_space(t.spacing.s);
    let image = crate::tr(&ctx, "layer-image");
    if let Some(action) = ViewerBar::new(&image, demo.shell.zoom)
        .toggles(
            Toggle::new(false, true),
            Toggle::new(demo.shell.proof, true),
        )
        .overlays(overlays_button(
            &crate::translator(&ctx),
            demo.shell.overlays,
            true,
        ))
        .layers(true)
        .values(Some([142, 128, 113]))
        .zoom_enabled(true)
        .shortcut(ViewerBarAction::Zoom(Zoom::Fit), "Ctrl+0")
        .shortcut(ViewerBarAction::Zoom(Zoom::Percent(100.0)), "Z")
        .shortcut(ViewerBarAction::ZoomIn, "Ctrl+=")
        .shortcut(ViewerBarAction::ZoomOut, "Ctrl+−")
        .show(ui)
    {
        match action {
            ViewerBarAction::ProofMargin => demo.shell.proof = !demo.shell.proof,
            ViewerBarAction::Zoom(zoom) => demo.shell.zoom = zoom,
            ViewerBarAction::Overlays => {
                // Hides what shows, else brings Guides back.
                let any = demo.shell.overlays.contains(&true);
                demo.shell.overlays = [!any, false, false, false];
            }
            ViewerBarAction::OverlaysItem(id) => {
                let [guides, highlights, shadows, gamut] = &mut demo.shell.overlays;
                match id {
                    "guides" => *guides = !*guides,
                    "clipping" => {
                        let all = !(*highlights && *shadows && *gamut);
                        (*highlights, *shadows, *gamut) = (all, all, all);
                    }
                    "clipping-highlights" => *highlights = !*highlights,
                    "clipping-shadows" => *shadows = !*shadows,
                    "clipping-gamut" => *gamut = !*gamut,
                    _ => demo.last = format!("Overlays: {id}"),
                }
            }
            other => demo.last = format!("Viewer bar: {other:?}"),
        }
    }
    // The photo frame in its slot: a 3:2 photo fitted under the margin, or under Proof
    // margin's with its white border, and its caption under it.
    let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    ui.painter().rect_filled(slot, 0.0, t.colors.photo_surround);
    let margin = if demo.shell.proof {
        Margin::Proof(0.1)
    } else {
        Margin::Points(10.0)
    };
    let frame = PhotoFrame::new(slot, margin);
    let room = frame.bounds();
    let width = room.x.min(room.y * 1.5);
    let placed = frame.place(vec2(width, width / 1.5), ui.pixels_per_point());
    ui.painter().rect_filled(placed.photo, 0.0, t.colors.sunken);
    let exposure = ["1/250 s", "f/8", "35 mm", "ISO 100"].map(str::to_owned);
    // Its centre: three stars and two labels, which a click reports.
    let rating = CellRating {
        stars: 3,
        rejected: false,
        labels: ColourLabels::of([ColourLabel::Red, ColourLabel::Blue]),
    };
    let caption = PhotoCaption::new("IMG_2041.ARW")
        .view_only(true)
        .exposure(&exposure)
        .rating(Some(rating))
        .show(ui, placed.caption);
    if let Some(action) = caption.action {
        demo.last = format!("Caption: {action:?}");
    }
    // In Touch mode, Select mode on: the batch bar along the Viewer's bottom, for the
    // Browser's selection, with the items a thumbnail's menu offers for several photos.
    if demo.shell.select_mode && mode(&ctx) == Mode::Touch {
        let item = |id: &str, text: &str| Entry::Item(Item::new(id, text));
        let stars = (0..=5).map(|n| item(&format!("rating-{n}"), &"★".repeat(n)));
        let labels = ["Red", "Yellow", "Green", "Blue", "Purple"]
            .map(|label| item(&format!("label-{}", label.to_lowercase()), label));
        let selected = demo.shell.selected.len();
        let entries = [
            Submenu::new("rating", "Rating", stars.collect()).into(),
            Submenu::new("colour-label", "Colour Label", labels.to_vec()).into(),
            Entry::Separator,
            item("export", &format!("Export {selected} Photos…")),
        ];
        let output = BatchBar::new(selected, &entries).show(ui);
        if let Some(id) = output.chosen {
            demo.last = format!("Batch bar: {id}");
        }
        if output.done {
            demo.shell.select_mode = false;
        }
    }
    let names: Vec<String> = (0..40)
        .map(|i| format!("IMG_{:04}.ARW", 2036 + i))
        .collect();
    let thumb = |i: usize| Thumb {
        name: &names[i],
        edited: [0, 2, 3, 5, 9].contains(&i),
        status: match i {
            4 => Some(CellStatus::ViewOnly),
            7 => Some(CellStatus::Unreadable("not an Apertrust edit")),
            _ => None,
        },
        selected: demo.shell.selected.contains(&i),
        picture: None,
        no_preview: false,
        rating: None,
    };
    let panel = Browser::new(names.len(), demo.shell.active, thumb)
        .select_mode(demo.shell.select_mode)
        .show(ui);
    if let Some(on) = panel.select_mode {
        demo.shell.select_mode = on;
    }
    if let Some(action) = panel.action {
        match action {
            BrowserAction::Open(i) => {
                demo.shell.active = Some(i);
                demo.shell.selected = vec![i];
            }
            // As the session's selection: the active photo closes unless it is the one.
            BrowserAction::Select(i) => {
                demo.shell.active = demo.shell.active.filter(|&active| active == i);
                demo.shell.selected = vec![i];
            }
            BrowserAction::ToggleSelected(i) => {
                if let Some(k) = demo.shell.selected.iter().position(|&s| s == i) {
                    demo.shell.selected.remove(k);
                } else {
                    demo.shell.selected.push(i);
                }
            }
            BrowserAction::SelectRange(i) => {
                let from = demo.shell.active.unwrap_or(i);
                demo.shell.selected = (from.min(i)..=from.max(i)).collect();
            }
            BrowserAction::ClearSelection => {
                demo.shell.active = None;
                demo.shell.selected.clear();
            }
            BrowserAction::Slide { from, to } => {
                for i in from.min(to)..=from.max(to) {
                    if !demo.shell.selected.contains(&i) {
                        demo.shell.selected.push(i);
                    }
                }
            }
        }
    }
}

/// The viewer bar's Overlays button (decision 133) as the app draws it, in the language of
/// `words`: `on` says which of Guides and the highlight, shadow and out of gamut clipping
/// warnings show, `enabled` whether a photo is live. Its list holds Guides, checked while
/// on, its type (Rules of thirds in use) and its flip (None) under it, indented, a line,
/// then Clipping warnings, checked while all three show, with Highlights, Shadows and Out
/// of gamut under it.
pub fn overlays_button(words: &crate::Translator, on: [bool; 4], enabled: bool) -> Overlays {
    const TYPES: [&str; 10] = [
        "guides-grid",
        "guides-rules-of-thirds",
        "guides-metering",
        "guides-perspective",
        "guides-diagonal-method",
        "guides-harmonious-triangles",
        "guides-golden-sections",
        "guides-golden-spiral",
        "guides-golden-spiral-sections",
        "guides-golden-mean",
    ];
    const FLIPS: [&str; 4] = [
        "guides-flip-none",
        "guides-flip-horizontally",
        "guides-flip-vertically",
        "guides-flip-both",
    ];
    let [guides, highlights, shadows, gamut] = on;
    let word = |id: &str| words.text(&format!("action-{id}"));
    let radio = |ids: &[&str], chosen: &str| -> Vec<Entry> {
        let item = |id: &&str| Item::new(*id, word(id)).radio(*id == chosen);
        ids.iter().map(|id| item(id).into()).collect()
    };
    let named = |message: &str, variable: &str, chosen: &str| {
        let mut args = Args::new();
        args.set(variable, word(chosen));
        words.text_with(message, Some(&args))
    };
    let entries = vec![
        Item::new("guides", word("guides"))
            .shortcut("G")
            .checked(guides)
            .into(),
        Submenu::new(
            "overlays-type",
            named("overlays-type", "type", "guides-rules-of-thirds"),
            radio(&TYPES, "guides-rules-of-thirds"),
        )
        .indented(1)
        .into(),
        Submenu::new(
            "overlays-flip",
            named("overlays-flip", "flip", "guides-flip-none"),
            radio(&FLIPS, "guides-flip-none"),
        )
        .indented(1)
        .into(),
        Entry::Separator,
        Item::new("clipping", word("clipping"))
            .shortcut("J")
            .checked(highlights && shadows && gamut)
            .into(),
        Item::new("clipping-highlights", word("clipping-highlights"))
            .checked(highlights)
            .indented(1)
            .into(),
        Item::new("clipping-shadows", word("clipping-shadows"))
            .checked(shadows)
            .indented(1)
            .into(),
        Item::new("clipping-gamut", word("clipping-gamut"))
            .checked(gamut)
            .tip(words.text("action-clipping-gamut-tip"))
            .indented(1)
            .into(),
    ];
    let ids = (TYPES.iter().chain(&FLIPS))
        .copied()
        .chain([
            "guides",
            "clipping",
            "clipping-highlights",
            "clipping-shadows",
            "clipping-gamut",
        ])
        .collect();
    Overlays::new(on.contains(&true), enabled).list(entries, ids)
}

/// The shell's sample state: whether the menu button's menu is to open by itself
/// ([`Gallery::with_menu_open`](super::Gallery::with_menu_open)), the viewer bar's toggles
/// and scale, the Browser and its Select mode, and the cursors' well.
#[derive(Clone, Debug)]
pub(super) struct ShellDemo {
    pub(super) open_menu: bool,
    proof: bool,
    /// Whether Guides and the highlight, shadow and out of gamut clipping warnings show.
    overlays: [bool; 4],
    zoom: Zoom,
    active: Option<usize>,
    selected: Vec<usize>,
    /// Select mode, on at first so Touch mode's photographs show the batch bar; its toggle
    /// and the batch bar are drawn in Touch mode alone.
    select_mode: bool,
    /// The cursors' well's state, as the app keeps it.
    pub(super) cursors: CursorsDemo,
}

impl Default for ShellDemo {
    fn default() -> Self {
        ShellDemo {
            open_menu: false,
            proof: false,
            overlays: [true, false, false, false],
            zoom: Zoom::Percent(400.0),
            active: Some(5),
            selected: vec![5, 6],
            select_mode: true,
            cursors: CursorsDemo::default(),
        }
    }
}
