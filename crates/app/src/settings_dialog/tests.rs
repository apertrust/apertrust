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

use apertrust_ui::Translator;
use apertrust_ui::testing::harness;
use eframe::egui::accesskit::Toggled;
use eframe::egui::{Event, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::dialog_host;

/// Each page has an icon of its own.
#[test]
fn each_page_has_its_own_icon() {
    let distinct: std::collections::BTreeSet<&str> = Page::ALL
        .into_iter()
        .map(|page| page_icon(page).name())
        .collect();
    assert_eq!(distinct.len(), Page::ALL.len());
}

/// Settings takes a Storage view other than the one it shows and says it changed; the
/// same view again it leaves, saying nothing changed, and another dialog takes none.
#[test]
fn settings_takes_a_changed_storage_view_and_says_so() {
    let view = crate::testing::storage::sample();
    let (keeper, _) = Keeper::nowhere();
    let handed = || Handed::Storage(view.clone());
    let mut settings = Settings::new(&keeper, false);
    assert!(settings.hand(handed()));
    assert_eq!(settings.storage(), &view);
    assert!(!settings.hand(handed()), "the same view again");
    let mut other: Box<dyn Dialog> = Box::new(crate::jobs::Window::new(Vec::new()));
    assert!(!other.hand(handed()));
}

/// The dialog as the host draws it in its window, and what each frame asked: every
/// change, and those of each frame that asked any.
struct Bench {
    content: Settings,
    changes: Vec<Change>,
    frames: Vec<Vec<Change>>,
    /// How many times Restart now was pressed.
    restarts: usize,
    /// How many frames asked the host to close the dialog.
    closes: usize,
    /// Every change asked for by the frame that first asked to close, that one's included:
    /// what the app takes before the window goes.
    closed_with: Option<Vec<Change>>,
    /// What lets the dialog's listings answer, which [`listed`] gives.
    permits: Option<hardware::Permits>,
    /// The size the last frame took, which the host gives the window.
    size: egui::Vec2,
}

/// The dialog over `keeper`'s settings, without Close as on the Mac, in `which` theme;
/// the language's row reads British English, whatever the system's.
fn dialog_of(keeper: &Keeper, which: Builtin) -> Harness<'static, Bench> {
    dialog_in(keeper, which, Locale::EnGb)
}

/// The dialog as [`dialog_of`] draws it, in `locale`.
fn dialog_in(keeper: &Keeper, which: Builtin, locale: Locale) -> Harness<'static, Bench> {
    dialog_on(keeper, which, locale, OperatingSystem::Mac)
}

/// The dialog as [`dialog_in`] draws it, on `os`, with Close but on the Mac, as the app
/// opens it, its graphics cards those of a computer like the test laptop
/// (`testing::hardware::running`).
fn dialog_on(
    keeper: &Keeper,
    which: Builtin,
    locale: Locale,
    os: OperatingSystem,
) -> Harness<'static, Bench> {
    let running = crate::testing::hardware::running(os);
    dialog_with(keeper, which, locale, os, running)
}

/// The dialog as [`dialog_on`] draws it, handed `running`, its lister's listings held
/// until [`listed`] lets them answer.
fn dialog_with(
    keeper: &Keeper,
    which: Builtin,
    locale: Locale,
    os: OperatingSystem,
    mut running: hardware::Running,
) -> Harness<'static, Bench> {
    let held = running.lister.take().map(hardware::Lister::held);
    let (lister, permits) = held.unzip();
    running.lister = lister;
    let mut content = Settings::new(keeper, os != OperatingSystem::Mac).with_hardware(running);
    for row in content.rows.iter_mut().filter(|row| row.id == "locale") {
        row.default = Some("en-GB".into());
        if !row.overridden {
            row.value = Some("en-GB".into());
        }
    }
    let mut harness = harness()
        .with_size(vec2(WIDTH, TALLEST) + vec2(16.0, 104.0))
        .with_os(os)
        // Each event is a frame of its own: a 60th of a second apart, two clicks are one
        // double-click.
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, bench: &mut Bench| {
                let drawn = dialog_host::draw(ui, &mut bench.content);
                bench.closes += usize::from(drawn.close);
                bench.size = drawn.size;
                let mut frame = Vec::new();
                for output in drawn.outputs {
                    match output {
                        Output::Settings(change) => frame.push(change),
                        Output::Restart => bench.restarts += 1,
                        _ => {}
                    }
                }
                bench.changes.extend(frame.iter().cloned());
                if !frame.is_empty() {
                    bench.frames.push(frame);
                }
                if drawn.close && bench.closed_with.is_none() {
                    bench.closed_with = Some(bench.changes.clone());
                }
            },
            Bench {
                content,
                changes: Vec::new(),
                frames: Vec::new(),
                restarts: 0,
                closes: 0,
                closed_with: None,
                permits,
                size: vec2(0.0, 0.0),
            },
        );
    harness.run();
    harness
}

/// The app's changes handed to the dialog, as the start notice's Keep's, change the rows
/// they name, but for one `--conf` sets, which keeps its value, as the store does.
#[test]
fn the_apps_changes_leave_a_row_set_by_conf() {
    use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};
    let conf = ["engine.adapter=missing".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut dialog = Settings::new(&keeper, false);
    let running = crate::testing::hardware::running(OperatingSystem::Windows);
    dialog.set_hardware(running.clone(), &[]);
    let value = |dialog: &Settings, id: &str| {
        let row = dialog.rows.iter().find(|row| row.id == id).expect("a row");
        row.value.clone()
    };
    let missing = Some(Value::String("missing".into()));
    assert_eq!(value(&dialog, ENGINE_ADAPTER.id), missing);
    let keep = [
        Change::Reset(ENGINE_ADAPTER.id),
        Change::Set(ENGINE_BACKEND.id, Value::String("dx12".into())),
    ];
    assert!(dialog.set_hardware(running, &keep));
    assert_eq!(value(&dialog, ENGINE_ADAPTER.id), missing);
    let dx12 = Some(Value::String("dx12".into()));
    assert_eq!(value(&dialog, ENGINE_BACKEND.id), dx12);
}

/// Shows Processing, its graphics cards listed, and forgets the page's change.
fn processing(harness: &mut Harness<'_, Bench>) {
    harness
        .get_by_role_and_label(Role::Tab, "Processing")
        .click();
    harness.run();
    listed(harness);
    harness.state_mut().changes.clear();
    harness.state_mut().frames.clear();
}

/// Lets the listings under way answer, and the dialog take them.
fn listed(harness: &mut Harness<'_, Bench>) {
    let bench = harness.state();
    for api in bench.content.hardware.under_way() {
        if let Some(permits) = &bench.permits {
            permits.give(api);
        }
    }
    bench.content.hardware.wait();
    harness.run();
}

/// The keeper's settings with `id` set to `value`.
fn keeper_with(id: &str, value: &str) -> Keeper {
    let (mut keeper, settings) = Keeper::nowhere();
    keeper.apply(&settings, id, Some(&value.into()));
    keeper
}

fn dialog() -> Harness<'static, Bench> {
    dialog_of(&Keeper::nowhere().0, Builtin::Dark)
}

/// The keeper's settings with the 3 stars' and the purple label's notes given.
/// The labels of `page`'s own section of the one list, among `words`: those drawn from its
/// heading to the next page's.
fn section_of(harness: &Harness<'_, Bench>, page: Page, words: &[&str]) -> Vec<String> {
    let name =
        |page: Page| Translator::new(Locale::EnGb).text(&format!("settings-page-{}", page.id()));
    let top = |page: Page| {
        let name = name(page);
        let heading = harness.query_by_role_and_label(Role::Heading, &name);
        heading.map(|node| node.rect().top())
    };
    let start = top(page).expect("the page's heading");
    let end = (Page::ALL.iter())
        .filter_map(|other| top(*other))
        .filter(|at| *at > start)
        .fold(f32::INFINITY, f32::min);
    (harness.get_all_by_role(Role::Label))
        .filter(|node| (start..end).contains(&node.rect().top()))
        .filter_map(|node| node.accesskit_node().value())
        .filter(|label| words.contains(&label.as_str()))
        .collect()
}

fn noted() -> Keeper {
    let (mut keeper, settings) = Keeper::nowhere();
    let three = "Print candidates".into();
    let settings = keeper.apply(&settings, "ratings.note.stars_3", Some(&three));
    keeper.apply(
        &settings,
        "labels.note.purple",
        Some(&"Sent to client".into()),
    );
    keeper
}

/// Photos' Ratings and labels, after Thumbnails: a text row for the reject, each rating
/// and each colour label, in that order, each with its help naming it and Add a note in
/// its field while empty; a note typed is set at once, and one given shows in its field.
#[test]
fn the_photos_page_takes_a_note_for_each_rating_and_label() {
    let mut harness = dialog_of(&noted(), Builtin::Dark);
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    let titles = section_of(
        &harness,
        Page::Photos,
        &["Thumbnails", "Ratings and labels"],
    );
    assert_eq!(titles, ["Thumbnails", "Ratings and labels"]);
    let rows: Vec<String> = (harness.get_all_by_role(Role::TextInput))
        .filter_map(|node| node.accesskit_node().label())
        .filter(|name| name != "Find a setting")
        .collect();
    let labels = [
        "Reject", "1 star", "2 stars", "3 stars", "4 stars", "5 stars", "Red", "Yellow", "Green",
        "Blue", "Purple",
    ];
    let rows: Vec<String> = rows
        .into_iter()
        .filter(|r| labels.contains(&r.as_str()))
        .collect();
    assert_eq!(rows, labels);
    let words = translator(&harness.ctx);
    for (id, what) in [
        ("ratings-note-reject", "Reject"),
        ("ratings-note-stars-3", "3 stars"),
        ("labels-note-red", "Red"),
    ] {
        let help = format!(
            "A note of your own for {what}, shown in tooltips and menus. It is never \
             written to your photos."
        );
        assert_eq!(words.text(&format!("setting-{id}-help")), help);
    }
    // Add a note in each empty field: all but the two given.
    let hints = (harness.output().shapes.iter())
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Add a note")
        })
        .count();
    assert_eq!(hints, 9);
    let three = harness.get_by_role_and_label(Role::TextInput, "3 stars");
    let shown = three.accesskit_node().value();
    assert_eq!(shown.as_deref(), Some("Print candidates"));
    harness.state_mut().changes.clear();
    let field = harness.get_by_role_and_label(Role::TextInput, "1 star");
    field.click();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "1 star")
        .type_text("Maybe");
    harness.run();
    let set = Change::Set("ratings.note.stars_1", "Maybe".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
}

