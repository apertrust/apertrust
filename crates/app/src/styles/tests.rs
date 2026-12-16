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

use std::fs;

use apertrust_engine::session::{ControlValue, Entry, Event, Mark, ToolState, tool_values};
use apertrust_engine::sidecar;
use apertrust_tools::{RETIRED, TOOLS};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::Role;
use egui::os::OperatingSystem;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::testing::mirror::{mirror, photo, report, scratch};

/// The built-in tool `id`.
fn tool(id: &str) -> &'static dyn ProcessingTool {
    *(TOOLS.iter())
        .find(|tool| tool.definition().tool.id == id)
        .unwrap()
}

/// `id` at its defaults, as presets' tests make a tool's state.
fn untouched(id: &str) -> ToolState {
    crate::testing::presets::state_of(tool(id))
}

/// `id` with its number control `control` at `value`, kept, as a slider leaves it; a
/// switched tool on.
fn moved(id: &str, control: &str, value: f32) -> ToolState {
    let mut state = untouched(id);
    let shown = (state.controls.iter_mut())
        .find(|shown| shown.control == control)
        .unwrap();
    shown.value = ControlValue::Number(value);
    shown.mark = Some(Mark::Kept);
    state.edited = true;
    (state.enabled, state.off) = (true, false);
    state
}

/// Every built-in tool at its defaults but those of `touched`, in the session's order.
fn edit(touched: Vec<ToolState>) -> Vec<ToolState> {
    (TOOLS.iter())
        .map(|tool| {
            let id = tool.definition().tool.id;
            (touched.iter())
                .find(|state| state.tool == id)
                .cloned()
                .unwrap_or_else(|| untouched(id))
        })
        .collect()
}

/// Vignetting turned off, its marks kept: the edit holds it, with no value.
fn vignette_off() -> ToolState {
    let mut state = untouched("vignetting");
    state.controls[0].mark = Some(Mark::Kept);
    state
}

/// An edit of Exposure, White balance, AgX, Vignetting turned off and Grain, written in
/// the session's order, which is not the pipeline's.
fn touched_edit() -> Vec<ToolState> {
    edit(vec![
        moved("grain", "strength", 40.0),
        moved("exposure", "exposure", 1.2),
        moved("white_balance", "red", 1.5),
        moved("dynamic_range", "agx_subject_brightness", 0.25),
        vignette_off(),
    ])
}

#[test]
fn the_dialog_lists_the_touched_tools_in_pipeline_order_the_look_s_checked() {
    let words = Translator::new(Locale::EnGb);
    let lines = lines(TOOLS, &touched_edit(), &words);
    let listed: Vec<(&str, &str, bool)> = (lines.iter())
        .map(|line| (line.tool, line.title.as_str(), line.checked))
        .collect();
    assert_eq!(
        listed,
        [
            ("white_balance", "White balance", false),
            ("exposure", "Exposure", false),
            ("dynamic_range", "Dynamic range", true),
            ("grain", "Grain", true),
            ("vignetting", "Vignetting", true),
        ]
    );
    // Pipeline order is the operations': each tool's first, among darktable's order.
    let places: Vec<_> = (lines.iter())
        .map(|line| crate::workspaces::hidden_order(line.tool))
        .collect();
    assert!(places.is_sorted(), "{places:?}");
    // Nothing touched, nothing listed.
    assert!(super::lines(TOOLS, &edit(Vec::new()), &words).is_empty());
}

#[test]
fn only_a_live_edit_that_touches_a_tool_creates_a_style() {
    // No photo.
    let mut m = mirror();
    assert!(!can_create(&m));
    // A photo open, its edit untouched.
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    assert!(!can_create(&m));
    // Touched.
    m.apply(Event::Values(report(1.0, 2)));
    assert!(can_create(&m));
    // A mark alone touches it too.
    let mut marked = report(0.0, 3);
    marked.tools[0].controls[0].mark = Some(Mark::Kept);
    m.apply(Event::Values(marked));
    assert!(can_create(&m));
    // Open for viewing only, touched or not.
    let mut view_only = photo(1);
    view_only.view_only = Some(sidecar::ViewOnly {
        build: None,
        reason: sidecar::Reason::Newer(sidecar::Newer::Version(3)),
    });
    m.apply(Event::Opened(view_only));
    m.apply(Event::Values(report(1.0, 4)));
    assert!(!can_create(&m));
}

