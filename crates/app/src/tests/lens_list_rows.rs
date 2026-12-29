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

//! Lens Correction's Camera model and Lens model, the lens list rows, through the app's
//! frame (decision 120): the row's name and its hollow marker, the list asking the session
//! for its names as it opens and showing them, the filter, and a choice sent as one
//! `SetControl` of the name. The session is recorded: it answers `TextChoices` as the real
//! one does, with what a test gives it.

use apertrust_engine::session::ControlState;
use apertrust_plugin::{Note, NoteKind, TextChoice, TextChoices};
use apertrust_tools::processing::lens_correction::Ungated;

use super::*;

/// The tools of the bench's session: Lens correction as the Lensfun method works, its gate
/// lifted.
static TOOLS: [&dyn ProcessingTool; 1] = [&Ungated];

const CAMERA: &str = "Camera model";
const LENS: &str = "Lens model";

fn choice(group: &str, label: &str) -> TextChoice {
    TextChoice {
        value: label.to_owned(),
        group: group.to_owned(),
        label: label.to_owned(),
        details: Vec::new(),
    }
}

/// The lens list the session answers with: the photo's lens first, then three makers.
fn lenses() -> TextChoices {
    TextChoices {
        matches: vec![choice("Fujifilm", "XF16-55mmF2.8 R LM WR")],
        all: vec![
            choice("Canon", "EF 50mm f/1.8"),
            choice("Fujifilm", "XF16-55mmF2.8 R LM WR"),
            choice("Fujifilm", "XF35mmF1.4 R"),
            choice("Laowa", "10-18mm f/4.5-5.6"),
        ],
    }
}

fn note(id: &'static str) -> Note {
    Note {
        id,
        kind: NoteKind::NotApplied,
        text: id.to_owned(),
    }
}