/// Import's Folders group: Default folder and Subfolder, each a pattern field with its
/// help as its label's tooltip, then the Cards and Window groups, and none of the rows
/// that come later; a pattern typed is set at once.
#[test]
fn the_import_page_shows_default_folder_and_subfolder_under_folders() {
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Import").click();
    harness.run();
    assert_eq!(harness.state().content.page, Page::Import);
    let words = [
        "Folders",
        "Default folder",
        "Subfolder",
        "Naming",
        "File name pattern",
        "Keep original file name",
        "Cards",
        "When a card is connected",
        "Window",
        "Open Import",
    ];
    let labels = section_of(&harness, Page::Import, &words);
    let shown = [
        "Folders",
        "Default folder",
        "Subfolder",
        "Cards",
        "When a card is connected",
        "Window",
        "Open Import",
    ];
    assert_eq!(labels, shown);
    let fields: Vec<(String, String)> = (harness.get_all_by_role(Role::TextInput))
        .filter_map(|node| {
            let node = node.accesskit_node();
            Some((node.label()?, node.value().unwrap_or_default()))
        })
        .filter(|(name, _)| ["Default folder", "Subfolder"].contains(&name.as_str()))
        .collect();
    let defaults = [
        ("Default folder", "$(FOLDER.PICTURES)/Apertrust"),
        ("Subfolder", ""),
    ];
    assert_eq!(fields, defaults.map(|(n, v)| (n.to_owned(), v.to_owned())));
    for (label, help) in [
        (
            "Default folder",
            "Where an import goes when no folder is open; its folders are also searched \
             for photos imported before.",
        ),
        (
            "Subfolder",
            "Names the folder each import creates inside its Folder, with variables such as \
             the date; empty puts the photos straight in.",
        ),
    ] {
        // The tooltip shows once the pointer has rested on the label.
        harness.get_by_role_and_label(Role::Label, label).hover();
        harness.run_steps(30);
        harness.get_by_label(help);
    }
    harness.state_mut().changes.clear();
    harness
        .get_by_role_and_label(Role::TextInput, "Subfolder")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Subfolder")
        .type_text("Day");
    harness.run();
    let set = Change::Set("import.subfolder", "Day".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
}

/// Import's Cards group: When a card is connected, a combo box at Mark Import, its
/// options Do nothing, Mark Import and Open Import, its help saying what each does as
/// its label's tooltip; each choice is set at once.
#[test]
fn the_import_page_shows_when_a_card_is_connected_under_cards() {
    const ROW: &str = "When a card is connected";
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Import").click();
    harness.run();
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    let value = combo.accesskit_node().value();
    assert_eq!(value.as_deref(), Some("Mark Import"));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "Do nothing: nothing shows a card coming in. Mark Import: puts a dot on Import… while a \
         card with photos not yet imported is in. Open Import: opens Import by itself for such \
         a card.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    // Open Import is also the Window group's row, so the options are found as items.
    for option in ["Do nothing", "Mark Import", "Open Import"] {
        harness.get_by_role_and_label(Role::MenuItemCheckBox, option);
    }
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Open Import")).click();
    harness.run();
    let set = Change::Set("import.card_connected", "open".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
    choose(&mut harness, ROW, "Do nothing");
    let set = Change::Set("import.card_connected", "nothing".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
    choose(&mut harness, ROW, "Mark Import");
    let set = Change::Set("import.card_connected", "mark".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
}

/// Import's Window group: Open Import, a combo box at In a separate window, its options
/// In a separate window and Inside the main window, its help saying what each does as
/// its label's tooltip; each choice is set at once.
#[test]
fn the_import_page_shows_open_import_under_window() {
    const ROW: &str = "Open Import";
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Import").click();
    harness.run();
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    let value = combo.accesskit_node().value();
    assert_eq!(value.as_deref(), Some("In a separate window"));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "Whether Import opens in a window of its own, which can move to another monitor, \
         or fills the main window.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    let item = |name| harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
    item("In a separate window");
    item("Inside the main window").click();
    harness.run();
    let set = Change::Set("import.window", "inside".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
    choose(&mut harness, ROW, "In a separate window");
    let set = Change::Set("import.window", "separate".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
}

fn press(harness: &mut Harness<'_, Bench>, pos: egui::Pos2, button: PointerButton) {
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
}

/// Two clicks at `pos`, after a pause that keeps them from an earlier click.
fn double_click(harness: &mut Harness<'_, Bench>, pos: egui::Pos2) {
    harness.run_steps(30);
    harness.hover_at(pos);
    press(harness, pos, PointerButton::Primary);
    press(harness, pos, PointerButton::Primary);
    harness.run();
}

fn right_click(harness: &mut Harness<'_, Bench>, pos: egui::Pos2) {
    harness.run_steps(30);
    harness.hover_at(pos);
    press(harness, pos, PointerButton::Secondary);
    harness.run();
}

/// Whether the row labelled `label` says it is off its default.
fn dotted(harness: &Harness<'_, Bench>, label: &str) -> bool {
    let node = harness.get_by_role_and_label(Role::Label, label);
    node.accesskit_node().description().as_deref() == Some("Changed from its default")
}

/// `harness` resized to what the dialog takes, as its window is, for a snapshot.
fn fitted<'a, 'h>(harness: &'a mut Harness<'h, Bench>) -> &'a mut Harness<'h, Bench> {
    harness.fit_contents();
    harness
}

#[test]
fn every_page_is_listed_and_those_with_nothing_yet_are_dimmed() {
    let mut harness = dialog();
    let pages: Vec<(String, bool, bool)> = harness
        .get_all_by_role(Role::Tab)
        .map(|node| {
            let node = node.accesskit_node();
            let name = node.label().unwrap_or_default();
            let shown = node.toggled() == Some(Toggled::True);
            (name, node.is_disabled(), shown)
        })
        .collect();
    let expected = [
        ("General", false, true),
        ("Import", false, false),
        ("Photos", false, false),
        ("Editing", false, false),
        ("Processing", false, false),
        ("Storage", false, false),
        ("Shortcuts", true, false),
        ("Presets", true, false),
        ("AI", true, false),
    ]
    .map(|(name, dimmed, shown)| (name.to_owned(), dimmed, shown));
    assert_eq!(pages, expected);
    // A dimmed page says it comes later, and cannot be chosen.
    harness.get_by_label("Shortcuts").hover();
    harness.run();
    harness.get_by_label("Coming in a later version");
    harness.get_by_label("Shortcuts").click();
    harness.run();
    assert_eq!(harness.state().content.page, Page::General);
    assert!(harness.state().changes.is_empty());
}

/// General's rows in the schema's order, under their groups, and a chosen page kept.
#[test]
fn a_page_shows_its_groups_and_rows_and_the_page_chosen_is_kept() {
    let mut harness = dialog();
    let general = [
        "Interface",
        "Theme",
        "Language",
        "Interface size",
        // The row after the group's title: Standard or Touch (decision 94).
        "Interface",
        "Confirmations",
        "Ask before overwriting an exported file",
    ];
    let names: Vec<String> = harness
        .get_all_by_role(Role::Label)
        .filter_map(|node| node.accesskit_node().value())
        .filter(|name| general.contains(&name.as_str()))
        .collect();
    assert_eq!(names, general);
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set("settings_window.page", "photos".into())]
    );
    harness.get_by_role_and_label(Role::RadioGroup, "Shape");
    // → moves to the next page that holds rows: Editing.
    harness.get_by_role_and_label(Role::Tab, "Photos").focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().content.page, Page::Editing);
    harness.get_by_role_and_label(Role::Switch, "Show tab names");
    // Open one processing tool at a time, off as darktable's single module is not.
    let single = harness.get_by_role_and_label(Role::Switch, "Open one processing tool at a time");
    assert_eq!(single.accesskit_node().toggled(), Some(Toggled::False));
    // And the dialog opens on the page kept, or General where it holds nothing.
    let (mut keeper, settings) = Keeper::nowhere();
    keeper.apply(
        &settings,
        "settings_window.page",
        Some(&"processing".into()),
    );
    assert_eq!(Settings::new(&keeper, false).page, Page::Processing);
    keeper.apply(&settings, "settings_window.page", Some(&"ai".into()));
    assert_eq!(Settings::new(&keeper, false).page, Page::General);
}

/// Shape is a segmented choice of Fit in square, chosen at first, and Fill square, which a
/// click chooses.
#[test]
fn the_shape_row_offers_fit_in_square_and_fill_square() {
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    harness.get_by_role_and_label(Role::RadioGroup, "Shape");
    let chosen = |harness: &Harness<'_, Bench>, option| {
        let option = harness.get_by_role_and_label(Role::RadioButton, option);
        option.accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(chosen(&harness, "Fit in square"));
    assert!(!chosen(&harness, "Fill square"));
    harness
        .get_by_role_and_label(Role::RadioButton, "Fill square")
        .click();
    harness.run();
    let set = Change::Set("browser.thumbnail_shape", "fill_square".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
    assert!(chosen(&harness, "Fill square"));
}

/// The section chosen stays where it is as the sections above it grow, as the graphics
/// card listing comes in, until the person scrolls.
#[test]
fn the_chosen_section_stays_in_place_as_the_content_above_it_loads() {
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Storage").click();
    harness.run_steps(6);
    let top = |harness: &Harness<'_, Bench>| rect_of(harness, Role::Heading, "Storage").top();
    let before = top(&harness);
    // The content above takes more room as it comes in: Storage is at the same place after.
    let mut moved = false;
    for _ in 0..40 {
        harness.run_steps(1);
        moved |= (top(&harness) - before).abs() > 1.0;
    }
    assert!(moved, "the content above grew, moving the section");
    assert!((top(&harness) - before).abs() < 1.0, "the section is back");
    assert_eq!(harness.state().content.page, Page::Storage);
}

/// Ctrl+Tab chooses the only page that has a match, though it is the page chosen already,
/// lighting its tab; and a click on the tab lit scrolls the list back to its section.
#[test]
fn a_tab_or_ctrl_tab_chooses_the_page_already_chosen() {
    let mut harness = dialog();
    let selected = |harness: &Harness<'_, Bench>| {
        let tab = harness.get_by_role_and_label(Role::Tab, "General");
        tab.accesskit_node().toggled() == Some(Toggled::True)
    };
    harness.state_mut().content.query = "keep a log".to_owned();
    harness.run_steps(3);
    assert!(!selected(&harness));
    harness.key_press_modifiers(Modifiers::CTRL, Key::Tab);
    harness.run_steps(3);
    assert!(selected(&harness), "General is the only page with a match");
    // Scrolled within General, a click on its tab goes back to the section's start.
    harness.state_mut().content.query.clear();
    harness.run_steps(3);
    let top = |harness: &Harness<'_, Bench>| rect_of(harness, Role::Heading, "General").top();
    let start = top(&harness);
    harness.hover_at(pos2(450.0, 400.0));
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -80.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(30);
    assert!(top(&harness) < start - 20.0, "scrolled");
    assert_eq!(harness.state().content.page, Page::General);
    harness.get_by_role_and_label(Role::Tab, "General").click();
    harness.run_steps(6);
    assert!((top(&harness) - start).abs() < 1.0, "back at the start");
}

/// The arrows on the toolbar pass the pages with no match by, as a click on one does
/// nothing: from the page chosen, dimmed itself, → reaches the next page that has one.
#[test]
fn the_arrows_pass_the_pages_with_no_match_by() {
    let mut harness = dialog();
    harness.state_mut().content.query = "cache".to_owned();
    harness.run_steps(3);
    assert_eq!(harness.state().content.page, Page::General);
    harness.get_by_role_and_label(Role::Tab, "General").focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run_steps(3);
    let page = harness.state().content.page;
    let words = translator(&harness.ctx);
    let found = harness
        .state()
        .content
        .finds(page, &words, harness.ctx.os());
    assert!(found, "{page:?} has a match");
    assert_ne!(page, Page::General);
    assert_ne!(page, Page::Import, "Import has none");
}

/// A page the list is scrolled to, not chosen by its tab, is kept as the tab's is, so
/// that the window opens on it again.
#[test]
fn the_page_scrolled_to_is_kept_as_the_chosen_one_is() {
    let mut harness = dialog();
    harness.state_mut().changes.clear();
    harness
        .get_by_role_and_label(Role::RadioGroup, "Shape")
        .scroll_to_me();
    harness.run_steps(30);
    let page = harness.state().content.page;
    assert_ne!(page, Page::General);
    let kept = Change::Set("settings_window.page", page.id().into());
    assert_eq!(harness.state().changes, [kept]);
}

/// The Photos page's old id, `library`, which earlier builds kept, is a value this build
/// cannot read: the dialog opens on General, and the value stays in the file until a
/// page is chosen.
#[test]
fn a_page_kept_as_library_opens_general_and_stays_kept() {
    let folder = crate::testing::settings::Folder::new("library-page");
    let text = "version = 1\n\n[settings_window]\npage = \"library\"\n";
    std::fs::write(folder.settings(), text).expect("written");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    assert_eq!(Settings::new(&keeper, false).page, Page::General);
    // Another setting written leaves it as it was.
    keeper.apply(
        &settings,
        "browser.thumbnail_shape",
        Some(&"fill_square".into()),
    );
    keeper.flush();
    assert!(
        folder.text().contains("page = \"library\""),
        "{}",
        folder.text()
    );
    assert!(
        folder.text().contains("thumbnail_shape = \"fill_square\""),
        "the other setting reached the file: {}",
        folder.text()
    );
}

/// A language chosen is reset to the system's, whichever that is: the mark names that,
/// never the language the system gives now; an explicit default keeps its option's name.
#[test]
fn a_computed_default_is_named_by_its_own_words() {
    let mut harness = dialog();
    let content = &mut harness.state_mut().content;
    let row = content.rows.iter_mut().find(|row| row.id == "locale");
    row.expect("the language").value = Some("uk".into());
    harness.run();
    assert!(dotted(&harness, "Language"));
    harness.get_by_role_and_label(Role::Button, "Reset to the system's language");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Reset to English (UK)")
            .is_none()
    );
    let mut harness = dialog_of(&keeper_with("theme", "light"), Builtin::Dark);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Reset to Dark");
}

/// The changed mark after the label of a row off its default, a button named and tipped
/// by the default, which resets it; a double-click on the label, Reset in its
/// right-click menu and Delete on it reset too.
#[test]
fn a_changed_setting_shows_its_mark_and_resets_from_it() {
    let mut harness = dialog();
    let ask = "Ask before overwriting an exported file";
    let reset_to_on = "Reset to On";
    assert!(!dotted(&harness, ask));
    assert!(
        harness
            .query_by_role_and_label(Role::Button, reset_to_on)
            .is_none()
    );
    harness.get_by_role_and_label(Role::Switch, ask).click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set("export.ask_before_overwrite", false.into())]
    );
    assert!(dotted(&harness, ask));
    // The mark after the label, on its line; its tooltip names the default.
    let label = harness.get_by_role_and_label(Role::Label, ask).rect();
    let mark = harness
        .get_by_role_and_label(Role::Button, reset_to_on)
        .rect();
    // The switch's label is its whole row's target, so the row's rectangle.
    assert!(mark.left() > label.left() + 100.0);
    assert!((mark.center().y - label.center().y).abs() < 1.0);
    harness.run_steps(30);
    harness
        .get_by_role_and_label(Role::Button, reset_to_on)
        .hover();
    harness.run_steps(10);
    assert!(harness.query_all_by_label(reset_to_on).count() >= 2);
    press(&mut harness, mark.center(), PointerButton::Primary);
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Reset("export.ask_before_overwrite"))
    );
    assert!(!dotted(&harness, ask));
    assert!(
        harness
            .query_by_role_and_label(Role::Button, reset_to_on)
            .is_none()
    );
    // The interface's size, typed in per cent, is kept as a factor; its mark names the
    // default with its unit, and the label's menu resets it.
    let (size, field) = ("Interface size", "Interface size, in %");
    let track = harness.get_by_role_and_label(Role::Slider, size).rect();
    let value = pos2(track.right() + 30.0, track.center().y);
    harness.run_steps(30);
    press(&mut harness, value, PointerButton::Primary);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .type_text("125");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set("scale", 1.25.into()))
    );
    assert!(dotted(&harness, size));
    harness.get_by_role_and_label(Role::Button, "Reset to 100 %");
    let at = harness
        .get_by_role_and_label(Role::Label, size)
        .rect()
        .center();
    right_click(&mut harness, at);
    harness.get_by_label("Reset").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Reset("scale"))
    );
    assert!(!dotted(&harness, size));
    // A double-click on the label resets a choice, and so does Delete on it. The theme
    // shown changes with it, the window's areas fading to it.
    let theme = |harness: &mut Harness<'_, Bench>, item: &str| {
        harness
            .get_by_role_and_label(Role::ComboBox, "Theme")
            .click();
        harness.run_steps(12);
        harness.get_by_label(item).click();
        harness.run_steps(12);
    };
    theme(&mut harness, "Light");
    assert!(dotted(&harness, "Theme"));
    harness.get_by_role_and_label(Role::Button, "Reset to Dark");
    let at = harness
        .get_by_role_and_label(Role::Label, "Theme")
        .rect()
        .center();
    harness.run_steps(30);
    harness.hover_at(at);
    press(&mut harness, at, PointerButton::Primary);
    press(&mut harness, at, PointerButton::Primary);
    harness.run_steps(12);
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Reset("theme"))
    );
    theme(&mut harness, "Grey");
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set("theme", "grey".into()))
    );
    let before = harness.state().changes.len();
    harness.get_by_role_and_label(Role::Label, "Theme").focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run_steps(12);
    assert_eq!(harness.state().changes[before..], [Change::Reset("theme")]);
}

/// A value typed and left by a click on a switch: the field's commit, as it loses the
/// focus, and the switch's toggle come in one frame, and both are kept.
#[test]
fn a_commit_and_a_switch_in_one_frame_are_both_kept() {
    let mut harness = dialog();
    let track = harness
        .get_by_role_and_label(Role::Slider, "Interface size")
        .rect();
    let value = pos2(track.right() + 30.0, track.center().y);
    harness.run_steps(30);
    press(&mut harness, value, PointerButton::Primary);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, "Interface size, in %")
        .type_text("125");
    harness.run();
    harness
        .get_by_role_and_label(Role::Group, "Log")
        .scroll_to_me();
    harness.run_steps(30);
    harness.state_mut().frames.clear();
    // Under the rows above it, which General's page holds more of, it is scrolled to.
    harness
        .get_by_role_and_label(Role::Switch, "Keep a log of this session")
        .scroll_to_me();
    harness.run_steps(12);
    let switch = harness
        .get_by_role_and_label(Role::Switch, "Keep a log of this session")
        .rect()
        .center();
    harness.hover_at(switch);
    press(&mut harness, switch, PointerButton::Primary);
    harness.run();
    let both = [
        Change::Set("scale", 1.25.into()),
        Change::Set("log.keep", true.into()),
    ];
    let frame = harness
        .state()
        .frames
        .iter()
        .find(|frame| frame.len() > 1)
        .cloned();
    assert_eq!(
        frame.as_deref(),
        Some(&both[..]),
        "{:?}",
        harness.state().frames
    );
}

/// The point of `name`'s row's words at `y` of its height, and of its switch.
fn words_and_switch(harness: &Harness<'_, Bench>, name: &str, y: f32) -> (egui::Pos2, egui::Pos2) {
    let words = harness.get_by_role_and_label(Role::Label, name).rect();
    let switch = harness.get_by_role_and_label(Role::Switch, name).rect();
    let at = pos2(words.left() + 20.0, words.top() + y * words.height());
    (at, switch.center())
}

/// A switch's row takes each click at once, as darktable's label does: one on its
/// words or its switch toggles it; a double-click on its words resets it, a stored value
/// on its default's other side going back with no stray value kept, and at its default
/// it ends there too; quick clicks on two rows toggle each, resetting neither. Each case:
/// where the clicks land, the setting before, and after with whether it was reset.
#[test]
fn a_switch_s_row_takes_each_click() {
    const KEEP: &str = "Keep a log of this session";
    const ASK: [&str; 2] = [
        "Ask before overwriting an exported file",
        "Ask before discarding a photo’s history",
    ];
    let keep = |on: bool| {
        let (mut keeper, settings) = Keeper::nowhere();
        keeper.apply(&settings, "log.keep", Some(&on.into()));
        keeper
    };
    // Where each click lands: Keep a log's words or switch, or the confirmations' words
    // at the first row's bottom and the second's top, near enough for a double-click.
    #[derive(Clone, Copy, Debug)]
    enum At {
        Words,
        Switch,
        Low,
        High,
    }
    let cases = [
        (&[At::Words][..], false, vec![("log.keep", true, false)]),
        (&[At::Switch][..], false, vec![("log.keep", true, false)]),
        (
            &[At::Words, At::Words][..],
            true,
            vec![("log.keep", false, true)],
        ),
        (
            &[At::Words, At::Words][..],
            false,
            vec![("log.keep", false, true)],
        ),
        (
            &[At::Low, At::High][..],
            false,
            vec![
                ("export.ask_before_overwrite", false, false),
                ("history.ask_before_discard", false, false),
            ],
        ),
    ];
    for (clicks, before, after) in cases {
        let mut harness = dialog_of(&keep(before), Builtin::Dark);
        // General's last rows are under the fold: scrolled to.
        harness
            .get_by_role_and_label(Role::Group, "Log")
            .scroll_to_me();
        harness.run_steps(30);
        // The rows are under those above them, which General's page holds more of: the
        // last of them scrolled to, so all three are in view.
        harness
            .get_by_role_and_label(Role::Switch, ASK[1])
            .scroll_to_me();
        harness.run_steps(12);
        let (words, switch) = words_and_switch(&harness, KEEP, 0.5);
        let (low, _) = words_and_switch(&harness, ASK[0], 1.0);
        let (high, _) = words_and_switch(&harness, ASK[1], 0.0);
        for at in clicks {
            let pos = match at {
                At::Words => words,
                At::Switch => switch,
                At::Low => low - vec2(0.0, 0.5),
                At::High => high + vec2(0.0, 0.5),
            };
            harness.hover_at(pos);
            press(&mut harness, pos, PointerButton::Primary);
            harness.step();
        }
        harness.run();
        let state = harness.state();
        for (id, on, reset) in &after {
            let row = state.content.row(id).expect("the row");
            let stored = row.value.as_ref().and_then(Value::as_bool);
            let was_reset = state.changes.contains(&Change::Reset(id));
            let said = format!("{clicks:?} from {before}: {:?}", state.changes);
            assert_eq!((stored, was_reset), (Some(*on), *reset), "{id}, {said}");
        }
        // A double-click ends with the key removed, its last change the reset.
        if clicks.len() == 2 && matches!(clicks[0], At::Words) {
            let last = state.changes.last();
            assert_eq!(last, Some(&Change::Reset("log.keep")), "{before}");
        }
    }
}