#[test]
fn create_writes_each_tool_checked_as_a_preset_saves_it() {
    let folder = scratch("create");
    let states = touched_edit();
    let asked = Asked {
        name: "Warm film".to_owned(),
        description: Some("Soft and warm".to_owned()),
        tools: vec!["exposure", "dynamic_range", "vignetting"],
    };
    let path = create(&folder, TOOLS, &states, &asked, "0.1.0").unwrap();
    assert_eq!(path, folder.join("Warm film.apstyle"));
    let listed = files::list(&folder, Kind::Style);
    assert!(listed.failed.is_empty());
    let [stored] = listed.files.as_slice() else {
        panic!("one style: {:?}", listed.files);
    };
    assert_eq!(stored.name, "Warm film");
    assert_eq!(stored.description.as_deref(), Some("Soft and warm"));
    let tools: Vec<&str> = (stored.entries.iter())
        .map(|entry| match entry {
            Entry::Tool { tool, .. } => tool.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(tools, ["exposure", "dynamic_range", "vignetting"]);
    // Each entry reads back as the tool's values now, as a preset saves them.
    for (entry, id) in stored.entries.iter().zip(tools) {
        let state = states.iter().find(|state| state.tool == id).unwrap();
        let definition = tool(id).definition();
        let (read, values) = tool_values(entry, TOOLS, RETIRED).unwrap();
        assert_eq!(read, id);
        assert_eq!(values, current(definition, state), "{id}");
    }
    // A switched tool off holding no value: no `enabled`, no value, never `false`.
    let Entry::Tool {
        enabled, controls, ..
    } = &stored.entries[2]
    else {
        unreachable!()
    };
    assert_eq!((enabled, controls.len()), (&None, 0));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("apertrust:style=\"1\""), "{text}");
    assert!(!text.contains("enabled=\"false\""), "{text}");
    let _ = fs::remove_dir_all(&folder);
}

/// A switched tool turned off holding values (decision 115) is written `enabled="false"`
/// with them, and the entry applied gives that state back: off, with its values.
#[test]
fn create_writes_a_tool_turned_off_with_its_values() {
    let folder = scratch("create-off");
    let mut held = moved("vignetting", "fall_off_start", 50.0);
    (held.enabled, held.off) = (false, true);
    let states = edit(vec![held.clone()]);
    let asked = Asked {
        name: "Faded".to_owned(),
        description: None,
        tools: vec!["vignetting"],
    };
    let path = create(&folder, TOOLS, &states, &asked, "0.1.0").unwrap();
    let listed = files::list(&folder, Kind::Style);
    let [stored] = listed.files.as_slice() else {
        panic!("one style: {:?}", listed.files);
    };
    let Entry::Tool {
        enabled, controls, ..
    } = &stored.entries[0]
    else {
        unreachable!()
    };
    assert_eq!(enabled.as_deref(), Some("false"));
    assert_eq!(controls, &[("fall_off_start".to_owned(), "50".to_owned())]);
    let (_, values) = tool_values(&stored.entries[0], TOOLS, RETIRED).unwrap();
    assert!(!values.enabled());
    assert_eq!(values.number("fall_off_start"), Some(50.0));
    assert!(crate::presets::matches(
        tool("vignetting").definition(),
        &held,
        &values
    ));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("enabled=\"false\"")
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_name_a_style_holds_is_refused_in_the_dialog_and_on_disk() {
    let folder = scratch("taken");
    let states = touched_edit();
    let asked = |name: &str| Asked {
        name: name.to_owned(),
        description: None,
        tools: vec!["dynamic_range"],
    };
    create(&folder, TOOLS, &states, &asked("Warm"), "0.1.0").unwrap();
    assert_eq!(taken(&folder), ["Warm"]);
    // Taken since the dialog opened: refused, the first file kept.
    let again = create(&folder, TOOLS, &states, &asked(" Warm "), "0.1.0");
    assert!(matches!(again, Err(PresetError::NameTaken(name)) if name == "Warm"));
    // Another case is another style, as names are compared exactly.
    let path = create(&folder, TOOLS, &states, &asked("warm"), "0.1.0").unwrap();
    assert_eq!(path, folder.join("warm 2.apstyle"));
    let _ = fs::remove_dir_all(&folder);
}

/// The dialog over `lines`, refusing `taken`, on `os`, in the theme `which`, with what it
/// asked kept.
fn dialog(
    taken: &[&str],
    lines: Vec<Line>,
    os: OperatingSystem,
    which: Builtin,
) -> Harness<'static, (crate::presets::Sheet<StyleDialog>, Vec<Output>)> {
    let taken = taken.iter().map(|name| (*name).to_owned()).collect();
    let dialog = StyleDialog::new(taken, lines);
    let builder = harness()
        .with_size(egui::vec2(352.0, 344.0))
        .with_os(os)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        });
    crate::testing::presets::drawn(builder, crate::presets::Sheet(dialog))
}