/// The values of Lens correction on the Lensfun method with `camera` and `lens` held and
/// `notes` of the operation's on, through the command `through`.
fn values(through: u64, camera: &str, lens: &str, notes: &[&'static str]) -> Values {
    let mut state = crate::testing::tool_panel::untouched(&Ungated);
    let set = |state: &mut apertrust_engine::session::ToolState, id: &str, value: ControlValue| {
        let found: &mut ControlState = state.controls.iter_mut().find(|c| c.control == id).unwrap();
        found.value = value;
    };
    let method = Ungated.definition().control("method").unwrap();
    let apertrust_tools::ControlKind::Choice { options, .. } = method.kind else {
        panic!("the method is a choice");
    };
    let lensfun = options
        .iter()
        .position(|o| *o == "lensfun_database")
        .unwrap();
    set(&mut state, "method", ControlValue::Choice(lensfun as u32));
    set(
        &mut state,
        "camera_model",
        ControlValue::Text(camera.to_owned()),
    );
    set(
        &mut state,
        "lens_model",
        ControlValue::Text(lens.to_owned()),
    );
    // What the controls can do follows the method.
    crate::testing::tool_panel::report_availability(&Ungated, &mut state);
    state.off = false;
    state.enabled = true;
    state.notes = notes.iter().copied().map(note).collect();
    Values {
        tools: vec![state],
        ..crate::testing::mirror::report(0.0, through)
    }
}

/// The bench whose session runs Lens correction alone, its section open in the Adjust tab,
/// the photo open and live with the camera and lens given, the session answering a
/// `TextChoices` for the lens with `lenses()` and for the camera with a list of one.
fn lens_bench(camera: &str, lens: &str, notes: &[&'static str]) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.app.mirror = Mirror::new(&TOOLS, jobs::Mirror::new(None));
    let adjust = &mut bench.shell.workspace.shown.shown.tabs[ADJUST];
    adjust.order.insert(0, "lens_correction");
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("lens_correction", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let bench = harness.state_mut();
    bench.queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let through = bench.record.count();
    bench.queue(Event::Values(values(through, camera, lens, notes)));
    harness.run();
    let bench = harness.state_mut();
    bench.record.answer(|command, number| match command {
        Command::TextChoices { tool, control, .. } => {
            let choices = if control == "lens_model" {
                lenses()
            } else {
                TextChoices {
                    matches: Vec::new(),
                    all: vec![choice("Fujifilm", "X-T3")],
                }
            };
            vec![Event::TextChoices {
                command: number,
                tool: tool.clone(),
                control: control.clone(),
                choices: Ok(choices),
            }]
        }
        _ => Vec::new(),
    });
    harness.state_mut().forget_sent();
    harness
}

fn row<'a>(harness: &'a Harness<'static, Bench>, name: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::ComboBox, name)
}

/// The text of the list's other lines: its heading, its filter line and its notice.
fn texts(harness: &Harness<'static, Bench>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.accesskit_node().value())
        .collect()
}

/// The names of the open list's lines, items and submenus, in the order they are drawn.
fn lines(harness: &Harness<'static, Bench>) -> Vec<String> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::MenuItem)
        .chain(harness.query_all_by_role(Role::MenuItemCheckBox))
        .filter_map(|node| Some((node.rect().min.y, node.accesskit_node().label()?)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

fn is_open(harness: &Harness<'static, Bench>) -> bool {
    harness.query_by_role(Role::Menu).is_some()
}

/// Hollow markers drawn: circles stroked and not filled.
fn hollow_markers(harness: &Harness<'static, Bench>) -> usize {
    (harness.output().shapes.iter())
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Circle(circle)
                if circle.fill == egui::Color32::TRANSPARENT && circle.stroke.width > 0.0)
        })
        .count()
}

fn open(harness: &mut Harness<'static, Bench>, name: &str) {
    row(harness, name).click();
    harness.run();
    assert!(is_open(harness), "the list opens");
}

fn text_choices(tool: &str, control: &str) -> Command {
    Command::TextChoices {
        tool: tool.to_owned(),
        control: control.to_owned(),
        typed: None,
    }
}

/// The row shows the name the tool holds, and "Not detected" where it holds none.
#[test]
fn a_row_shows_the_name_the_tool_holds_and_not_detected_where_it_holds_none() {
    for (held, shown) in [
        ("XF16-55mmF2.8 R LM WR", "XF16-55mmF2.8 R LM WR"),
        ("", "Not detected"),
    ] {
        let harness = lens_bench("X-T3", held, &[]);
        assert_eq!(
            row(&harness, LENS).accesskit_node().value().as_deref(),
            Some(shown)
        );
        assert_eq!(
            row(&harness, CAMERA).accesskit_node().value().as_deref(),
            Some("X-T3")
        );
    }
}

/// The hollow marker and the not-found words belong to the row whose note is on, and to
/// no other; the not-detected note says its own words.
#[test]
fn the_marker_is_hollow_and_the_words_say_why_only_on_the_row_whose_note_is_on() {
    let none = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    let rest = hollow_markers(&none);
    for (note, name, words) in [
        (
            "camera_not_found",
            CAMERA,
            "This camera isn't in the Lensfun database.",
        ),
        (
            "camera_not_detected",
            CAMERA,
            "No camera information found.",
        ),
        (
            "lens_not_found",
            LENS,
            "No matching lens in the Lensfun database.",
        ),
        ("lens_not_detected", LENS, "No lens information found."),
    ] {
        let harness = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[note]);
        assert_eq!(
            hollow_markers(&harness),
            rest + 1,
            "{note}: one more marker"
        );
        let other = if name == CAMERA { LENS } else { CAMERA };
        let said = |name: &str| row(&harness, name).accesskit_node().description();
        assert!(
            said(name).is_some_and(|said| said.starts_with(words)),
            "{note}: {:?}",
            said(name)
        );
        // The other row says its promise, as it does with no note on.
        let promise = if other == CAMERA {
            "The camera, as the Lensfun database lists it."
        } else {
            "The lens, as the Lensfun database lists it."
        };
        assert_eq!(said(other).as_deref(), Some(promise), "{note}");
    }
}

/// The list asks the session for the row's names as it opens, each time it opens, and
/// shows "Reading lens profiles…" until they come.
#[test]
fn opening_the_list_asks_for_the_names_each_time() {
    let mut harness = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    open(&mut harness, LENS);
    assert_eq!(
        harness.state().commands(),
        [text_choices("lens_correction", "lens_model")]
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!is_open(&harness));
    open(&mut harness, LENS);
    assert_eq!(harness.state().commands().len(), 2, "asked again");
    harness.key_press(Key::Escape);
    harness.run();
    open(&mut harness, CAMERA);
    assert_eq!(
        harness.state().commands().last(),
        Some(&text_choices("lens_correction", "camera_model"))
    );
}

/// A list that has not been answered says it is reading, and the answer replaces it.
#[test]
fn the_list_reads_until_the_names_come_then_shows_the_matches_over_the_makers() {
    let mut harness = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    // The session answers later than the frame: nothing queued yet.
    harness.state().record.answer(|_, _| Vec::new());
    open(&mut harness, LENS);
    assert!(
        texts(&harness).contains(&"Reading lens profiles…".to_owned()),
        "{:?}",
        texts(&harness)
    );
    assert!(lines(&harness).is_empty());
    let number = harness.state().record.count();
    harness.state().queue(Event::TextChoices {
        command: number,
        tool: "lens_correction".to_owned(),
        control: "lens_model".to_owned(),
        choices: Ok(lenses()),
    });
    harness.run();
    assert!(!texts(&harness).contains(&"Reading lens profiles…".to_owned()));
    assert!(texts(&harness).contains(&"Matches for this photo".to_owned()));
    assert_eq!(
        lines(&harness),
        ["XF16-55mmF2.8 R LM WR", "Canon", "Fujifilm", "Laowa"].map(|line| {
            if line.starts_with("XF") {
                "Fujifilm, XF16-55mmF2.8 R LM WR"
            } else {
                line
            }
        })
    );
}

/// An answer to an earlier request, as another row's list was open, is not shown in the
/// list that opened after it.
#[test]
fn an_answer_to_an_earlier_request_is_not_shown() {
    let mut harness = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[]);
    harness.state().record.answer(|_, _| Vec::new());
    open(&mut harness, CAMERA);
    let first = harness.state().record.count();
    harness.key_press(Key::Escape);
    harness.run();
    open(&mut harness, LENS);
    harness.state().queue(Event::TextChoices {
        command: first,
        tool: "lens_correction".to_owned(),
        control: "camera_model".to_owned(),
        choices: Ok(TextChoices {
            matches: Vec::new(),
            all: vec![choice("Fujifilm", "X-T3")],
        }),
    });
    harness.run();
    assert!(lines(&harness).is_empty(), "{:?}", lines(&harness));
    assert!(texts(&harness).contains(&"Reading lens profiles…".to_owned()));
}