/// The log's categories are chips, a toggle button each in the type's order, keeping the
/// setting's values: a change sets the whole list, one mark says the row is off its
/// default, one Reset puts it all back, and the row's help is its tooltip.
#[test]
fn the_log_categories_are_chips() {
    let mut harness = dialog();
    let options = [
        ("GPU", true),
        ("Raw", true),
        ("Pipe", true),
        ("Performance", true),
        ("Memory", false),
        ("Settings", true),
        ("Control", true),
        ("Events", true),
        ("Verbose", false),
    ];
    // General's last row is under the fold of the tallest window: scrolled to.
    harness
        .get_by_role_and_label(Role::Group, "Log")
        .scroll_to_me();
    harness.run_steps(30);
    let label = harness.get_by_role_and_label(Role::Label, "Log").rect();
    let mut before: Option<egui::Rect> = None;
    for (name, ticked) in options {
        let node = harness.get_by_role_and_label(Role::Button, name);
        let on = node.accesskit_node().toggled() == Some(Toggled::True);
        assert_eq!(on, ticked, "{name}");
        let rect = node.rect();
        assert!(rect.left() > label.right(), "{name} is in the column");
        if let Some(before) = before {
            let after = rect.top() > before.top() || rect.left() > before.right();
            assert!(after, "{name} comes after the one before");
        }
        before = Some(rect);
    }
    // The label stays on the row's first line, level with the first chips.
    let first = harness.get_by_role_and_label(Role::Button, "GPU").rect();
    assert!((first.center().y - label.center().y).abs() < 3.0);
    assert!(!dotted(&harness, "Log"));
    harness
        .get_by_role_and_label(Role::Button, "Memory")
        .click();
    harness.run();
    let ids = |ids: &[&str]| {
        let items = ids.iter().map(|id| Value::String((*id).to_owned()));
        Value::Array(items.collect())
    };
    let with_memory = [
        "gpu", "raw", "pipe", "perf", "memory", "settings", "control", "event",
    ];
    assert_eq!(
        harness.state().changes,
        [Change::Set("log.domains", ids(&with_memory))]
    );
    assert!(dotted(&harness, "Log"));
    harness.get_by_role_and_label(Role::Button, "GPU").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set("log.domains", ids(&with_memory[1..])))
    );
    // One Reset for the whole list.
    let at = label.center();
    right_click(&mut harness, at);
    harness.get_by_label("Reset").click();
    harness.run();
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Reset("log.domains"))
    );
    assert!(!dotted(&harness, "Log"));
    let gpu = harness.get_by_role_and_label(Role::Button, "GPU");
    assert_eq!(gpu.accesskit_node().toggled(), Some(Toggled::True));
    // The help, in the row's tooltip.
    harness.run_steps(30);
    harness.get_by_role_and_label(Role::Label, "Log").hover();
    harness.run_steps(10);
    let help = "What the log keeps besides warnings and errors, which it always keeps. \
                Verbose adds much more, for a developer.";
    let shown: Vec<String> = harness
        .get_all_by_role(Role::Label)
        .filter_map(|node| {
            node.accesskit_node()
                .label()
                .or(node.accesskit_node().value())
        })
        .collect();
    assert!(shown.iter().any(|text| text == help), "{shown:?}");
}

/// Processing's Warps group, after Hardware acceleration: Pixel interpolator (warp), a
/// combo box at Bicubic, darktable's four as its options, its help naming the warps that
/// read it and Lanczos3's halos as its label's tooltip; each choice set at once
/// (decision 123). Set by `--conf`, it is dimmed and says so.
#[test]
fn the_processing_page_shows_the_warp_interpolator_under_warps() {
    const ROW: &str = "Pixel interpolator (warp)";
    let mut harness = dialog();
    processing(&mut harness);
    let title = harness.get_by_label("Warps").rect();
    let hardware = harness.get_by_label("Hardware acceleration").rect();
    assert!(hardware.top() < title.top());
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert!(title.top() < combo.rect().top());
    let value = combo.accesskit_node().value();
    assert_eq!(value.as_deref(), Some("Bicubic"));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "How Rotate and Perspective and Lens correction resample pixels: Bilinear is \
         softest, Lanczos2 and Lanczos3 sharpest, and Lanczos3 can leave halos at hard \
         edges.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    for option in ["Bilinear", "Bicubic", "Lanczos2", "Lanczos3"] {
        harness.get_by_role_and_label(Role::MenuItemCheckBox, option);
    }
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Lanczos3")).click();
    harness.run();
    let set = Change::Set("processing.warp_interpolator", "lanczos3".into());
    assert_eq!(harness.state().changes.last(), Some(&set));
    for (option, id) in [
        ("Bilinear", "bilinear"),
        ("Lanczos2", "lanczos2"),
        ("Bicubic", "bicubic"),
    ] {
        choose(&mut harness, ROW, option);
        let set = Change::Set("processing.warp_interpolator", id.into());
        assert_eq!(harness.state().changes.last(), Some(&set), "{option}");
    }

    let conf = ["processing.warp_interpolator=lanczos3".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = dialog_of(&keeper, Builtin::Dark);
    processing(&mut harness);
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert!(combo.accesskit_node().is_disabled());
    assert_eq!(combo.accesskit_node().value().as_deref(), Some("Lanczos3"));
    let label = harness.get_by_role_and_label(Role::Label, ROW);
    let said = label.accesskit_node().description();
    assert_eq!(said.as_deref(), Some("Set by --conf for this run"));
}

/// General's Updates group: Check for updates automatically, a switch, off by default, set
/// at once (decision 149), its help in its tooltip.
#[test]
fn the_general_page_shows_check_for_updates_automatically_as_a_switch() {
    const ROW: &str = "Check for updates automatically";
    let mut harness = dialog();
    harness.get_by_label("Updates");
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
    harness.get_by_role_and_label(Role::Switch, ROW).click();
    harness.run();
    let set = Change::Set("updates.check", Value::Boolean(true));
    assert_eq!(harness.state().changes.last(), Some(&set));
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::True));
}

/// Processing's While dragging group, after Warps: Adaptive resolution while dragging, a
/// switch on by default, its help saying what it does, set at once (decision 132). Set by
/// `--conf`, it is dimmed and says so.
#[test]
fn the_processing_page_shows_adaptive_resolution_under_while_dragging() {
    const ROW: &str = "Adaptive resolution while dragging";
    let mut harness = dialog();
    processing(&mut harness);
    let title = harness.get_by_label("While dragging").rect();
    let warps = harness.get_by_label("Warps").rect();
    assert!(warps.top() < title.top());
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert!(title.top() < switch.rect().top());
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::True));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "Renders at a lower resolution while you drag a slider on a tool too slow for full \
         resolution, so the drag stays smooth.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::Switch, ROW).click();
    harness.run();
    let set = Change::Set("engine.lower_slow_drags", Value::Boolean(false));
    assert_eq!(harness.state().changes.last(), Some(&set));
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));

    let conf = ["engine.lower_slow_drags=false".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = dialog_of(&keeper, Builtin::Dark);
    processing(&mut harness);
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert!(switch.accesskit_node().is_disabled());
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
}

/// Processing's While dragging group, after Adaptive resolution while dragging: Instant
/// geometry preview while dragging, a switch on by default, its help saying what it does,
/// set at once (decision 181). Set by `--conf`, it is dimmed and says so.
#[test]
fn the_processing_page_shows_instant_geometry_preview_under_while_dragging() {
    const ROW: &str = "Instant geometry preview while dragging";
    let mut harness = dialog();
    processing(&mut harness);
    let adaptive =
        harness.get_by_role_and_label(Role::Switch, "Adaptive resolution while dragging");
    let adaptive = adaptive.rect();
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert!(adaptive.top() < switch.rect().top());
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::True));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "While you drag a rotation, a perspective or a crop, the photo follows the pointer \
         at once, and the exact render replaces it as it finishes.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::Switch, ROW).click();
    harness.run();
    let set = Change::Set("engine.move_geometry_drags", Value::Boolean(false));
    assert_eq!(harness.state().changes.last(), Some(&set));
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));

    let conf = ["engine.move_geometry_drags=false".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = dialog_of(&keeper, Builtin::Dark);
    processing(&mut harness);
    let switch = harness.get_by_role_and_label(Role::Switch, ROW);
    assert!(switch.accesskit_node().is_disabled());
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
}

/// Processing's New edits group, after While dragging: Default tone mapper, a choice of
/// the methods ported in the Method row's order, Sigmoid by default, its help saying what it
/// changes (decisions 33 and 142). Set by `--conf`, it is dimmed and says so.
#[test]
fn the_processing_page_shows_the_default_tone_mapper_under_new_edits() {
    const ROW: &str = "Default tone mapper";
    let mut harness = dialog();
    processing(&mut harness);
    let title = harness.get_by_label("New edits").rect();
    let dragging = harness.get_by_label("While dragging").rect();
    assert!(dragging.top() < title.top());
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert!(title.top() < combo.rect().top());
    assert_eq!(combo.accesskit_node().value().as_deref(), Some("Sigmoid"));
    harness.get_by_role_and_label(Role::Label, ROW).hover();
    harness.run_steps(30);
    harness.get_by_label(
        "The method Dynamic Range starts on in a photo with no edit. Photos with an edit \
         keep their own method.",
    );
    harness.event(Event::PointerGone);
    harness.get_by_role_and_label(Role::ComboBox, ROW).click();
    harness.run();
    let options = harness.query_all_by_role(Role::MenuItemCheckBox);
    let options: Vec<_> = options
        .map(|option| option.accesskit_node().label())
        .collect();
    assert_eq!(
        options,
        [Some("Sigmoid".to_owned()), Some("AgX".to_owned())]
    );
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "AgX")).click();
    harness.run();
    let set = Change::Set("engine.tone_mapper", "agx".into());
    assert_eq!(harness.state().changes.last(), Some(&set));

    let conf = ["engine.tone_mapper=agx".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = dialog_of(&keeper, Builtin::Dark);
    processing(&mut harness);
    let combo = harness.get_by_role_and_label(Role::ComboBox, ROW);
    assert!(combo.accesskit_node().is_disabled());
    assert_eq!(combo.accesskit_node().value().as_deref(), Some("AgX"));
    let label = harness.get_by_role_and_label(Role::Label, ROW);
    let said = label.accesskit_node().description();
    assert_eq!(said.as_deref(), Some("Set by --conf for this run"));
}

/// A row `--conf` sets is dimmed, its control disabled, with no mark though it is off
/// its default; its label says why and resets nothing. A setting that applies after a
/// restart says so after its label.
#[test]
fn a_conf_set_row_is_dimmed_with_no_mark() {
    let conf = ["scale=1.5".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = dialog_of(&keeper, Builtin::Dark);
    let slider = harness.get_by_role_and_label(Role::Slider, "Interface size");
    assert!(slider.accesskit_node().is_disabled());
    assert_eq!(slider.accesskit_node().numeric_value(), Some(150.0));
    assert!(harness.query_by_label("Reset to 100 %").is_none());
    let label = harness.get_by_role_and_label(Role::Label, "Interface size");
    assert!(label.accesskit_node().is_disabled());
    let said = label.accesskit_node().description();
    assert_eq!(said.as_deref(), Some("Set by --conf for this run"));
    let at = label.rect().center();
    double_click(&mut harness, at);
    assert!(harness.state().changes.is_empty());
    processing(&mut harness);
    harness.get_by_role_and_label(Role::ComboBox, "Graphics card");
    let notes = harness.query_all_by_label("after a restart").count();
    assert_eq!(notes, 1);
}

/// The graphics API is drawn on Windows alone, the only platform with a choice of one
/// (`platforms`; decision 82): Processing's Hardware acceleration group holds Graphics
/// card and Graphics API there, and the API's row elsewhere is absent; the memory
/// budget, measured from the GPU, has no row (decision 117).
#[test]
fn the_graphics_api_is_drawn_on_windows_alone() {
    let keeper = Keeper::nowhere().0;
    for os in [
        OperatingSystem::Windows,
        OperatingSystem::Mac,
        OperatingSystem::Nix,
    ] {
        let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        processing(&mut harness);
        harness.get_by_role_and_label(Role::Label, "Hardware acceleration");
        assert!(
            harness
                .query_by_role_and_label(Role::Label, "GPU")
                .is_none(),
            "{os:?}"
        );
        let windows = os == OperatingSystem::Windows;
        let mut rows = vec!["Graphics card", "Graphics API"];
        if !windows {
            rows.remove(1);
        }
        let labels: Vec<String> = harness
            .get_all_by_role(Role::Label)
            .filter_map(|node| node.accesskit_node().value())
            .filter(|name| name.starts_with("Graphics"))
            .collect();
        assert_eq!(labels, rows, "{os:?}");
        let api = harness.query_by_role_and_label(Role::ComboBox, "Graphics API");
        assert_eq!(api.is_some(), windows, "{os:?}");
        // Each row says it applies after a restart.
        let notes = harness.query_all_by_label("after a restart").count();
        assert_eq!(notes, rows.len(), "{os:?}");
    }
    // Its options, in the setting's order, and Automatic chosen.
    let row = Settings::new(&keeper, false);
    let row = row.row("engine.backend").expect("a row");
    assert_eq!(row.options, ["auto", "dx12", "vulkan"]);
    assert_eq!(row.value, Some("auto".into()));
    let words = Translator::new(Locale::EnGb);
    let names: Vec<String> = row
        .options
        .iter()
        .map(|option| words.text(&format!("setting-engine-backend-option-{option}")))
        .collect();
    assert_eq!(names, ["Automatic", "Direct3D 12", "Vulkan"]);
    // A page whose only rows are another platform's holds nothing there.
    let mut alone = Settings::new(&keeper, false);
    alone.rows.retain(|row| row.id == "engine.backend");
    assert!(alone.holds(Page::Processing, OperatingSystem::Windows));
    assert!(!alone.holds(Page::Processing, OperatingSystem::Mac));
    assert!(!alone.holds(Page::Processing, OperatingSystem::Nix));
}

/// Android, with one graphics card and one API, draws neither row, their `platforms`
/// leaving it out, Processing holding only the warp interpolator, adaptive resolution and
/// the Default tone mapper there (decisions 123, 132 and 142);
/// the values are still read (decision 122). A row that names Android is drawn there, and only there.
#[test]
fn the_graphics_rows_are_not_drawn_on_android() {
    let keeper = Keeper::nowhere().0;
    let settings = Settings::new(&keeper, false);
    for id in ["engine.adapter", "engine.backend"] {
        let row = settings.row(id).expect("a row");
        assert!(row.value.is_some(), "{id}");
        assert!(!row.drawn_on(OperatingSystem::Android), "{id}");
    }
    let mut without_warp = Settings::new(&keeper, false);
    without_warp.rows.retain(|row| {
        let kept = [
            "processing.warp_interpolator",
            "engine.lower_slow_drags",
            "engine.move_geometry_drags",
            "engine.tone_mapper",
        ];
        !kept.contains(&row.id)
    });
    assert!(!without_warp.holds(Page::Processing, OperatingSystem::Android));
    assert!(settings.holds(Page::Processing, OperatingSystem::Android));
    let mut android = settings.row("engine.adapter").expect("a row").clone();
    android.platforms = Some(&[Platform::Android]);
    assert!(android.drawn_on(OperatingSystem::Android));
    assert!(!android.drawn_on(OperatingSystem::Windows));
}

/// Use the system's title bar is drawn on Windows and Linux alone (`platforms`;
/// decision 39), off, after Menu button in General's Interface group; the Mac, whose
/// window keeps its frame, has no row. `--conf` turns
/// it on for the run, the row drawn disabled.
#[test]
fn use_the_system_s_title_bar_shows_on_windows_and_linux_alone() {
    let name = "Use the system's title bar";
    let keeper = Keeper::nowhere().0;
    for os in [
        OperatingSystem::Windows,
        OperatingSystem::Mac,
        OperatingSystem::Nix,
    ] {
        let harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        let framed = os != OperatingSystem::Mac;
        let row = harness.query_by_role_and_label(Role::Switch, name);
        assert_eq!(row.is_some(), framed, "{os:?}");
        if let Some(row) = row {
            assert_eq!(row.accesskit_node().toggled(), Some(Toggled::False));
            assert!(!row.accesskit_node().is_disabled());
        }
        let rows: Vec<String> = harness
            .get_all_by_role(Role::Label)
            .filter_map(|node| node.accesskit_node().value())
            .filter(|label| ["Menu button", name, "Toolbar labels"].contains(&label.as_str()))
            .collect();
        let expected: &[&str] = if framed {
            &["Menu button", name, "Toolbar labels"]
        } else {
            &["Toolbar labels"]
        };
        assert_eq!(rows, expected, "{os:?}");
    }
    let row = Settings::new(&keeper, false);
    let row = row.row("window.system_title_bar").expect("a row");
    assert_eq!(row.value, Some(false.into()));
    let conf = ["window.system_title_bar=true".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, OperatingSystem::Nix);
    let row = harness.get_by_role_and_label(Role::Switch, name);
    assert_eq!(row.accesskit_node().toggled(), Some(Toggled::True));
    assert!(row.accesskit_node().is_disabled());
}

/// A row is dimmed while the boolean it requires is off, saying so, and enabled again
/// once it is on: the cache's limit while the cache is unlimited.
#[test]
fn a_row_is_disabled_while_the_boolean_it_requires_is_off() {
    let mut harness = dialog();
    harness.get_by_role_and_label(Role::Tab, "Storage").click();
    harness.run();
    let disabled = |harness: &Harness<'_, Bench>| {
        let field = harness.get_by_role_and_label(Role::TextInput, "Cache limit, in GB");
        field.accesskit_node().is_disabled()
    };
    assert!(!disabled(&harness));
    let limited = "Limit the cache's size";
    harness.get_by_role_and_label(Role::Switch, limited).click();
    harness.run();
    let set = Change::Set("cache.limited", Value::Boolean(false));
    assert_eq!(harness.state().changes.last(), Some(&set));
    assert!(disabled(&harness));
    let label = harness.get_by_role_and_label(Role::Label, "Cache limit");
    let said = label.accesskit_node().description();
    assert_eq!(
        said.as_deref(),
        Some("Off while “Limit the cache's size” is off")
    );
    harness.get_by_role_and_label(Role::Switch, limited).click();
    // The sections above Storage have grown by now, and the list scrolls back to it.
    harness.run_steps(8);
    assert!(!disabled(&harness));
}