fn touched_lines() -> Vec<Line> {
    lines(TOOLS, &touched_edit(), &Translator::new(Locale::EnGb))
}

#[test]
fn create_asks_for_the_tools_checked_with_the_name_trimmed() {
    let mut harness = dialog(&[], touched_lines(), OperatingSystem::Nix, Builtin::Dark);
    // The name has the focus, empty, and Create waits for it.
    let field = harness.get_by_role_and_label(Role::TextInput, "Name");
    assert!(field.is_focused());
    assert_eq!(field.accesskit_node().value().as_deref(), Some(""));
    harness.get_by_label("A style needs a name");
    let create = harness.get_by_role_and_label(Role::Button, "Create");
    assert!(create.accesskit_node().is_disabled());
    // The tools not checked at first say why in their tooltip.
    for (title, checked) in [
        ("White balance", false),
        ("Exposure", false),
        ("Dynamic range", true),
        ("Grain", true),
        ("Vignetting", true),
    ] {
        let node = harness.get_by_role_and_label(Role::CheckBox, title);
        let ticked = node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
        assert_eq!(ticked, checked, "{title}");
        let tip = node.accesskit_node().description();
        let expected = (!checked).then_some("Usually belongs to one photo");
        assert_eq!(tip.as_deref(), expected, "{title}");
    }
    // Asked for as it is written: trimmed, its blank folder names dropped.
    harness.state_mut().0.name = "  | Warm film ".to_owned();
    harness.run();
    for title in ["Exposure", "Grain"] {
        harness.get_by_role_and_label(Role::CheckBox, title).click();
        harness.run();
    }
    let checked: Vec<bool> = (harness.state().0.lines.iter())
        .map(|line| line.checked)
        .collect();
    assert_eq!(checked, [false, true, true, false, true]);
    harness
        .get_by_role_and_label(Role::Button, "Create")
        .click();
    harness.run();
    let asked = Asked {
        name: "Warm film".to_owned(),
        description: None,
        tools: vec!["exposure", "dynamic_range", "vignetting"],
    };
    assert_eq!(harness.state().1, [Output::Style(asked)]);
}

#[test]
fn a_taken_name_or_no_tool_disables_create_and_says_why() {
    let mut harness = dialog(
        &["Warm", "Lomo"],
        touched_lines(),
        OperatingSystem::Nix,
        Builtin::Dark,
    );
    // A name is refused as it would be written, its blank folder names dropped: `|Lomo` is
    // Lomo, a built-in's as shown, and `|` alone is empty.
    for (name, why) in [
        ("Warm", "A style already has this name"),
        ("|Lomo", "A style already has this name"),
        ("Lomo|", "A style already has this name"),
        (" | ", "A style needs a name"),
    ] {
        harness.state_mut().0.name = name.to_owned();
        harness.run();
        harness.get_by_label(why);
        let create = harness.get_by_role_and_label(Role::Button, "Create");
        assert!(create.accesskit_node().is_disabled(), "{name}");
    }
    harness.state_mut().0.name = "Warm 2".to_owned();
    harness.run();
    assert!(
        harness
            .query_by_label("A style already has this name")
            .is_none()
    );
    let create = harness.get_by_role_and_label(Role::Button, "Create");
    assert!(!create.accesskit_node().is_disabled());
    // No tool checked.
    for line in &mut harness.state_mut().0.lines {
        line.checked = false;
    }
    harness.run();
    harness.get_by_label("Choose at least one tool");
    let create = harness.get_by_role_and_label(Role::Button, "Create");
    assert!(create.accesskit_node().is_disabled());
    assert!(harness.state().1.is_empty());
}