/// Enter or Space on the focused row opens its list, and Escape closes it with nothing
/// chosen and the focus back on the row.
#[test]
fn the_keys_open_the_list_and_escape_closes_it_with_nothing_sent_but_the_ask() {
    for opening in [Key::Enter, Key::Space, Key::ArrowDown] {
        let mut harness = lens_bench("X-T3", "XF16-55mmF2.8 R LM WR", &[]);
        row(&harness, LENS).focus();
        harness.run();
        harness.key_press(opening);
        harness.run();
        assert!(is_open(&harness), "{opening:?}");
        harness.key_press(Key::Escape);
        harness.run();
        assert!(!is_open(&harness), "{opening:?}");
        assert!(
            row(&harness, LENS).is_focused(),
            "{opening:?}: the focus is back"
        );
        assert_eq!(
            harness.state().commands(),
            [text_choices("lens_correction", "lens_model")],
            "{opening:?}"
        );
    }
}

/// A click on a match writes the name as one change of its control.
#[test]
fn choosing_a_match_by_a_click_sends_one_set_control_of_the_name() {
    let mut harness = lens_bench("X-T3", "", &["lens_not_detected"]);
    open(&mut harness, LENS);
    harness.get_by_role_and_label(Role::MenuItemCheckBox, "Fujifilm, XF16-55mmF2.8 R LM WR");
    harness
        .get_by_label("Fujifilm, XF16-55mmF2.8 R LM WR")
        .click();
    harness.run();
    assert!(!is_open(&harness));
    let set = Command::SetControl {
        tool: "lens_correction".to_owned(),
        control: "lens_model".to_owned(),
        value: ControlValue::Text("XF16-55mmF2.8 R LM WR".to_owned()),
        done: true,
    };
    assert_eq!(
        harness.state().commands(),
        [text_choices("lens_correction", "lens_model"), set]
    );
}

/// A model under its maker is chosen by the maker's submenu.
#[test]
fn choosing_a_model_under_its_maker_sends_its_name() {
    let mut harness = lens_bench("X-T3", "", &[]);
    open(&mut harness, LENS);
    harness.get_by_label("Laowa").click();
    harness.run();
    harness.get_by_label("10-18mm f/4.5-5.6").click();
    harness.run();
    let sent = harness.state().commands();
    assert_eq!(
        sent.last(),
        Some(&Command::SetControl {
            tool: "lens_correction".to_owned(),
            control: "lens_model".to_owned(),
            value: ControlValue::Text("10-18mm f/4.5-5.6".to_owned()),
            done: true,
        })
    );
}

/// Typing replaces the makers by one flat list of what matches, and Enter chooses the first.
#[test]
fn typing_filters_to_one_flat_list_and_enter_chooses_the_first_match() {
    let mut harness = lens_bench("X-T3", "", &[]);
    open(&mut harness, LENS);
    harness.event(egui::Event::Text("xf35".to_owned()));
    harness.run();
    assert_eq!(lines(&harness), ["Fujifilm, XF35mmF1.4 R"]);
    harness.key_press(Key::Enter);
    harness.run();
    assert!(!is_open(&harness));
    let sent = harness.state().commands();
    assert_eq!(
        sent.last(),
        Some(&Command::SetControl {
            tool: "lens_correction".to_owned(),
            control: "lens_model".to_owned(),
            value: ControlValue::Text("XF35mmF1.4 R".to_owned()),
            done: true,
        })
    );
    assert_eq!(sent.len(), 2);
}

/// Text that matches nothing chooses nothing, and a choice made on a photo that takes no
/// edit sends nothing.
#[test]
fn text_that_matches_nothing_sends_nothing() {
    let mut harness = lens_bench("X-T3", "", &[]);
    open(&mut harness, LENS);
    harness.event(egui::Event::Text("zzz".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(is_open(&harness));
    assert_eq!(
        harness.state().commands(),
        [text_choices("lens_correction", "lens_model")]
    );
}

/// A row listed on another photo is not carried over: the next photo's list asks again and
/// opens with its notice, never with the last one's names.
#[test]
fn the_next_photo_forgets_the_names() {
    let mut harness = lens_bench("X-T3", "", &[]);
    open(&mut harness, LENS);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .names
            .lists("lens_correction", "lens_model")
            .is_some()
    );
    harness
        .state()
        .queue(Event::Opened(photo_at("/photos/b.ARW")));
    harness.run();
    assert!(
        harness
            .state()
            .panels
            .names
            .lists("lens_correction", "lens_model")
            .is_none()
    );
}