/// Every row Settings shows, on any platform, has a help in British English: its tooltip,
/// which says what the setting does. A row added without one fails here.
#[test]
fn every_row_has_a_help_in_british_english() {
    let rows = Settings::new(&Keeper::nowhere().0, false).rows;
    assert!(!rows.is_empty());
    let english = Translator::new(Locale::EnGb);
    let missing: Vec<String> = (rows.iter())
        .map(|row| format!("setting-{}-help", row.words()))
        .filter(|help| !english.has(help))
        .collect();
    assert!(missing.is_empty(), "no help for: {missing:?}");
}

/// Every row's words, its page's and its group's, its help where British English has
/// one, and a choice's options but the language's, are in each language.
#[test]
fn every_row_s_words_are_in_every_language() {
    let rows = Settings::new(&Keeper::nowhere().0, false).rows;
    let english = Translator::new(Locale::EnGb);
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let words = Translator::new(locale);
        for page in Page::ALL {
            let id = format!("settings-page-{}", page.id());
            assert!(words.has(&id), "{locale:?}: {id}");
        }
        for row in &rows {
            let mut ids = vec![
                format!("setting-{}-label", row.words()),
                format!("settings-group-{}", row.group.replace('_', "-")),
            ];
            let help = format!("setting-{}-help", row.words());
            if english.has(&help) {
                ids.push(help);
            }
            if row.id != "locale" {
                let options = row.options.iter();
                ids.extend(options.map(|o| format!("setting-{}-option-{o}", row.words())));
            }
            // A choice whose default the app works out names it in words of its own.
            if row.computed && matches!(row.kind, Kind::Choice(_)) {
                ids.push(format!("setting-{}-default", row.words()));
            }
            if let Kind::Number(number) = row.kind {
                ids.extend(number.unit.map(|unit| format!("unit-{unit}")));
            }
            for id in ids {
                assert!(words.has(&id), "{locale:?}: {id}");
            }
        }
    }
}

/// General draws each kind with its control, where the schema says: Theme and Language
/// combos, Interface size a slider, Slider marker and Menu button segmented, the
/// confirmations switches, and the log's categories chips; on Linux, where the menu
/// button is drawn. Every box ends at one edge, the column's, and the boxes and wells
/// fill its 360 points; the labels start together at the rows' start.
#[test]
fn the_general_page_draws_each_kind_with_its_control() {
    let keeper = Keeper::nowhere().0;
    let harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, OperatingSystem::Nix);
    let rect = |role, name| harness.get_by_role_and_label(role, name).rect();
    let theme = rect(Role::ComboBox, "Theme");
    let wide = [
        theme,
        rect(Role::ComboBox, "Language"),
        rect(Role::RadioGroup, "Slider marker"),
        rect(Role::RadioGroup, "Menu button"),
        rect(Role::Group, "Log"),
    ];
    for box_ in wide {
        assert_eq!(box_.width(), 360.0, "{box_:?}");
        assert_eq!(box_.right(), theme.right(), "{box_:?}");
    }
    for name in ["Theme", "Language"] {
        assert_eq!(rect(Role::ComboBox, name).height(), 24.0);
    }
    // The options' icons are drawn beside their words, which stay the options' names:
    // Interface's two, Slider marker's three and Menu button's two.
    for name in [
        "Standard",
        "Touch",
        "Triangle",
        "Circle",
        "Square",
        "Apertrust icon",
        "Menu",
    ] {
        harness.get_by_role_and_label(Role::RadioButton, name);
    }
    let slider = rect(Role::Slider, "Interface size");
    assert!(slider.right() < theme.right() && slider.left() >= theme.left());
    for name in [
        "Reopen what was open last",
        "Ask before overwriting an exported file",
        "Ask before discarding a photo’s history",
        "Keep a log of this session",
    ] {
        let switch = rect(Role::Switch, name);
        assert_eq!(switch.right(), theme.right(), "{name}");
    }
    // The labels start together, before the column.
    let starts: Vec<f32> = ["Theme", "Interface size", "Slider marker", "Log"]
        .iter()
        .map(|name| rect(Role::Label, name).left())
        .collect();
    assert!(starts.windows(2).all(|w| w[0] == w[1]), "{starts:?}");
    assert!(starts[0] < theme.left() - 200.0);
    // A right-click past a label, before its control, opens nothing.
    let mut harness = dialog();
    let label = harness.get_by_role_and_label(Role::Label, "Theme").rect();
    right_click(&mut harness, pos2(label.right() + 40.0, label.center().y));
    assert!(harness.query_by_label("Reset").is_none());
}

/// Whether the label `label` is drawn at all: Find a setting leaves out what it does not
/// find.
fn drawn(harness: &Harness<'_, Bench>, label: &str) -> bool {
    harness.output().shapes.iter().any(
        |clipped| matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.job.text == label),
    )
}

/// Find a setting, which Ctrl+F (Cmd+F) focuses, finds rows by their labels and their
/// help, case and accents aside: the shown page draws only the rows that match, and a page with no match is dimmed but chosen still, and empty.
#[test]
fn find_a_setting_finds_labels_and_help() {
    let mut harness = dialog();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, "Find a setting");
    assert!(field.accesskit_node().is_focused());
    field.type_text("KÉEP A LOG");
    harness.run();
    assert_eq!(harness.state().content.query, "KÉEP A LOG");
    assert!(drawn(&harness, "Keep a log of this session"));
    assert!(!drawn(&harness, "Theme"));
    // Its group's title stays, the other groups' go with their rows, and the count is said.
    assert!(
        harness
            .query_by_role_and_label(Role::Label, "Diagnostics")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Label, "Interface")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Label, "1 setting matches");
    let words = Translator::new(Locale::EnGb);
    let os = OperatingSystem::Mac;
    let content = &harness.state().content;
    assert!(content.finds(Page::General, &words, os));
    assert!(!content.finds(Page::Photos, &words, os));
    // The help is searched too: Log's says what it keeps besides warnings.
    harness.state_mut().content.query = "warnings".to_owned();
    harness.run();
    assert!(drawn(&harness, "Log"));
    assert!(!drawn(&harness, "Keep a log of this session"));
    // Where nothing matches, the list is empty but for the note that none does.
    harness.state_mut().content.query = "zzz".to_owned();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "No setting matches");
    // Cleared, everything is there as usual.
    harness.state_mut().content.query.clear();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Label, "No setting matches")
            .is_none()
    );
}

/// Find a setting finds Storage's own lines, which are no rows: Folders' two folders and the
/// cache's kinds by their labels, case aside, and the Storage tab holds a match while one is
/// there, as a page of rows does.
#[test]
fn find_a_setting_filters_storage_s_own_lines() {
    let mut harness = dialog();
    let content = &mut harness.state_mut().content;
    assert!(content.hand(Handed::Storage(crate::testing::storage::sample())));
    content.page = Page::Storage;
    let words = Translator::new(Locale::EnGb);
    let os = OperatingSystem::Mac;
    let shown = |harness: &mut Harness<'static, Bench>, typed: &str| {
        harness.state_mut().content.query = typed.to_owned();
        harness.run();
        [
            "User data folder",
            "Cache folder",
            "Thumbnails",
            "Library caches",
        ]
        .map(|label| drawn(harness, label))
    };
    assert_eq!(shown(&mut harness, "folder"), [true, true, false, false]);
    assert_eq!(shown(&mut harness, "CACHE"), [false, true, false, true]);
    assert_eq!(shown(&mut harness, "thumb"), [false, false, true, false]);
    // A group with no line left loses its title.
    let title = |harness: &Harness<'static, Bench>, name: &str| {
        harness.query_by_role_and_label(Role::Label, name).is_some()
    };
    assert!(!title(&harness, "Folders") && title(&harness, "In the cache"));
    shown(&mut harness, "user data");
    assert!(title(&harness, "Folders") && !title(&harness, "In the cache"));
    // A note is searched as a row's help is: how each folder was chosen.
    assert_eq!(shown(&mut harness, "system's"), [true, false, false, false]);
    assert_eq!(
        shown(&mut harness, "--cache-dir"),
        [false, true, false, false]
    );
    assert!(harness.state().content.finds(Page::Storage, &words, os));
    assert_eq!(shown(&mut harness, "zzz"), [false; 4]);
    assert!(!harness.state().content.finds(Page::Storage, &words, os));
    // A refused Clear's words answer a Clear still drawn, so they stay with it.
    let mut view = crate::testing::storage::sample();
    view.refused = Some("settings-storage-refused");
    assert!(harness.state_mut().content.hand(Handed::Storage(view)));
    let refused = |harness: &mut Harness<'static, Bench>, typed: &str| {
        shown(harness, typed);
        harness
            .query_by_role_and_label(Role::Label, "They could not be cleared.")
            .is_some()
    };
    assert!(refused(&mut harness, "thumb"));
    assert!(!refused(&mut harness, "folder"));
    assert!(refused(&mut harness, ""));
}

/// Find a setting finds Processing's own lines too, which are no rows: the In use line by
/// its label and its note, the waiting line by its words and its button's; the Processing
/// tab holds a match while one is there.
#[test]
fn find_a_setting_filters_processing_s_own_lines() {
    let os = OperatingSystem::Windows;
    let words = Translator::new(Locale::EnGb);
    let mut running = crate::testing::hardware::running(os);
    running.in_use = Some(software_in_use(false));
    let keeper = Keeper::nowhere().0;
    let mut harness = dialog_with(&keeper, Builtin::Dark, Locale::EnGb, os, running);
    processing(&mut harness);
    let type_in = |harness: &mut Harness<'static, Bench>, typed: &str| {
        harness.state_mut().content.query = typed.to_owned();
        harness.run();
    };
    type_in(&mut harness, "IN USE");
    assert!(drawn(&harness, "In use"));
    // Its note, the driver advice, marks the line as a row's help marks its label.
    type_in(&mut harness, "driver may help");
    assert!(drawn(&harness, "In use"));
    assert!(harness.state().content.finds(Page::Processing, &words, os));
    type_in(&mut harness, "zzz");
    assert!(!drawn(&harness, "In use"));
    assert!(!harness.state().content.finds(Page::Processing, &words, os));

    // The waiting line, shown while a choice waits for a restart.
    let keeper = Keeper::nowhere().0;
    let mut harness = started_with(&keeper, &keeper);
    choose(&mut harness, "Graphics card", RADEON);
    harness.run();
    assert!(drawn(&harness, WAITING));
    for typed in ["applies when", "RESTART NOW"] {
        type_in(&mut harness, typed);
        assert!(drawn(&harness, WAITING), "{typed}");
        assert!(harness.state().content.finds(Page::Processing, &words, os));
    }
    type_in(&mut harness, "zzz");
    assert!(!drawn(&harness, WAITING));
    // With nothing waiting, the line is not drawn and its words match nothing.
    type_in(&mut harness, "");
    choose(&mut harness, "Graphics card", "Automatic");
    type_in(&mut harness, "applies when apertrust");
    assert!(!harness.state().content.finds(Page::Processing, &words, os));
}

/// Ctrl+F (Cmd+F) with Theme's list open closes the list, and the letters typed next
/// go to Find a setting, not to the list's filter.
#[test]
fn find_a_setting_closes_an_open_list() {
    let mut harness = dialog();
    harness
        .get_by_role_and_label(Role::ComboBox, "Theme")
        .click();
    harness.run_steps(12);
    assert!(harness.query_by_label("Light").is_some(), "the list open");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    harness.event(Event::Text("l".to_owned()));
    harness.run_steps(12);
    assert_eq!(harness.state().content.query, "l");
    assert!(harness.query_by_label("Light").is_none(), "the list closed");
    assert!(harness.state().changes.is_empty());
}

/// Find a setting, empty, gives Escape up, and the host closes by its own binding:
/// plain Escape closes Settings on Windows and Linux, Ctrl+Escape does not.
#[test]
fn an_empty_find_a_setting_leaves_escape_to_the_host_s_binding() {
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let keeper = Keeper::nowhere().0;
        let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        for (modifiers, closes) in [(Modifiers::CTRL, 0), (Modifiers::NONE, 1)] {
            harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
            harness.run();
            let field = harness.get_by_role_and_label(Role::TextInput, "Find a setting");
            assert!(field.accesskit_node().is_focused(), "{os:?}");
            harness.key_press_modifiers(modifiers, Key::Escape);
            harness.run();
            assert_eq!(harness.state().closes, closes, "{os:?}, {modifiers:?}");
        }
    }
}

/// Escape held in Find a setting clears it and leaves Settings open: its repeats find
/// Find a setting empty but are no fresh press, which alone closes, on Windows and
/// Linux.
#[test]
fn a_held_escape_clears_find_a_setting_and_closes_nothing() {
    let key = |pressed, repeat| Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Modifiers::NONE,
    };
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let keeper = Keeper::nowhere().0;
        let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, "Find a setting")
            .type_text("Log");
        harness.run();
        harness.event(key(true, false));
        harness.run();
        assert_eq!(harness.state().content.query, "", "{os:?}");
        for _ in 0..2 {
            harness.event(key(true, true));
            harness.run();
        }
        assert_eq!(harness.state().closes, 0, "{os:?}");
        harness.event(key(false, false));
        harness.run();
        harness.event(key(true, false));
        harness.run();
        assert_eq!(harness.state().closes, 1, "{os:?}");
    }
}

/// What has the focus as Escape comes, in [`escape_goes_by_what_has_the_focus`].
#[derive(Clone, Copy, Debug)]
enum Focus {
    /// Find a setting.
    Find,
    /// The interface size's field, a value typed in it.
    SliderField,
    /// The cache limit's number box, on Storage, a value typed in it.
    NumberBox,
    /// The interface size's slider, nothing typed.
    Slider,
    /// The Photos page's line.
    Page,
}