#[test]
fn the_status_says_the_style_created_or_why_not() {
    let words = Translator::new(Locale::EnGb);
    assert_eq!(said(&words, "Warm", None), "Style “Warm” created");
    let error = PresetError::NameTaken("Warm".to_owned());
    assert_eq!(
        said(&words, "Warm", Some(&error)),
        "Style “Warm” not created: another file in the folder is named Warm"
    );
}

fn photograph(which: Builtin, name: &str) {
    let mut harness = dialog(&[], touched_lines(), OperatingSystem::Mac, which);
    harness.state_mut().0.name = "Warm film".to_owned();
    harness.run();
    harness.snapshot(name);
}

#[test]
fn create_a_style_in_the_dark_theme() {
    photograph(Builtin::Dark, "create-style-dark");
}

#[test]
fn create_a_style_in_the_light_theme() {
    photograph(Builtin::Light, "create-style-light");
}

/// The Styles tool's applied marks stay the photo left's while the next photo opens, as the
/// Tools panel keeps its values, never none between the two photos, the tool drawn able to
/// apply within `HELD_PLAIN` of the switch and not after; the next photo's replace them
/// with its values, and with no photo there are none.
#[test]
fn the_applied_styles_stay_the_photo_left_s_while_the_next_one_opens() {
    use apertrust_engine::session::{SessionError, StyleState};
    let style = |name: &str| StyleState {
        name: name.to_owned(),
        file: format!("{name}.apstyle"),
        tools: vec!["grain".to_owned()],
    };
    let values = |name: &str, through| apertrust_engine::session::Values {
        styles: vec![style(name)],
        ..report(0.0, through)
    };
    let names = |m: &Mirror| applied(m).map(|styles| styles[0].name.clone());
    let mut m = mirror();
    assert_eq!(applied(&m), None);
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(values("Warm", 1)));
    assert_eq!(names(&m).as_deref(), Some("Warm"));
    assert_eq!(drawn_for(&m), ((true, false), (true, true)));
    let left = std::time::Instant::now();
    m.opening(PathBuf::from("/photos/b.ARW"), 2, left);
    assert_eq!(names(&m).as_deref(), Some("Warm"));
    assert!(!m.takes_edits());
    assert_eq!(drawn_for(&m), ((true, false), (true, true)));
    m.let_go(left + crate::mirror::HELD_PLAIN);
    assert_eq!(names(&m).as_deref(), Some("Warm"));
    assert_eq!(drawn_for(&m), ((false, false), (false, false)));
    m.apply(Event::Opened(photo(2)));
    m.apply(Event::Values(values("Cool", 2)));
    assert_eq!(names(&m).as_deref(), Some("Cool"));
    // An open that fails leaves none.
    m.opening(PathBuf::from("/photos/c.ARW"), 3, std::time::Instant::now());
    m.apply(Event::Failed(SessionError::Open {
        open: 3,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert_eq!(applied(&m), None);
}

/// `id` with a mark on its first control and nothing else: the edit holds it.
fn marked(id: &str) -> ToolState {
    let mut state = untouched(id);
    state.controls[0].mark = Some(Mark::Kept);
    state
}

/// `id`, a switched tool, turned on with every control at its default.
fn switched_on(id: &str) -> ToolState {
    let mut state = untouched(id);
    (state.enabled, state.off, state.edited) = (true, false, true);
    state
}

/// An edit of Orientation, White balance and Raw black/white point, which belong to one
/// photo, and of Exposure, AgX, Grain turned on alone and Vignetting's mark alone.
fn copied_edit() -> Vec<ToolState> {
    edit(vec![
        marked("orientation"),
        moved("white_balance", "red", 1.5),
        marked("raw_black_white_point"),
        moved("exposure", "exposure", 1.2),
        moved("dynamic_range", "agx_subject_brightness", 0.25),
        switched_on("grain"),
        vignette_off(),
    ])
}

/// The tools of `copied`, by id.
fn copied_ids(copied: &Copied) -> Vec<&str> {
    copied.tools.iter().map(|(tool, _)| tool.as_str()).collect()
}

/// Copy Edit takes every tool the edit touches but those darktable flags unsafe to copy
/// (decision 106), a mark alone and a switched tool on among them, in pipeline order, and
/// says how many.
#[test]
fn copy_leaves_out_the_tools_unsafe_to_copy() {
    let from = PathBuf::from("/photos/IMG_2041.ARW");
    let copied = Copied::new(&from, TOOLS, &copied_edit());
    assert_eq!(copied.from, from);
    let mut expected = vec!["exposure", "dynamic_range", "grain", "vignetting"];
    expected.sort_by_key(|id| crate::workspaces::hidden_order(id));
    assert_eq!(copied_ids(&copied), expected);
    for unsafe_to_copy in ["orientation", "white_balance", "raw_black_white_point"] {
        assert!(
            !tool(unsafe_to_copy).definition().copy_safe,
            "{unsafe_to_copy}"
        );
    }
    // Grain on, with no value: on, as a style holds it; Vignetting off, its mark alone.
    let values = |id: &str| &copied.tools.iter().find(|(tool, _)| tool == id).unwrap().1;
    assert!(values("grain").enabled());
    let vignette = untouched("vignetting").controls[0].control;
    assert_eq!(values("vignetting").mark(vignette), Some(Mark::Kept));
    let words = Translator::new(Locale::EnGb);
    assert_eq!(copied.said(&words), "Edit copied: 4 tools");
    assert_eq!(copied.tip(&words), "Copied from IMG_2041.ARW: 4 tools");
    let one = Copied {
        tools: copied.tools[..1].to_vec(),
        ..copied.clone()
    };
    assert_eq!(one.said(&words), "Edit copied: 1 tool");
    let uk = Translator::new(Locale::Uk);
    assert_eq!(copied.said(&uk), "Обробку скопійовано: 4 інструменти");
    let pl = Translator::new(Locale::Pl);
    assert_eq!(copied.tip(&pl), "Skopiowano z IMG_2041.ARW: 4 narzędzia");
}

/// At Original, the history's end before every default step, Exposure, Colour calibration
/// and AgX are not applied, not `enabled` but not `off` (decision 115): Copy Edit takes
/// none of them, and Create a Style… offers none, where Exposure turned off it takes, written
/// `enabled="false"`.
#[test]
fn copy_at_original_takes_no_tool_the_history_leaves_not_applied() {
    let not_applied = |id: &str| {
        let mut state = untouched(id);
        state.enabled = false;
        state
    };
    let states = edit(vec![
        not_applied("exposure"),
        not_applied("colour_calibration"),
        not_applied("dynamic_range"),
    ]);
    let copied = Copied::new(Path::new("/photos/a.ARW"), TOOLS, &states);
    assert!(copied.tools.is_empty(), "{:?}", copied_ids(&copied));
    assert!(!states.iter().any(|state| touches(TOOLS, state)));

    let mut off = untouched("exposure");
    (off.enabled, off.off) = (false, true);
    let states = edit(vec![off]);
    let copied = Copied::new(Path::new("/photos/a.ARW"), TOOLS, &states);
    assert_eq!(copied_ids(&copied), ["exposure"]);
    let entry = tool_entry(tool("exposure").definition(), &copied.tools[0].1);
    assert!(
        matches!(&entry, Entry::Tool { enabled: Some(enabled), .. } if enabled == "false"),
        "{entry:?}"
    );
}

/// What Copy Edit keeps is what Create a Style… with the same tools writes, read back as
/// the Styles tool reads it, so Apply Edit and that style set the same.
#[test]
fn copy_sets_what_a_style_created_from_the_edit_sets() {
    let folder = scratch("copied");
    let states = copied_edit();
    let copied = Copied::new(Path::new("/photos/a.ARW"), TOOLS, &states);
    let asked = Asked {
        name: "Copied".to_owned(),
        description: None,
        tools: (copied.tools.iter())
            .map(|(id, _)| tool(id).definition().tool.id)
            .collect(),
    };
    create(&folder, TOOLS, &states, &asked, "0.1.0").unwrap();
    let words = Translator::new(Locale::EnGb);
    let listed = tool::read(Some(&folder), TOOLS, &words);
    let style = (listed.iter())
        .find(|style| style.name == "Copied")
        .unwrap();
    assert_eq!(style.tools.as_ref(), Some(&copied.tools));
    let _ = fs::remove_dir_all(&folder);
}

/// `report`'s values holding `tools` alone, reported after `through` commands.
fn holding(tools: Vec<ToolState>, through: u64) -> apertrust_engine::session::Values {
    apertrust_engine::session::Values {
        tools,
        ..report(0.0, through)
    }
}

/// `photo(open)` open for viewing only.
fn view_only_photo(open: u64) -> apertrust_engine::session::Photo {
    let mut view_only = photo(open);
    view_only.view_only = Some(sidecar::ViewOnly {
        build: None,
        reason: sidecar::Reason::Newer(sidecar::Newer::Version(3)),
    });
    view_only
}

/// Copy Edit runs on a live photo that takes edits and whose edit touches a tool safe to
/// copy: never with no photo, an untouched edit, one of tools unsafe to copy alone, a photo
/// open for viewing only or one still opening.
#[test]
fn copy_edit_is_enabled_exactly_when_it_can_run() {
    let mut m = mirror();
    assert!(!can_copy(&m, 0));
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    assert!(!can_copy(&m, 0));
    m.apply(Event::Values(report(1.0, 2)));
    assert!(can_copy(&m, 0));
    // A mark alone touches it too.
    m.apply(Event::Values(holding(vec![marked("exposure")], 3)));
    assert!(can_copy(&m, 0));
    // Orientation, White balance and Raw black/white point alone.
    let unsafe_only = vec![
        marked("orientation"),
        moved("white_balance", "red", 1.5),
        marked("raw_black_white_point"),
    ];
    m.apply(Event::Values(holding(unsafe_only, 4)));
    assert!(!can_copy(&m, 0));
    // Open for viewing only.
    m.apply(Event::Opened(view_only_photo(1)));
    m.apply(Event::Values(report(1.0, 5)));
    assert!(!can_copy(&m, 0));
    // Still opening.
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.0, 6)));
    assert!(can_copy(&m, 0));
    m.opening(PathBuf::from("/photos/b.ARW"), 7, std::time::Instant::now());
    assert!(!can_copy(&m, 0));
    // An edit command sent, the values not yet reported through it: it waits, so an
    // Apply Edit or Undo just sent is in what it copies.
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.0, 8)));
    assert!(can_copy(&m, 8));
    assert!(!can_copy(&m, 9));
    m.apply(Event::Values(report(1.0, 9)));
    assert!(can_copy(&m, 9));
}