/// Escape goes by what has the focus, on the Mac, where it never closes Settings, and
/// on Windows and Linux, where it does: Find a setting holding something clears it,
/// keeping the focus; a field typed in puts its value back, keeping Escape; from
/// anything else Escape clears Find a setting while it holds anything, the dialog
/// staying, and closes it once it is empty, Find a setting's own empty field included.
/// Each case: what has the focus and what Find a setting holds, then after one Escape
/// and after a second what it holds and how many times the dialog asked to close.
#[test]
fn escape_goes_by_what_has_the_focus() {
    const FOUND: &str = "warnings";
    // Find a setting draws only what it finds, so a control used holds a query that finds it.
    const SIZE: &str = "Interface size";
    const LIMIT: &str = "Cache limit";
    let cases = [
        (Focus::Find, FOUND, ("", 0), ("", 1)),
        (Focus::Find, "", ("", 1), ("", 2)),
        (Focus::SliderField, SIZE, (SIZE, 0), ("", 0)),
        (Focus::NumberBox, LIMIT, (LIMIT, 0), ("", 0)),
        (Focus::NumberBox, "", ("", 0), ("", 1)),
        (Focus::Slider, SIZE, ("", 0), ("", 1)),
        (Focus::Page, FOUND, ("", 0), ("", 1)),
        (Focus::Page, "", ("", 1), ("", 2)),
    ];
    let oses = [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Nix,
    ];
    for os in oses {
        for (focus, query, first, second) in cases {
            let keeper = Keeper::nowhere().0;
            let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
            let said = format!("{focus:?} holding {query:?} on {os:?}");
            match focus {
                Focus::Find => {
                    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
                    harness.run();
                    if !query.is_empty() {
                        harness
                            .get_by_role_and_label(Role::TextInput, "Find a setting")
                            .type_text(query);
                        harness.run();
                    }
                }
                Focus::SliderField => {
                    harness.state_mut().content.query = query.to_owned();
                    harness.run();
                    let track = harness
                        .get_by_role_and_label(Role::Slider, "Interface size")
                        .rect();
                    let value = pos2(track.right() + 30.0, track.center().y);
                    harness.run_steps(30);
                    harness.hover_at(value);
                    press(&mut harness, value, PointerButton::Primary);
                    harness.run();
                    harness
                        .get_by_role_and_label(Role::TextInput, "Interface size, in %")
                        .type_text("125");
                    harness.run();
                }
                Focus::NumberBox => {
                    harness.state_mut().content.query = query.to_owned();
                    harness.state_mut().content.page = Page::Storage;
                    harness.run();
                    let field = "Cache limit, in GB";
                    harness
                        .get_by_role_and_label(Role::TextInput, field)
                        .focus();
                    harness.run();
                    harness
                        .get_by_role_and_label(Role::TextInput, field)
                        .type_text("8");
                    harness.run();
                }
                Focus::Slider | Focus::Page => {
                    harness.state_mut().content.query = query.to_owned();
                    harness.run();
                    let (role, name) = match focus {
                        Focus::Slider => (Role::Slider, "Interface size"),
                        // The page shown, the toolbar's one Tab stop.
                        _ => (Role::Tab, "General"),
                    };
                    harness.get_by_role_and_label(role, name).focus();
                    harness.run();
                    let node = harness.get_by_role_and_label(role, name);
                    assert!(node.accesskit_node().is_focused(), "{said}");
                }
            }
            assert_eq!(harness.state().content.query, query, "{said}");
            let closes = |n: usize| if os == OperatingSystem::Mac { 0 } else { n };
            for (i, (holds, closed)) in [first, second].into_iter().enumerate() {
                harness.key_press(Key::Escape);
                harness.run();
                let state = harness.state();
                let after = format!("{said}, Escape {}", i + 1);
                assert_eq!(state.content.query, holds, "{after}");
                assert_eq!(state.closes, closes(closed), "{after}");
                // A value typed is put back, never kept.
                assert!(state.changes.is_empty(), "{after}: {:?}", state.changes);
            }
        }
    }
}

/// A number is shown with the fewest decimals that hold its kept step times its
/// factor: none where the factor moves them all into the whole part, as many as it
/// keeps where it has none, small steps included.
#[test]
fn a_number_shows_the_decimals_its_factor_leaves() {
    let cases = [
        (1.0, 0, 0),
        (1.0, 2, 2),
        (1.0, 7, 7),
        (4.0, 1, 1),
        (4.0, 2, 2),
        (5.0, 1, 1),
        (100.0, 0, 0),
        (100.0, 1, 0),
        (100.0, 2, 0),
        (100.0, 3, 1),
    ];
    for (factor, decimals, shown) in cases {
        let number = apertrust_base::settings::Number {
            min: None,
            max: None,
            above: None,
            step: None,
            decimals: Some(decimals),
            unit: None,
            factor: Some(factor),
        };
        assert_eq!(shown_decimals(&number), shown, "{factor} with {decimals}");
    }
}

/// A number typed as its row shows it is kept as its factor and decimals have it, for
/// each factor the schema may give: 1, 4, which no power of ten divides, and 100.
#[test]
fn a_number_typed_is_kept_through_its_factor() {
    let cases = [
        (1.0, 1, "2.5", 2.5),
        (1.0, 0, "7", 7.0),
        (4.0, 1, "0.8", 0.2),
        // Half way between 0.4 and 0.8, rounded up, as the store rounds 0.15.
        (4.0, 1, "0.6", 0.2),
        // A factor of 0.00000001 shows eight decimals, each kept value apart.
        (0.00000001, 0, "0.00000002", 2.0),
        (4.0, 2, "0.04", 0.01),
        (100.0, 2, "80", 0.8),
    ];
    for (factor, decimals, typed, kept) in cases {
        let mut harness = dialog();
        let content = &mut harness.state_mut().content;
        content.page = Page::Storage;
        let row = content.rows.iter_mut().find(|row| row.id == "cache.limit");
        let row = row.expect("the cache's limit");
        row.kind = Kind::Number(apertrust_base::settings::Number {
            min: Some(0.0),
            max: Some(1000.0),
            above: None,
            step: Some(10f32.powi(-decimals)),
            decimals: Some(decimals as u32),
            unit: Some("gb"),
            factor: Some(factor),
        });
        harness.run();
        let field = "Cache limit, in GB";
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .focus();
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .type_text(typed);
        harness.key_press(Key::Enter);
        harness.run();
        let value = if decimals == 0 {
            Value::Integer(kept as i64)
        } else {
            Value::Float(kept)
        };
        let said = format!("{factor} with {decimals}: {typed}");
        let set = Change::Set("cache.limit", value);
        assert_eq!(harness.state().changes, [set], "{said}");
    }
}

/// A number with no step of its own steps by one kept step, shown through its factor: a
/// whole factor of 1 to 3 shown in per cent steps by 100, never by a 1 % the store drops.
#[test]
fn a_number_with_no_step_steps_by_its_shown_grid() {
    let mut harness = dialog();
    let content = &mut harness.state_mut().content;
    let row = content.rows.iter_mut().find(|row| row.id == "scale");
    let row = row.expect("the interface's size");
    row.kind = Kind::Number(apertrust_base::settings::Number {
        min: Some(1.0),
        max: Some(3.0),
        above: None,
        step: None,
        decimals: Some(0),
        unit: Some("percent"),
        factor: Some(100.0),
    });
    row.value = Some(Value::Integer(1));
    harness.run();
    harness
        .get_by_role_and_label(Role::Slider, "Interface size")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Set("scale", Value::Integer(2))]
    );
}

/// The dialog on Storage, the cache's limit declared as `number`, `typed` in its box and
/// Enter pressed.
fn typed_into_the_limit(
    number: apertrust_base::settings::Number,
    typed: &str,
) -> Harness<'static, Bench> {
    let mut harness = dialog();
    let content = &mut harness.state_mut().content;
    content.page = Page::Storage;
    let row = content.rows.iter_mut().find(|row| row.id == "cache.limit");
    row.expect("the cache's limit").kind = Kind::Number(number);
    harness.run();
    let field = "Cache limit, in GB";
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .type_text(typed);
    harness.key_press(Key::Enter);
    harness.run();
    harness
}

/// Whether the box says its range under it, as it does for a value it refuses.
fn says_its_range(harness: &Harness<'_, Bench>) -> bool {
    [" to ", "more than", "or more", "up to"]
        .iter()
        .any(|words| {
            harness.query_all_by_label_contains(words).any(|node| {
                let node = node.accesskit_node();
                let said = node.label().or_else(|| node.value()).unwrap_or_default();
                said.ends_with(" GB") && !said.starts_with("Reset")
            })
        })
}

/// A number box compares what is typed with its ends, and keeps it, in one
/// representation, the schema's decimals shown through the factor, and one rounding,
/// the store's: for factors 1, 4 and 100 and 0 to 2 decimals kept, a value at the
/// maximum (0.7, which no `f32` holds) and the minimum is kept, one a kept step past
/// either is refused, saying the range; with an `above` of 0 in place of the minimum,
/// one step over it is kept, and 0, or a value that rounds to it, is refused.
#[test]
fn a_number_box_takes_its_ends_in_one_representation() {
    let words = Translator::new(Locale::EnGb);
    for factor in [1.0f32, 4.0, 100.0] {
        for decimals in 0..=2u32 {
            let unit = 10f64.powi(-(decimals as i32));
            let (min, max) = (3.0 * unit, if decimals == 0 { 7.0 } else { 0.7 });
            let number = |min: Option<f64>, above: Option<f32>| apertrust_base::settings::Number {
                min: min.map(|min| min as f32),
                max: Some(max as f32),
                above,
                step: Some(unit as f32),
                decimals: Some(decimals),
                unit: Some("gb"),
                factor: Some(factor),
            };
            let bounded = number(Some(min), None);
            let above = number(None, Some(0.0));
            // Each case: the number, the value kept that is typed as it shows, how
            // many decimals more it is typed with, and whether it is kept.
            let cases = [
                (bounded, max, 0, true),
                (bounded, max + unit, 0, false),
                (bounded, min, 0, true),
                (bounded, min - unit, 0, false),
                (above, unit, 0, true),
                (above, 0.0, 0, false),
                (above, 0.4 * unit, 2, false),
            ];
            for (number, value, more, kept) in cases {
                let shown_with = shown_decimals(&number) + more;
                let typed = words.format_number(value * f64::from(factor), shown_with, false);
                let harness = typed_into_the_limit(number, &typed);
                let said = format!("{factor} with {decimals}: {typed}");
                let changes = &harness.state().changes;
                if kept {
                    let value = if decimals == 0 {
                        Value::Integer(value.round() as i64)
                    } else {
                        Value::Float((value / unit).round() * unit)
                    };
                    let value = match value {
                        Value::Float(v) => Value::Float((v * 1e6).round() / 1e6),
                        other => other,
                    };
                    assert_eq!(changes, &[Change::Set("cache.limit", value)], "{said}");
                    assert!(!says_its_range(&harness), "{said}");
                } else {
                    assert!(changes.is_empty(), "{said}: {changes:?}");
                    assert!(says_its_range(&harness), "{said}");
                }
            }
        }
    }
}

/// Escape in Find a setting clears it and leaves it the focus, so what is typed next
/// finds again; Escape in a field being typed in is the field's, putting its value back
/// and leaving Find a setting as it was, until Escape comes from no field.
#[test]
fn escape_in_a_field_is_the_field_s_own() {
    for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
        let keeper = Keeper::nowhere().0;
        let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, "Find a setting")
            .type_text("Theme");
        harness.run();
        assert_eq!(harness.state().content.query, "Theme", "{os:?}");
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(harness.state().content.query, "", "{os:?}");
        let field = harness.get_by_role_and_label(Role::TextInput, "Find a setting");
        assert!(field.accesskit_node().is_focused(), "{os:?}");
        field.type_text("Interface");
        harness.run();
        assert_eq!(harness.state().content.query, "Interface", "{os:?}");
        // The interface's size typed in, then put back by Escape.
        let track = harness
            .get_by_role_and_label(Role::Slider, "Interface size")
            .rect();
        harness.run_steps(30);
        press(
            &mut harness,
            pos2(track.right() + 30.0, track.center().y),
            PointerButton::Primary,
        );
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, "Interface size, in %")
            .type_text("125");
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(harness.state().content.query, "Interface", "{os:?}");
        assert!(harness.state().changes.is_empty(), "{os:?}");
        assert_eq!(harness.state().closes, 0, "{os:?}");
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(harness.state().content.query, "", "{os:?}");
        assert_eq!(harness.state().closes, 0, "{os:?}");
    }
}

/// A value typed and left by choosing another page is kept, as leaving it on its own
/// page keeps it: a slider's field and a number box, the page chosen by the pointer or
/// by a screen reader's click, which moves no focus.
#[test]
fn a_value_typed_is_kept_as_another_page_is_chosen() {
    let cases = [
        (
            Page::General,
            "Interface size, in %",
            "125",
            Change::Set("scale", 1.25.into()),
        ),
        (
            Page::Storage,
            "Cache limit, in GB",
            "8",
            Change::Set("cache.limit", 8.0.into()),
        ),
    ];
    for ((page, field, typed, kept), screen_reader) in cases
        .into_iter()
        .flat_map(|case| [(case.clone(), false), (case, true)])
    {
        let mut harness = dialog();
        harness.state_mut().content.page = page;
        harness.run();
        if page == Page::General {
            let track = harness
                .get_by_role_and_label(Role::Slider, "Interface size")
                .rect();
            harness.run_steps(30);
            press(
                &mut harness,
                pos2(track.right() + 30.0, track.center().y),
                PointerButton::Primary,
            );
            harness.run();
        } else {
            harness
                .get_by_role_and_label(Role::TextInput, field)
                .focus();
            harness.run();
        }
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .type_text(typed);
        harness.run();
        assert!(harness.state().changes.is_empty(), "{field}");
        let tab = harness.get_by_role_and_label(Role::Tab, "Photos");
        if screen_reader {
            let (target_node, target_tree) = tab.accesskit_node().locate();
            harness.event(Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_node,
                    target_tree,
                    action: egui::accesskit::Action::Click,
                    data: None,
                },
            ));
        } else {
            let photos = tab.rect().center();
            harness.hover_at(photos);
            press(&mut harness, photos, PointerButton::Primary);
        }
        harness.run_steps(12);
        let said = format!("{field}, a screen reader's: {screen_reader}");
        let page = Change::Set("settings_window.page", "photos".into());
        assert_eq!(harness.state().changes, [kept, page], "{said}");
        assert_eq!(harness.state().content.page, Page::Photos, "{said}");
    }
}

/// The dialog on Windows over `keeper`'s settings, Processing shown with its graphics
/// cards listed.
fn windows(keeper: &Keeper) -> Harness<'static, Bench> {
    let mut harness = dialog_on(
        keeper,
        Builtin::Dark,
        Locale::EnGb,
        OperatingSystem::Windows,
    );
    processing(&mut harness);
    harness
}

/// The software adapter in use, `chosen` or fallen back to.
fn software_in_use(chosen: bool) -> hardware::InUse {
    hardware::InUse {
        name: WARP.to_owned(),
        backend: eframe::egui_wgpu::wgpu::Backend::Dx12,
        software: true,
        chosen,
        description: String::new(),
    }
}

/// The graphics card box's value and description, as screen readers hear them.
fn card_box(harness: &Harness<'_, Bench>) -> (String, Option<String>, bool) {
    let node = harness.get_by_role_and_label(Role::ComboBox, "Graphics card");
    let node = node.accesskit_node();
    let value = node.value().unwrap_or_default();
    (value, node.description(), node.is_disabled())
}

/// The open list's items: each one's words, whether it is disabled and whether checked.
fn items(harness: &Harness<'_, Bench>) -> Vec<(String, bool, bool)> {
    harness
        .get_all_by_role(Role::MenuItemCheckBox)
        .map(|node| {
            let node = node.accesskit_node();
            let checked = node.toggled() == Some(Toggled::True);
            (
                node.label().unwrap_or_default(),
                node.is_disabled(),
                checked,
            )
        })
        .collect()
}

/// Opens the list of the choice `name` and chooses `item`.
fn choose(harness: &mut Harness<'_, Bench>, name: &str, item: &str) {
    harness.get_by_role_and_label(Role::ComboBox, name).click();
    harness.run();
    harness.get_by_label(item).click();
    harness.run();
}

use crate::testing::hardware::{M4, RADEON, RTX, WARP};

const CPU_ITEM: &str = "CPU (no graphics card), slow";

/// Automatic first, saying what it picks, the cards in Automatic's order, a separator
/// and CPU; choosing a card stores its name, CPU `cpu`, and Automatic resets the
/// setting. The box's value is its whole text, its description the row's note, and the
/// software adapter's own name is never shown (decision 82).
#[test]
fn the_graphics_card_is_a_list_of_the_cards_the_api_finds() {
    let mut harness = windows(&Keeper::nowhere().0);
    let automatic = "Automatic".to_owned();
    let after_restart = Some("after a restart".to_owned());
    assert_eq!(
        card_box(&harness),
        (automatic.clone(), after_restart, false)
    );
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics card")
        .click();
    harness.run();
    let listed = [
        (automatic.as_str(), false, true),
        (RTX, false, false),
        (RADEON, false, false),
        (CPU_ITEM, false, false),
    ]
    .map(|(words, disabled, checked)| (words.to_owned(), disabled, checked));
    assert_eq!(items(&harness), listed);
    assert_eq!(harness.get_all_by_role(Role::Splitter).count(), 1);
    assert!(harness.query_by_label(WARP).is_none());
    harness.get_by_label(RADEON).click();
    harness.run();
    let set = |value: &str| Change::Set("engine.adapter", value.into());
    assert_eq!(harness.state().changes, [set(RADEON)]);
    assert!(dotted(&harness, "Graphics card"));
    assert_eq!(card_box(&harness).0, RADEON);
    choose(&mut harness, "Graphics card", CPU_ITEM);
    assert_eq!(harness.state().changes.last(), Some(&set("cpu")));
    assert_eq!(card_box(&harness).0, CPU_ITEM);
    choose(&mut harness, "Graphics card", &automatic);
    let reset = Change::Reset("engine.adapter");
    assert_eq!(harness.state().changes.last(), Some(&reset));
    assert!(!dotted(&harness, "Graphics card"));
}

/// Where the API has no software adapter, CPU is disabled, saying so: Vulkan on Linux
/// without lavapipe; the Mac never lists it.
#[test]
fn cpu_is_disabled_where_the_api_has_none_and_the_mac_lists_no_cpu() {
    let keeper = Keeper::nowhere().0;
    let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, OperatingSystem::Nix);
    processing(&mut harness);
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics card")
        .click();
    harness.run();
    let cpu = items(&harness).pop().expect("an item");
    assert_eq!(cpu, (CPU_ITEM.to_owned(), true, false));
    harness.get_by_label(CPU_ITEM).hover();
    harness.run_steps(10);
    harness.get_by_label("Not found with Vulkan");

    let mut harness = dialog();
    processing(&mut harness);
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics card")
        .click();
    harness.run();
    let automatic = "Automatic".to_owned();
    let listed = [(automatic, false, true), (M4.to_owned(), false, false)];
    assert_eq!(items(&harness), listed);
    assert_eq!(harness.query_all_by_role(Role::Splitter).count(), 0);
}

/// A stored card this computer does not have is kept, opening Settings writes nothing,
/// and the row says Automatic is used, in the box's description too; the list holds it,
/// disabled and checked. A reset clears it.
#[test]
fn a_card_not_found_is_kept_and_said_so() {
    let gone = "NVIDIA GeForce RTX 4090";
    let mut harness = windows(&keeper_with("engine.adapter", gone));
    let said = "Graphics card not found: Automatic used";
    harness.get_by_label(said);
    assert_eq!(card_box(&harness), (gone.into(), Some(said.into()), false));
    assert!(harness.query_all_by_label("after a restart").count() > 0);
    assert!(dotted(&harness, "Graphics card"));
    assert!(harness.state().changes.is_empty());
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics card")
        .click();
    harness.run();
    assert!(items(&harness).contains(&(gone.to_owned(), true, true)));
    harness.key_press(Key::Escape);
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Label, "Graphics card")
        .rect()
        .center();
    double_click(&mut harness, at);
    let reset = Change::Reset("engine.adapter");
    assert_eq!(harness.state().changes, [reset]);
    assert!(harness.query_by_label(said).is_none());
}

/// A card found with the API the row had that the new API lacks goes back to
/// Automatic, saying so once on the card's row: both changes kept, in one frame where
/// the new API was listed before. A card found with neither API stays.
#[test]
fn an_api_change_drops_a_card_the_new_api_lacks() {
    let mut harness = windows(&keeper_with("engine.adapter", "cpu"));
    // The API row's Automatic is plain: the In use line says what runs.
    let api = harness.get_by_role_and_label(Role::ComboBox, "Graphics API");
    let api = api.accesskit_node().value();
    assert_eq!(api.as_deref(), Some("Automatic"));
    choose(&mut harness, "Graphics API", "Vulkan");
    listed(&mut harness);
    let backend = |value: &str| Change::Set("engine.backend", value.into());
    let reset = Change::Reset("engine.adapter");
    assert_eq!(harness.state().changes, [backend("vulkan"), reset.clone()]);
    let said = "CPU isn’t available with Vulkan: set to Automatic";
    let note = harness.get_by_label(said);
    let polite = egui::accesskit::Live::Polite;
    assert_eq!(note.accesskit_node().data().live(), Some(polite));
    assert_eq!(card_box(&harness).1.as_deref(), Some(said));
    // Back on Automatic it goes; CPU again, then Vulkan, listed already: one frame.
    choose(&mut harness, "Graphics API", "Automatic");
    assert!(harness.query_by_label(said).is_none());
    choose(&mut harness, "Graphics card", CPU_ITEM);
    choose(&mut harness, "Graphics API", "Vulkan");
    let last = harness.state().frames.last().cloned();
    assert_eq!(last, Some(vec![backend("vulkan"), reset]));
    harness.get_by_label(said);
    // Another page shown, and it goes.
    harness.get_by_role_and_label(Role::Tab, "Storage").click();
    harness.run();
    processing(&mut harness);
    assert!(harness.query_by_label(said).is_none());

    // A card found with neither API is not this rule's.
    let gone = "NVIDIA GeForce RTX 4090";
    let mut harness = windows(&keeper_with("engine.adapter", gone));
    choose(&mut harness, "Graphics API", "Vulkan");
    listed(&mut harness);
    assert_eq!(harness.state().changes, [backend("vulkan")]);
    harness.get_by_label("Graphics card not found: Automatic used");
}

/// A card `--conf` holds for this run stays as it is through an API change, its row
/// saying so and nothing else.
#[test]
fn an_api_change_leaves_a_card_held_by_conf() {
    let conf = ["engine.adapter=cpu".to_owned()];
    let (keeper, _) = Keeper::open_in(None, &settings::overrides(&conf).expect("read"));
    let mut harness = windows(&keeper);
    choose(&mut harness, "Graphics API", "Vulkan");
    listed(&mut harness);
    let backend = Change::Set("engine.backend", "vulkan".into());
    assert_eq!(harness.state().changes, [backend]);
    let label = harness.get_by_role_and_label(Role::Label, "Graphics card");
    let said = label.accesskit_node().description();
    assert_eq!(said.as_deref(), Some("Set by --conf for this run"));
    assert!(harness.query_by_label_contains("isn’t available").is_none());
    assert_eq!(card_box(&harness).0, CPU_ITEM);
}

/// An API changed before the old one's listing is in: the card is decided once both are
/// in, gone where the new API lacks it; and another page shown meanwhile says nothing
/// as the person comes back.
#[test]
fn an_api_change_before_the_old_listing_is_in_waits_for_it() {
    let os = OperatingSystem::Windows;
    let keeper = keeper_with("engine.adapter", "cpu");
    let mut harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
    harness
        .get_by_role_and_label(Role::Tab, "Processing")
        .click();
    harness.run();
    choose(&mut harness, "Graphics API", "Vulkan");
    listed_for(&mut harness, Backend::Vulkan);
    let backend = |value: &str| Change::Set("engine.backend", value.into());
    assert!(
        !harness
            .state()
            .changes
            .contains(&Change::Reset("engine.adapter"))
    );
    listed(&mut harness);
    let reset = Change::Reset("engine.adapter");
    assert_eq!(harness.state().changes.last(), Some(&reset));
    assert!(harness.state().changes.contains(&backend("vulkan")));
    harness.get_by_label("CPU isn’t available with Vulkan: set to Automatic");

    // Left for another page before the new API's listing is in: nothing is said after.
    let mut harness = windows(&keeper);
    choose(&mut harness, "Graphics API", "Vulkan");
    harness.get_by_role_and_label(Role::Tab, "Storage").click();
    harness.run();
    listed(&mut harness);
    harness
        .get_by_role_and_label(Role::Tab, "Processing")
        .click();
    harness.run();
    listed(&mut harness);
    assert!(harness.query_by_label_contains("isn’t available").is_none());
    let reset = Change::Reset("engine.adapter");
    assert!(!harness.state().changes.contains(&reset));
}

/// A search that takes Processing's section from the list, its tab still chosen, says
/// nothing of a card the API change left out: the listing coming in resets nothing.
#[test]
fn a_search_that_hides_processing_cancels_the_card_reset() {
    let mut harness = windows(&keeper_with("engine.adapter", "cpu"));
    choose(&mut harness, "Graphics API", "Vulkan");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, "Find a setting");
    field.type_text("Cache limit");
    harness.run();
    assert_eq!(harness.state().content.page, Page::Processing);
    listed(&mut harness);
    let reset = Change::Reset("engine.adapter");
    assert!(!harness.state().changes.contains(&reset));
}

/// Processing's tab pressed again after an API change, its page still the one chosen,
/// leaves the card's reset to come: the listing coming in still resets the card.
#[test]
fn choosing_processing_again_keeps_the_card_reset() {
    let mut harness = windows(&keeper_with("engine.adapter", "cpu"));
    choose(&mut harness, "Graphics API", "Vulkan");
    harness
        .get_by_role_and_label(Role::Tab, "Processing")
        .click();
    harness.run();
    listed(&mut harness);
    let reset = Change::Reset("engine.adapter");
    assert_eq!(harness.state().changes.last(), Some(&reset));
    harness.get_by_label("CPU isn’t available with Vulkan: set to Automatic");
}

/// Lets `api`'s listing answer, and the dialog take it, others still under way.
fn listed_for(harness: &mut Harness<'_, Bench>, api: Backend) {
    if let Some(permits) = &harness.state().permits {
        permits.give(api);
    }
    harness.state().content.hardware.wait_for(api);
    harness.run();
}

/// While the cards are listed the box is disabled, showing the stored choice; it says
/// it is looking only after 0.3 seconds, so a quick listing flashes nothing.
#[test]
fn listing_says_so_only_after_a_moment() {
    let os = OperatingSystem::Windows;
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    let mut running = crate::testing::hardware::running(os);
    running.lister = Some(hardware::Lister::new(move |api| {
        let _ = gate.lock().expect("one listing at a time").recv();
        Ok(crate::testing::hardware::listed(os, api))
    }));
    let keeper = Keeper::nowhere().0;
    let mut harness = dialog_with(&keeper, Builtin::Dark, Locale::EnGb, os, running);
    let looking = "Looking for graphics cards…";
    let after_restart = Some("after a restart".to_owned());
    assert_eq!(
        card_box(&harness),
        ("Automatic".into(), after_restart, true)
    );
    assert!(harness.query_by_label(looking).is_none());
    harness.run_steps(10);
    assert!(harness.query_by_label(looking).is_none());
    harness.run_steps(20);
    harness.get_by_label(looking);
    assert_eq!(card_box(&harness).1.as_deref(), Some(looking));
    release.send(()).expect("the listing waits");
    listed(&mut harness);
    assert!(harness.query_by_label(looking).is_none());
    assert!(!card_box(&harness).2);
}

/// A helper that fails says the cards could not be listed and keeps the stored card; an
/// API that finds none says so under the API's row.
#[test]
fn a_listing_that_fails_or_finds_nothing_says_so() {
    let os = OperatingSystem::Windows;
    let mut running = crate::testing::hardware::running(os);
    running.lister = Some(hardware::Lister::new(move |api| match api {
        Backend::Auto => Err(hardware::Failure::Crashed("exit code: 3".into())),
        _ => Ok(Vec::new()),
    }));
    let keeper = keeper_with("engine.adapter", RADEON);
    let mut harness = dialog_with(&keeper, Builtin::Dark, Locale::EnGb, os, running);
    processing(&mut harness);
    harness.get_by_label("The graphics cards could not be listed");
    assert_eq!(card_box(&harness).0, RADEON);
    choose(&mut harness, "Graphics API", "Vulkan");
    listed(&mut harness);
    harness.get_by_label("No graphics card found with Vulkan: Automatic used");
    let set = Change::Set("engine.backend", "vulkan".into());
    assert_eq!(harness.state().changes, [set]);
}

/// The In use line says what the engine opened, CPU for the software adapter, never
/// its own name, warning that the processor renders, with the driver advice where
/// Automatic fell to it.
#[test]
fn the_in_use_line_says_what_runs_and_warns_of_the_processor() {
    let harness = windows(&Keeper::nowhere().0);
    harness.get_by_role_and_label(Role::Label, "In use");
    harness.get_by_role_and_label(Role::Label, &format!("{RTX}, Vulkan"));
    let software = "No graphics card in use: Apertrust renders on the processor, which \
                    is slower";
    assert!(harness.query_by_label(software).is_none());
    let advice = "Updating the graphics driver may help";
    for chosen in [false, true] {
        let os = OperatingSystem::Windows;
        let mut running = crate::testing::hardware::running(os);
        running.in_use = Some(software_in_use(chosen));
        let keeper = Keeper::nowhere().0;
        let mut harness = dialog_with(&keeper, Builtin::Dark, Locale::EnGb, os, running);
        processing(&mut harness);
        let value = harness.get_by_role_and_label(Role::Label, "CPU, Direct3D 12");
        let note = if chosen {
            software.to_owned()
        } else {
            format!("{software}\n{advice}")
        };
        let described = value.accesskit_node().description();
        assert_eq!(described.as_deref(), Some(note.as_str()), "{chosen}");
        harness.get_by_label(&note);
        assert!(harness.query_by_label(WARP).is_none());
    }
}

/// The dialog on Windows over `keeper`'s settings, as a run that started with
/// `started`'s, Processing shown with its graphics cards listed.
fn started_with(keeper: &Keeper, started: &Keeper) -> Harness<'static, Bench> {
    let os = OperatingSystem::Windows;
    let mut running = crate::testing::hardware::running(os);
    running.started = hardware::Started::of(settings::shown(), |s| started.value(s));
    let mut harness = dialog_with(keeper, Builtin::Dark, Locale::EnGb, os, running);
    processing(&mut harness);
    harness
}

const WAITING: &str = "Your choice applies when Apertrust restarts";

/// The waiting line shows while a setting that applies after a restart has a value
/// other than this run's, compared by value, and goes as it comes back; Restart now
/// asks the app for the restart. The words are a label in a polite live region, the
/// button named Restart now and described by them, after the last row in Tab's order.
#[test]
fn the_waiting_line_shows_while_a_choice_waits_for_a_restart() {
    let keeper = Keeper::nowhere().0;
    let mut harness = started_with(&keeper, &keeper);
    assert!(harness.query_by_label(WAITING).is_none());
    choose(&mut harness, "Graphics card", RADEON);
    harness.run();
    let said = harness.get_by_role_and_label(Role::Label, WAITING);
    let polite = egui::accesskit::Live::Polite;
    assert_eq!(said.accesskit_node().data().live(), Some(polite));
    let button = harness.get_by_role_and_label(Role::Button, "Restart now");
    let described = button.accesskit_node().description();
    assert_eq!(described.as_deref(), Some(WAITING));
    // Below the In use line, the button after the words.
    let in_use = harness.get_by_role_and_label(Role::Label, "In use").rect();
    assert!(said.rect().top() > in_use.bottom());
    assert!(button.rect().left() > said.rect().right());
    // Back to the value it started with, Automatic, and it goes.
    choose(&mut harness, "Graphics card", "Automatic");
    harness.run();
    assert!(harness.query_by_label(WAITING).is_none());
    // Tab reaches Restart now after the last row, Graphics API on Windows.
    choose(&mut harness, "Graphics card", RADEON);
    harness.get_by_label(WAITING);
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics API")
        .focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, "Restart now");
    assert!(button.accesskit_node().is_focused());
    assert_eq!(harness.state().restarts, 0);
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().restarts, 1);
    // Settings started with the card it holds now wait for nothing.
    let radeon = keeper_with("engine.adapter", RADEON);
    let harness = started_with(&radeon, &radeon);
    assert!(harness.query_by_label(WAITING).is_none());
    // A run that hands no values waits for nothing either.
    let harness = windows(&radeon);
    assert!(harness.query_by_label(WAITING).is_none());
}