/// Apply Edit with one photo runs on a live photo that takes edits and is not the photo
/// copied from; with several selected, while the mirror takes batches, a view-only active
/// photo and the photo copied from among them, and never while the selection waits for
/// the session or a Previous Selection is under way.
#[test]
fn apply_edit_is_enabled_exactly_when_it_can_run() {
    use apertrust_engine::session::{Selection, SelectionCommand};
    let copied = |from: &str| Copied::new(Path::new(from), TOOLS, &copied_edit());
    let (source, other) = (copied("/photos/a.ARW"), copied("/photos/b.ARW"));
    let mut m = mirror();
    assert!(!can_apply(Some(&other), &m));
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    // Nothing copied; the photo copied from; another photo's edit.
    assert!(!can_apply(None, &m));
    assert!(!can_apply(Some(&source), &m));
    assert!(can_apply(Some(&other), &m));
    // Open for viewing only; still opening.
    m.apply(Event::Opened(view_only_photo(1)));
    m.apply(Event::Values(report(0.0, 2)));
    assert!(!can_apply(Some(&other), &m));
    m.opening(PathBuf::from("/photos/a.ARW"), 3, std::time::Instant::now());
    assert!(!can_apply(Some(&other), &m));
    // Several selected, the active photo view-only and the one copied from: applied to
    // all, the batch skipping and naming it.
    let paths: Vec<PathBuf> = ["a", "b", "c"]
        .map(|name| PathBuf::from(format!("/photos/{name}.ARW")))
        .to_vec();
    m.folder.alone(3, paths.clone());
    m.apply(Event::Opened(view_only_photo(3)));
    m.apply(Event::Values(report(0.0, 3)));
    let told = |through| {
        Event::Selection(Selection {
            photos: paths.clone(),
            active: Some(paths[0].clone()),
            previous: true,
            through,
        })
    };
    m.apply(told(3));
    assert_eq!(crate::selection::batched(&m), paths);
    assert!(can_apply(Some(&source), &m));
    assert!(!can_apply(None, &m));
    // While the selection waits for the session, and while a Previous Selection does.
    m.selecting(&SelectionCommand::All, 4);
    assert!(!can_apply(Some(&source), &m));
    m.apply(told(4));
    assert!(can_apply(Some(&source), &m));
    m.selecting(&SelectionCommand::Previous, 5);
    assert!(!can_apply(Some(&source), &m));
}