// How it looks.

/// A card chosen and waiting for a restart, on Windows: the waiting line and Restart now
/// under the In use line.
#[test]
fn the_waiting_line_in_the_dark_theme() {
    let started = Keeper::nowhere().0;
    let mut harness = started_with(&keeper_with("engine.adapter", RADEON), &started);
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-restart-waiting-dark");
}

/// Photos' Ratings and labels, two notes given: each row's glyph, star or dot, before
/// its words, the notes in their fields and Add a note in the others.
#[test]
fn the_photos_page_in_both_themes() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "settings-photos-dark"),
        (Builtin::Light, "settings-photos-light"),
    ] {
        let mut harness = dialog_of(&noted(), which);
        harness.get_by_role_and_label(Role::Tab, "Photos").click();
        harness.event(Event::PointerGone);
        harness.run();
        fitted(&mut harness).snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// Import's Folders group, its two pattern fields at their defaults, its Cards group,
/// When a card is connected at Mark Import, and its Window group, Open Import at In a
/// separate window, in both themes and the pseudo-locale, whose longer words show what a
/// label leaves.
#[test]
fn the_import_page_in_both_themes_and_the_pseudo_locale() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, locale, name) in [
        (Builtin::Dark, Locale::EnGb, "settings-import-dark"),
        (Builtin::Light, Locale::EnGb, "settings-import-light"),
        (Builtin::Dark, Locale::Pseudo, "settings-import-pseudo"),
    ] {
        let mut harness = dialog_in(&Keeper::nowhere().0, which, locale);
        harness.state_mut().content.page = Page::Import;
        harness.event(Event::PointerGone);
        harness.run();
        fitted(&mut harness).snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

#[test]
fn the_general_page_in_the_dark_theme() {
    let mut harness = dialog();
    let ask = "Ask before overwriting an exported file";
    harness.get_by_role_and_label(Role::Switch, ask).click();
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-general-dark");
}

#[test]
fn the_processing_page_in_the_dark_theme() {
    let mut harness = dialog();
    processing(&mut harness);
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-processing-dark");
}

/// The graphics card's list open on Windows: Automatic with what it picks, the cards,
/// a separator and CPU.
#[test]
fn the_graphics_card_list_open_on_windows_in_the_dark_theme() {
    let mut harness = windows(&Keeper::nowhere().0);
    harness
        .get_by_role_and_label(Role::ComboBox, "Graphics card")
        .click();
    harness.run();
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-graphics-card-list-dark");
}

/// A card the computer does not have, and the processor in use, each in the warning
/// colour.
#[test]
fn a_card_not_found_and_the_processor_in_use_in_the_dark_theme() {
    let keeper = keeper_with("engine.adapter", "NVIDIA GeForce RTX 4090");
    let os = OperatingSystem::Windows;
    let mut running = crate::testing::hardware::running(os);
    running.in_use = Some(software_in_use(false));
    let mut harness = dialog_with(&keeper, Builtin::Dark, Locale::EnGb, os, running);
    processing(&mut harness);
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-graphics-card-warnings-dark");
}

/// Storage: its folders, the cache's three rows from the schema at their defaults, and
/// what the cache holds, as the session answered.
#[test]
fn the_storage_page_in_the_dark_theme() {
    let mut harness = dialog();
    harness.state_mut().content.storage = crate::testing::storage::sample();
    harness.get_by_role_and_label(Role::Tab, "Storage").click();
    harness.event(Event::PointerGone);
    harness.run();
    fitted(&mut harness).snapshot("settings-storage-dark");
}

/// Interface's Touch chosen shows in the dialog's own window at once, as a theme does
/// (decision 94), and goes to the app as the setting's change.
#[test]
fn touch_chosen_sets_the_dialog_s_own_mode() {
    let mut harness = dialog();
    assert_eq!(
        apertrust_ui::mode(&harness.ctx),
        apertrust_ui::Mode::Standard
    );
    harness.get_by_label("Touch").click();
    // Touch's rows make the page taller than the dialog: its scroll bar fades in over the
    // frames after.
    harness.run_steps(12);
    assert_eq!(
        harness.state().changes.last(),
        Some(&Change::Set("interface.mode", "touch".into()))
    );
    assert_eq!(apertrust_ui::mode(&harness.ctx), apertrust_ui::Mode::Touch);
}

/// The colour the text `text` is drawn in, where it is drawn once.
fn colour_of(harness: &Harness<'_, Bench>, text: &str) -> egui::Color32 {
    let colours: Vec<egui::Color32> = (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == text => {
                let colour = shape.galley.job.sections.first().map(|s| s.format.color);
                // A name laid out with no colour is painted in the shape's fallback.
                colour.map(|colour| match colour == egui::Color32::PLACEHOLDER {
                    true => shape.fallback_color,
                    false => colour,
                })
            }
            _ => None,
        })
        .collect();
    // A page's own title in the list is drawn in the same words, after its tab.
    assert!(!colours.is_empty(), "{text} drawn: {colours:?}");
    colours[0]
}

/// Whether a plate in `fill` is drawn under `point`.
fn plate_under(harness: &Harness<'_, Bench>, fill: egui::Color32, point: egui::Pos2) -> bool {
    (harness.output().shapes.iter()).any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(plate)
            if plate.fill == fill && plate.rect.contains(point))
    })
}

/// The rectangle of the node `role` named `name`.
fn rect_of(harness: &Harness<'_, Bench>, role: Role, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(role, name).rect()
}

/// The labels of the rows drawn, the group titles too, among `words`.
fn labels_among(harness: &Harness<'_, Bench>, words: &[&str]) -> Vec<String> {
    (harness.get_all_by_role(Role::Label))
        .filter_map(|node| node.accesskit_node().value())
        .filter(|name| words.contains(&name.as_str()))
        .collect()
}

/// The role of the node with the keyboard focus, if any.
fn focus_role(harness: &Harness<'_, Bench>) -> Option<Role> {
    let nodes = harness.query_all(egui_kittest::kittest::By::new().predicate(|_| true));
    nodes
        .map(|node| node.accesskit_node())
        .find(|node| node.is_focused())
        .map(|node| node.role())
}

/// Whether the node `role` named `name` has the keyboard focus.
fn focused(harness: &Harness<'_, Bench>, role: Role, name: &str) -> bool {
    let node = harness.get_by_role_and_label(role, name);
    node.accesskit_node().is_focused()
}

/// The toolbar: a tab a page across the top, its icon above its name, the one shown in
/// the accent on a `raised` plate and the others in the text colour, the pages with
/// nothing yet dimmed; choosing another moves them.
#[test]
fn the_toolbar_marks_the_page_shown_in_the_accent_on_a_plate() {
    let mut harness = dialog();
    let t = theme(&harness.ctx);
    let (general, import) = (
        rect_of(&harness, Role::Tab, "General"),
        rect_of(&harness, Role::Tab, "Import"),
    );
    assert_eq!(colour_of(&harness, "General"), t.colors.accent_text);
    assert_eq!(colour_of(&harness, "Import"), t.colors.text);
    assert_eq!(colour_of(&harness, "Shortcuts"), t.colors.text_disabled);
    assert!(plate_under(&harness, t.colors.raised, general.center()));
    assert!(!plate_under(&harness, t.colors.raised, import.center()));
    // One after another across the top, level, above the first group's title.
    assert_eq!(general.top(), import.top());
    assert!(general.right() <= import.left());
    let titles = harness.query_all_by_role_and_label(Role::Label, "Interface");
    let title = (titles.map(|node| node.rect().min.y)).fold(f32::MAX, f32::min);
    assert!(general.bottom() <= title);
    // The icon above the name: the name is drawn in the tab's lower half.
    let name = (harness.output().shapes.iter())
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "General" => Some(text.pos),
            _ => None,
        })
        .expect("the name drawn");
    assert!(name.y > general.center().y, "{name:?} in {general:?}");
    harness.get_by_role_and_label(Role::Tab, "Import").click();
    harness.run();
    assert_eq!(colour_of(&harness, "Import"), t.colors.accent_text);
    assert_eq!(colour_of(&harness, "General"), t.colors.text);
    assert!(plate_under(&harness, t.colors.raised, import.center()));
    assert!(!plate_under(&harness, t.colors.raised, general.center()));
}

/// The tabs take the toolbar's whole width, as wide as their names and 60 points at least,
/// every one as high as the tallest, in English and in Polish, whose "Skróty klawiszowe"
/// wraps onto a second line, making the toolbar a line higher, and whose "Przechowywanie"
/// widens its tab; the last tab ends inside the dialog.
#[test]
fn the_tabs_are_as_wide_as_their_names_and_as_high_as_the_tallest() {
    let keeper = Keeper::nowhere().0;
    let en = dialog_in(&keeper, Builtin::Dark, Locale::EnGb);
    let pl = dialog_in(&keeper, Builtin::Dark, Locale::Pl);
    let tabs = |harness: &Harness<'_, Bench>| -> Vec<egui::Rect> {
        harness
            .query_all_by_role(Role::Tab)
            .map(|tab| tab.rect())
            .collect()
    };
    let (en_tabs, pl_tabs) = (tabs(&en), tabs(&pl));
    assert_eq!(en_tabs.len(), Page::ALL.len());
    assert_eq!(pl_tabs.len(), Page::ALL.len());
    for (name, tabs) in [("English", &en_tabs), ("Polish", &pl_tabs)] {
        assert!(
            tabs.iter()
                .all(|t| t.width() >= apertrust_ui::components::settings::LEAST)
        );
        assert!(
            tabs.iter().all(|t| t.height() == tabs[0].height()),
            "{name}"
        );
        let last = tabs.last().expect("a tab");
        assert!(last.right() <= WIDTH, "{name}: {last:?}");
    }
    // Two lines in Polish, one in English.
    let line = Theme::default().text.small;
    assert!(pl_tabs[0].height() > en_tabs[0].height() + line);
    let shortcuts = rect_of(&pl, Role::Tab, "Skróty klawiszowe");
    let storage = rect_of(&pl, Role::Tab, "Przechowywanie");
    let wrap = apertrust_ui::components::settings::WRAP;
    assert!(shortcuts.width() <= wrap + 20.0, "{shortcuts:?}");
    assert!(storage.width() > wrap + 20.0, "{storage:?}");
    // The toolbar is the dialog's whole width, none of it Find a setting's.
    let list = rect_of(&en, Role::TabList, "Pages");
    assert!(
        list.width() >= WIDTH - 2.0 * Theme::default().spacing.m,
        "{list:?}"
    );
}

/// A page's groups are stacked under their titles in the schema's order, the rows of each
/// under its own: General's four, with no tabs of groups.
#[test]
fn a_page_shows_its_groups_stacked_under_their_titles() {
    let harness = dialog();
    let words = [
        "Interface",
        "Theme",
        "Language",
        "Toolbar labels",
        "Start",
        "Reopen what was open last",
        "Confirmations",
        "Ask before overwriting an exported file",
        "Ask before discarding a photo’s history",
        "Diagnostics",
        "Keep a log of this session",
    ];
    let shown = labels_among(&harness, &words);
    let first = ["Interface", "Theme", "Language"];
    assert_eq!(shown[..3], first);
    let titles: Vec<&String> = shown
        .iter()
        .filter(|w| ["Interface", "Start", "Confirmations", "Diagnostics"].contains(&w.as_str()))
        .collect();
    // "Interface" is also the interface mode row's label; the other titles are once each.
    assert_eq!(
        titles,
        [
            "Interface",
            "Interface",
            "Start",
            "Confirmations",
            "Diagnostics"
        ]
    );
    // Each title above its rows: Start's above Reopen's row, below Toolbar labels'.
    let y = |name| rect_of(&harness, Role::Label, name).top();
    assert!(y("Toolbar labels") < y("Start"));
    assert!(y("Start") < y("Reopen what was open last"));
    assert!(y("Reopen what was open last") < y("Confirmations"));
    assert!(y("Confirmations") < y("Ask before overwriting an exported file"));
    assert!(y("Ask before discarding a photo’s history") < y("Diagnostics"));
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, "Groups")
            .is_none()
    );
    assert!(
        harness.query_all_by_role(Role::RadioButton).count() > 0,
        "the rows' own segments"
    );
}

/// Find a setting dims the pages with no match, which are not chosen, and the others stay
/// as they were.
#[test]
fn find_a_setting_dims_the_pages_with_no_match() {
    let mut harness = dialog();
    let t = theme(&harness.ctx);
    // Nothing is dimmed while Find a setting is empty.
    assert_eq!(colour_of(&harness, "Photos"), t.colors.text);
    harness.state_mut().content.query = "keep a log".to_owned();
    harness.run();
    // General holds the match, Photos none; a page that holds nothing yet keeps its own
    // colour. No tab is chosen yet, so General is available, not in the accent.
    assert_eq!(colour_of(&harness, "General"), t.colors.text);
    assert_eq!(colour_of(&harness, "Photos"), t.colors.text_disabled);
    assert_eq!(colour_of(&harness, "Shortcuts"), t.colors.text_disabled);
    // Dimmed, a tab is not chosen, as one that holds nothing yet is not: the page stays.
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    assert_eq!(harness.state().content.page, Page::General);
    // The matches gone, the tabs are as they were.
    harness.state_mut().content.query.clear();
    harness.run();
    assert_eq!(colour_of(&harness, "Import"), t.colors.text);
}

/// While Find a setting holds anything no tab shows as chosen, until one that is available
/// is pressed; clearing the field brings the page back.
#[test]
fn no_tab_is_chosen_while_finding_until_an_available_one_is_pressed() {
    let mut harness = dialog();
    let t = theme(&harness.ctx);
    let selected = |harness: &Harness<'_, Bench>, name| {
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        tab.accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(selected(&harness, "General"));
    assert_eq!(colour_of(&harness, "General"), t.colors.accent_text);
    // "keep a log" is found on General alone, the page chosen.
    harness.state_mut().content.query = "keep a log".to_owned();
    harness.run_steps(3);
    assert!(!selected(&harness, "General"), "none is chosen");
    assert_eq!(colour_of(&harness, "General"), t.colors.text, "available");
    assert_eq!(colour_of(&harness, "Photos"), t.colors.text_disabled);
    // A tab with no match does nothing; one with a match is chosen.
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run_steps(3);
    assert!(!selected(&harness, "Photos"));
    assert!(!selected(&harness, "General"));
    harness.get_by_role_and_label(Role::Tab, "General").click();
    harness.run_steps(3);
    assert!(selected(&harness, "General"));
    assert_eq!(colour_of(&harness, "General"), t.colors.accent_text);
    // Cleared, the page chosen shows as before, and the next search starts with none.
    harness.state_mut().content.query.clear();
    harness.run_steps(3);
    assert!(selected(&harness, "General"));
    harness.state_mut().content.query = "keep a log".to_owned();
    harness.run_steps(3);
    assert!(!selected(&harness, "General"));
}

/// Where Find a setting sits: in the window's frame strip, the title bar's row, left of
/// its close, where the host draws one (Windows and Linux), so the toolbar has the whole
/// width under it, its tabs centred; at the toolbar's end, centred on its tabs, where the
/// window's frame is the system's (the Mac), and where Touch mode's field is too tall for
/// the strip, the tabs clear of it.
#[test]
fn find_a_setting_is_in_the_title_bar_where_the_app_draws_it_and_on_the_toolbar_elsewhere() {
    let keeper = Keeper::nowhere().0;
    let strip = dialog_host::FRAME;
    let find_in =
        |harness: &Harness<'_, Bench>| rect_of(harness, Role::TextInput, "Find a setting");
    // The Mac names its window for the page shown.
    let window_of = |harness: &Harness<'_, Bench>, name| rect_of(harness, Role::Dialog, name);
    // The tabs' row, from the first tab's start to the last's end.
    let tabs_of = |harness: &Harness<'_, Bench>| {
        let tabs = harness.query_all_by_role(Role::Tab).map(|tab| tab.rect());
        tabs.reduce(|a, b| a.union(b)).expect("the tabs")
    };
    // On the toolbar: centred on its tabs, at the window's end, the tabs clear of it.
    let on_the_toolbar = |harness: &Harness<'_, Bench>, find: Rect, dialog: Rect| {
        let tabs = tabs_of(harness);
        assert!(
            (find.center().y - tabs.center().y).abs() < 1.0,
            "centred on the tabs: {find:?} {tabs:?}"
        );
        assert!(
            find.left() > tabs.right(),
            "the tabs clear of it: {find:?} {tabs:?}"
        );
        let gap = dialog.right() - find.right();
        assert!((0.0..=24.0).contains(&gap), "at the end: {gap}");
    };
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let harness = dialog_on(&keeper, Builtin::Dark, Locale::EnGb, os);
        let (find, dialog) = (find_in(&harness), window_of(&harness, "Settings"));
        let close = harness
            .query_all_by_role(Role::Button)
            .last()
            .expect("the close")
            .rect();
        assert!(
            find.bottom() <= dialog.top() + strip,
            "{os:?}: in the strip: {find:?}"
        );
        assert!(
            find.right() < close.left(),
            "{os:?}: left of its close: {find:?} {close:?}"
        );
        assert_eq!(find.width(), FIND_WIDTH);
        // The toolbar starts right under the strip, and is wider than the room Find leaves.
        let list = rect_of(&harness, Role::TabList, "Pages");
        assert!(list.top() >= dialog.top() + strip, "{os:?}: {list:?}");
        assert!(
            list.right() > find.left(),
            "{os:?}: the toolbar runs under it: {list:?}"
        );
        // Its tabs centred in the window.
        let tabs = tabs_of(&harness);
        assert!(
            (tabs.center().x - dialog.center().x).abs() < 1.0,
            "{os:?}: centred: {tabs:?} {dialog:?}"
        );
    }
    // The Mac: at the toolbar's end.
    let harness = dialog_of(&keeper, Builtin::Dark);
    let (find, dialog) = (find_in(&harness), window_of(&harness, "General"));
    on_the_toolbar(&harness, find, dialog);
    // Touch mode's 44-point field is taller than the strip: on the toolbar on Windows too.
    let mut touch = dialog_on(
        &keeper,
        Builtin::Dark,
        Locale::EnGb,
        OperatingSystem::Windows,
    );
    apertrust_ui::set_mode(&touch.ctx, Mode::Touch);
    touch.run();
    let (find, dialog) = (find_in(&touch), window_of(&touch, "Settings"));
    assert!(
        find.top() >= dialog.top() + strip,
        "below the strip: {find:?}"
    );
    on_the_toolbar(&touch, find, dialog);
}

/// Typed in the frame strip, Find a setting finds as it does anywhere: the pages with no
/// match are dimmed and only the matching rows drawn, though the strip is drawn after
/// the rows; Ctrl+F gives it the focus there.
#[test]
fn find_a_setting_in_the_strip_finds_and_takes_ctrl_f() {
    let keeper = Keeper::nowhere().0;
    let mut harness = dialog_on(
        &keeper,
        Builtin::Dark,
        Locale::EnGb,
        OperatingSystem::Windows,
    );
    let t = theme(&harness.ctx);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    assert!(focused(&harness, Role::TextInput, "Find a setting"));
    harness
        .get_by_role_and_label(Role::TextInput, "Find a setting")
        .type_text("theme");
    harness.run();
    assert_eq!(harness.state().content.query, "theme");
    assert_eq!(colour_of(&harness, "Photos"), t.colors.text_disabled);
    assert_eq!(colour_of(&harness, "General"), t.colors.text);
    assert!(drawn(&harness, "Theme"));
}

/// The toolbar is one Tab stop, the page shown: Tab reaches it and the next Tab goes on to
/// the rows; Shift+Tab comes back. ← and → move between the pages that can be chosen,
/// the focus going with the choice, Home and End to the first and the last of them.
#[test]
fn the_toolbar_is_one_tab_stop_and_the_arrows_home_and_end_move_within_it() {
    let keeper = Keeper::nowhere().0;
    // Windows: Find a setting is in the strip, after the rows; the Mac has it first.
    let mut harness = dialog_on(
        &keeper,
        Builtin::Dark,
        Locale::EnGb,
        OperatingSystem::Windows,
    );
    harness.key_press(Key::Tab);
    harness.run();
    assert!(focused(&harness, Role::Tab, "General"));
    // Find a setting is the last stop: back from the first, the focus wraps to it.
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_eq!(focus_role(&harness), Some(Role::TextInput));
    assert!(focused(&harness, Role::TextInput, "Find a setting"));
    harness.key_press(Key::Tab);
    harness.run();
    assert!(focused(&harness, Role::Tab, "General"));
    harness.key_press(Key::Tab);
    harness.run();
    // Past the other tabs, in the rows.
    assert_ne!(focus_role(&harness), Some(Role::Tab));
    assert!(focus_role(&harness).is_some());
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(focused(&harness, Role::Tab, "General"));
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().content.page, Page::Import);
    assert!(focused(&harness, Role::Tab, "Import"));
    // Now Import is the stop.
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(focused(&harness, Role::Tab, "Import"));
    harness.key_press(Key::End);
    harness.run();
    // Storage is the last page that holds rows, past it Shortcuts, Presets and AI.
    assert_eq!(harness.state().content.page, Page::Storage);
    assert!(focused(&harness, Role::Tab, "Storage"));
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(
        harness.state().content.page,
        Page::Storage,
        "stops at the end"
    );
    harness.key_press(Key::Home);
    harness.run();
    assert_eq!(harness.state().content.page, Page::General);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(
        harness.state().content.page,
        Page::General,
        "stops at the start"
    );
    // The Mac: the toolbar is first, then Find a setting at its end.
    let mut mac = dialog();
    mac.key_press(Key::Tab);
    mac.run();
    assert!(focused(&mac, Role::Tab, "General"));
    mac.key_press(Key::Tab);
    mac.run();
    assert!(focused(&mac, Role::TextInput, "Find a setting"));
}

/// Ctrl+Tab shows the next page and Ctrl+Shift+Tab the previous one, from anywhere in the
/// window: a control of the rows, Find a setting; skipping the pages that hold nothing yet
/// and wrapping at the ends.
#[test]
fn ctrl_tab_changes_the_page_from_anywhere_skipping_later_pages_and_wrapping() {
    let mut harness = dialog();
    harness
        .get_by_role_and_label(Role::ComboBox, "Theme")
        .focus();
    harness.run();
    let page = |harness: &Harness<'_, Bench>| harness.state().content.page;
    let ctrl = |harness: &mut Harness<'_, Bench>, shift: bool| {
        let modifiers = if shift {
            Modifiers::CTRL | Modifiers::SHIFT
        } else {
            Modifiers::CTRL
        };
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
    };
    for next in [
        Page::Import,
        Page::Photos,
        Page::Editing,
        Page::Processing,
        Page::Storage,
        // Shortcuts, Presets and AI hold nothing yet.
        Page::General,
    ] {
        ctrl(&mut harness, false);
        assert_eq!(page(&harness), next);
    }
    ctrl(&mut harness, true);
    assert_eq!(
        page(&harness),
        Page::Storage,
        "backwards wraps to the last that holds rows"
    );
    ctrl(&mut harness, true);
    assert_eq!(page(&harness), Page::Processing);
    // From Find a setting too; the page is kept as when it is clicked.
    harness.state_mut().changes.clear();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    assert!(focused(&harness, Role::TextInput, "Find a setting"));
    ctrl(&mut harness, false);
    assert_eq!(page(&harness), Page::Storage);
    assert_eq!(
        harness.state().changes,
        [Change::Set("settings_window.page", "storage".into())]
    );
    // From the toolbar, the focus goes with the page to its tab, the one stop.
    harness.get_by_role_and_label(Role::Tab, "Storage").focus();
    harness.run();
    ctrl(&mut harness, false);
    harness.run();
    assert_eq!(page(&harness), Page::General);
    assert!(focused(&harness, Role::Tab, "General"));
}

/// The window is as high on every page, the tallest it may be, so it never resizes as the
/// page changes: a short page leaves room under its rows.
#[test]
fn the_window_is_as_high_on_every_page() {
    let mut harness = dialog();
    let mut heights = Vec::new();
    for page in ["Editing", "Import", "Photos", "General"] {
        harness.get_by_role_and_label(Role::Tab, page).click();
        harness.run_steps(12);
        heights.push((page, harness.state().size.y));
    }
    for (page, height) in &heights {
        assert!((height - TALLEST).abs() < 1.0, "{page}: {heights:?}");
    }
    // Its width never changes.
    assert_eq!(harness.state().size.x, WIDTH);
}

/// Past the tallest, the screen's height less its margins or 640 points, the rows scroll
/// under the toolbar, which stays where it is.
#[test]
fn past_the_tallest_the_rows_scroll_under_the_toolbar() {
    let mut harness = dialog();
    harness
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .monitor_size = Some(vec2(1440.0, SCREEN_MARGIN + 300.0));
    harness.run();
    let height = |harness: &Harness<'_, Bench>| harness.state().size.y;
    assert!(
        (height(&harness) - 300.0).abs() < 1.0,
        "{}",
        height(&harness)
    );
    let before = (
        rect_of(&harness, Role::Tab, "General"),
        rect_of(&harness, Role::Label, "Theme"),
    );
    harness.hover_at(before.1.center());
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -80.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(30);
    assert!((height(&harness) - 300.0).abs() < 1.0, "still as high");
    assert_eq!(rect_of(&harness, Role::Tab, "General"), before.0);
    let theme = harness.query_by_role_and_label(Role::Label, "Theme");
    assert!(
        theme.is_none_or(|theme| theme.rect().top() < before.1.top() - 20.0),
        "the rows scrolled"
    );
    // A screen with room, or none known, leaves it as high as its rows.
    let mut roomy = dialog_of(&Keeper::nowhere().0, Builtin::Dark);
    roomy
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .monitor_size = Some(vec2(2560.0, 1440.0));
    roomy.run();
    assert!(height(&roomy) > 300.0 && height(&roomy) <= TALLEST);
}

/// With no screen known, 640 points is the tallest: Touch mode's rows on Photos, thirteen
/// of them, fill it, and scroll; with the frame strip the host draws, the whole window,
/// strip included, is as high.
#[test]
fn the_tallest_window_is_640_points() {
    for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
        let mut harness = dialog_on(&Keeper::nowhere().0, Builtin::Dark, Locale::EnGb, os);
        apertrust_ui::set_mode(&harness.ctx, Mode::Touch);
        harness.get_by_role_and_label(Role::Tab, "Photos").click();
        harness.run_steps(12);
        assert!(
            (harness.state().size.y - 640.0).abs() < 1.0,
            "{os:?}: {}",
            harness.state().size.y
        );
    }
}

/// The title is the page's name on the Mac, as a settings window of panes has it, and
/// Settings on Windows and Linux, whatever the page.
#[test]
fn the_title_is_the_page_s_name_on_the_mac_and_settings_elsewhere() {
    for (os, general, photos) in [
        (OperatingSystem::Mac, "General", "Photos"),
        (OperatingSystem::Windows, "Settings", "Settings"),
        (OperatingSystem::Nix, "Settings", "Settings"),
    ] {
        let mut harness = dialog_on(&Keeper::nowhere().0, Builtin::Dark, Locale::EnGb, os);
        let title = |harness: &Harness<'_, Bench>| harness.state().content.title(&harness.ctx);
        assert_eq!(title(&harness), general, "{os:?}");
        harness.get_by_role_and_label(Role::Tab, "Photos").click();
        harness.run();
        assert_eq!(title(&harness), photos, "{os:?}");
    }
}

/// The tabs' plates have as much room above them as below, with Find a setting in the
/// toolbar's row (the Mac) and in the window's frame strip (Windows and Linux).
#[test]
fn the_tabs_plates_have_as_much_room_above_as_below() {
    let t = Theme::builtin(Builtin::Dark);
    for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
        let harness = dialog_on(&Keeper::nowhere().0, Builtin::Dark, Locale::EnGb, os);
        let plate = harness.get_by_role_and_label(Role::Tab, "General").rect();
        // The toolbar starts where the dialog's content does, under the frame strip where
        // the host draws one, and ends where the list's margin above its first heading
        // starts.
        let card = harness.get_by_role(Role::Dialog).rect();
        let strip = if os == OperatingSystem::Mac {
            0.0
        } else {
            dialog_host::FRAME
        };
        let list = harness
            .get_by_role_and_label(Role::Heading, "General")
            .rect();
        let above = plate.top() - card.top() - strip;
        let below = list.top() - t.spacing.l - plate.bottom();
        assert_eq!(above, below, "{os:?}");
        assert_eq!(above, t.spacing.m, "{os:?}");
    }
}

/// Settings in memory as one case of the line at the top has them: the text the file
/// holds, whether it is read-only, and whether each write fails, as on a full disk.
struct Held {
    text: Option<&'static str>,
    read_only: bool,
    full: bool,
}

impl apertrust_base::settings::Storage for Held {
    fn location(&self) -> String {
        "held".to_owned()
    }

    fn read(&self) -> std::io::Result<Option<String>> {
        Ok(self.text.map(str::to_owned))
    }

    fn write(&mut self, _text: &str) -> std::io::Result<()> {
        match self.full {
            true => Err(std::io::Error::other("the disk is full")),
            false => Ok(()),
        }
    }

    fn set_aside(&mut self) -> std::io::Result<String> {
        Err(std::io::Error::other("held has no aside"))
    }

    fn read_only(&self) -> bool {
        self.read_only
    }
}

/// A keeper over `held`, a change written and failed where the disk is full: the line at
/// the top is drawn from what the store says after.
fn keeper_held(held: Held) -> Keeper {
    let full = held.full;
    let (mut keeper, settings) = Keeper::open(Box::new(held));
    if full {
        let start = std::time::Instant::now();
        let settings = keeper.apply(
            &settings,
            "ratings.note.stars_3",
            Some(&"Print candidates".into()),
        );
        keeper.frame(start, &settings);
        keeper.frame(start + apertrust_base::settings::DELAY, &settings);
        // The writer fails on its own thread.
        let waited = std::time::Instant::now();
        while keeper.unsaved().is_none() {
            assert!(
                waited.elapsed() < std::time::Duration::from_secs(5),
                "timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    keeper
}

/// While settings.toml cannot be written the dialog says so in one line above the page,
/// each reason in its words; a writable version-1 file shows none.
#[test]
fn a_line_at_the_top_says_why_changes_will_not_be_saved() {
    let newer = "Changes won't be saved: settings.toml is from a newer Apertrust.";
    let unwritable = "Changes won't be saved: settings.toml can't be written.";
    let version_1 = Some("version = 1\n");
    #[rustfmt::skip]
    let cases = [
        ("a newer file", Held { text: Some("version = 3\n"), read_only: false, full: false }, Some(newer)),
        ("a read-only file", Held { text: version_1, read_only: true, full: false }, Some(unwritable)),
        ("a write that failed", Held { text: version_1, read_only: false, full: true }, Some(unwritable)),
        ("a writable version-1 file", Held { text: version_1, read_only: false, full: false }, None),
        ("no file yet", Held { text: None, read_only: false, full: false }, None),
    ];
    for (name, held, line) in cases {
        let harness = dialog_of(&keeper_held(held), Builtin::Dark);
        for text in [newer, unwritable] {
            let shown = harness.query_by_role_and_label(Role::Label, text).is_some();
            assert_eq!(shown, line == Some(text), "{name}: {text}");
        }
    }
}

/// The app hands the dialog what the writer found while it is open: the line shows as a
/// write fails and goes as one succeeds, above the page's own title.
#[test]
fn the_line_follows_what_the_app_hands_the_open_dialog() {
    let unwritable = "Changes won't be saved: settings.toml can't be written.";
    let mut harness = dialog();
    let line = |harness: &Harness<'_, Bench>| {
        harness
            .query_by_role_and_label(Role::Label, unwritable)
            .map(|node| node.rect())
    };
    assert_eq!(line(&harness), None);
    let handed = Handed::Unsaved(Some(Unsaved::Unwritable));
    assert!(harness.state_mut().content.hand(handed.clone()));
    harness.run();
    let rect = line(&harness).expect("the line");
    let page = harness
        .get_by_role_and_label(Role::Heading, "General")
        .rect();
    assert!(rect.bottom() <= page.top(), "{rect:?} above {page:?}");
    // The same again changes nothing, and the next write that succeeds takes it away.
    assert!(!harness.state_mut().content.hand(handed));
    assert!(harness.state_mut().content.hand(Handed::Unsaved(None)));
    harness.run();
    assert_eq!(line(&harness), None);
}
