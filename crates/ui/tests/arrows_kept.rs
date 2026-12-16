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

//! An arrow in the frame right after Tab gave a control the focus is the control's, as in
//! any frame after (`docs/gui.md`, Keyboard and actions): it does the control's own job,
//! and egui never moves the focus off it with that arrow.

use apertrust_ui::components::settings::Slider;
use apertrust_ui::components::{
    Curve, Equalizer, Fact, FactCut, FactList, HueCurve, LevelsGraph, SliderRow, TextField,
    ValueField,
};
use apertrust_ui::testing::harness;
use apertrust_ui::{Theme, install};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const POINTS: [(f32, f32); 3] = [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)];
const BANDS: [&str; 9] = [
    "−8 EV", "−7 EV", "−6 EV", "−5 EV", "−4 EV", "−3 EV", "−2 EV", "−1 EV", "+0 EV",
];
const NODES: [&str; 8] = [
    "Hue: red",
    "Hue: orange",
    "Hue: yellow",
    "Hue: green",
    "Hue: cyan",
    "Hue: blue",
    "Hue: lavender",
    "Hue: magenta",
];

const fn fact(label: &'static str, value: &'static str) -> Fact<'static> {
    Fact {
        label,
        value: Some(value),
        tip: "",
        cut: FactCut::End,
        end: None,
        enabled: true,
        different: None,
    }
}

const FACTS: [Fact<'static>; 3] = [
    fact("Aperture", "f/5.6"),
    fact("ISO", "ISO 200"),
    fact("Lens", "50 mm"),
];

/// What the arrow does: the control reports a change and keeps the focus; a list moves its
/// focus to the item named; a text field moves its caret and keeps the focus.
enum Job {
    Reports,
    Moves(&'static str),
    Caret,
}

/// A control that keeps its arrows: drawn by `show`, which says whether it reported
/// anything; found by `role` and `name`; `key` pressed on it, which does `job`.
struct Case {
    role: Role,
    name: &'static str,
    key: Key,
    job: Job,
    show: fn(&mut egui::Ui) -> bool,
}

const CASES: [Case; 12] = [
    Case {
        role: Role::Slider,
        name: "Exposure",
        key: Key::ArrowUp,
        job: Job::Reports,
        show: |ui| {
            let row = SliderRow::new("Exposure", 0.0, -4.0..=4.0).step(0.01);
            row.show(ui).is_some()
        },
    },
    Case {
        role: Role::Slider,
        name: "Interface size",
        key: Key::ArrowLeft,
        job: Job::Reports,
        show: |ui| {
            let slider = Slider::new("scale", "Interface size", 100.0, 50.0..=300.0);
            slider.step(10.0).show(ui).is_some()
        },
    },
    Case {
        role: Role::ListBox,
        name: "Curves, Luma",
        key: Key::ArrowUp,
        job: Job::Reports,
        show: |ui| Curve::new("Curves, Luma", &POINTS).show(ui).is_some(),
    },
    Case {
        role: Role::Slider,
        name: "Curves, Luma: black point",
        key: Key::ArrowRight,
        job: Job::Reports,
        show: |ui| {
            let curve = Curve::new("Curves, Luma", &POINTS).levels(0.0, 1.0);
            curve.show(ui).is_some()
        },
    },
    Case {
        role: Role::Slider,
        name: "Luma grey",
        key: Key::ArrowRight,
        job: Job::Reports,
        show: |ui| {
            let names = ["Luma black", "Luma grey", "Luma white"];
            let graph = LevelsGraph::new("Levels, Luma", [0.0, 0.5, 1.0], names, names);
            graph.show(ui).is_some()
        },
    },
    Case {
        role: Role::Group,
        name: "Tone equalizer, curve",
        key: Key::ArrowUp,
        job: Job::Reports,
        show: |ui| {
            let equalizer = Equalizer::new("Tone equalizer, curve", &[0.0; 9], &BANDS);
            equalizer.show(ui).is_some()
        },
    },
    Case {
        role: Role::Group,
        name: "Colour equalizer, curve",
        key: Key::ArrowUp,
        job: Job::Reports,
        show: |ui| {
            let range = [-180.0, 180.0];
            let curve = HueCurve::new("Colour equalizer, curve", &[0.0; 8], &NODES, range);
            curve.show(ui).is_some()
        },
    },
    Case {
        role: Role::ListItem,
        name: "Aperture: f/5.6",
        key: Key::ArrowDown,
        job: Job::Moves("ISO: ISO 200"),
        show: |ui| {
            FactList::new("Exposure", &FACTS).show(ui);
            false
        },
    },
    Case {
        role: Role::TextInput,
        name: "Scale",
        key: Key::ArrowLeft,
        job: Job::Caret,
        show: |ui| {
            TextField::new(egui::Id::unique("scale"), "Scale", "1/2").show(ui);
            false
        },
    },
    Case {
        role: Role::TextInput,
        name: "Scale",
        key: Key::ArrowRight,
        job: Job::Caret,
        show: |ui| {
            TextField::new(egui::Id::unique("scale"), "Scale", "1/2").show(ui);
            false
        },
    },
    Case {
        role: Role::TextInput,
        name: "Width: exact value",
        key: Key::ArrowLeft,
        job: Job::Caret,
        show: |ui| {
            let field = ValueField::new(egui::Id::unique("width"), "Width", 1365.0, 0.0..=9999.0);
            ui.allocate_ui(egui::vec2(100.0, 20.0), |ui| field.show(ui));
            false
        },
    },
    Case {
        role: Role::TextInput,
        name: "Width: exact value",
        key: Key::ArrowRight,
        job: Job::Caret,
        show: |ui| {
            let field = ValueField::new(egui::Id::unique("width"), "Width", 1365.0, 0.0..=9999.0);
            ui.allocate_ui(egui::vec2(100.0, 20.0), |ui| field.show(ui));
            false
        },
    },
];

/// `case`'s control in a column 300 points wide, with a button on each side of it for
/// egui's move of the focus by an arrow to go to, and whether it has reported anything.
fn around(case: &'static Case) -> Harness<'static, bool> {
    harness()
        .with_size(egui::vec2(560.0, 520.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| install(ctx, Theme::default()))
        .build_ui_state(
            |ui, reported: &mut bool| {
                let width = ui.available_width();
                ui.add_sized([width, 24.0], egui::Button::new("Above"));
                ui.horizontal(|ui| {
                    ui.add_sized([60.0, 300.0], egui::Button::new("Left"));
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        *reported |= (case.show)(ui);
                    });
                    ui.add_sized([60.0, 300.0], egui::Button::new("Right"));
                });
                ui.add_sized([width, 24.0], egui::Button::new("Below"));
            },
            false,
        )
}

/// Presses and lets go of `key` with `modifiers` in one frame, as egui-winit hands over a
/// quick press.
fn press_in_frame(harness: &mut Harness<'_, bool>, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        });
    }
    harness.step();
}

fn focused(harness: &Harness<'_, bool>) -> Option<egui::Id> {
    harness.ctx.memory(|m| m.focused())
}

/// Where the caret and the selection of the text field `id` are.
fn caret(harness: &Harness<'_, bool>, id: Option<egui::Id>) -> Option<egui::text::CCursorRange> {
    let state = egui::TextEdit::load_state(&harness.ctx, id?)?;
    state.cursor.char_range()
}

/// Tab from the widget before a control that keeps its arrows, then one of them in the
/// very next frame, with no frame between: the control has the arrow, and the focus stays
/// with it.
#[test]
fn an_arrow_right_after_tab_stays_with_the_control() {
    let mut wrong = Vec::new();
    for case in &CASES {
        let mut harness = around(case);
        harness.run();
        harness.get_by_role_and_label(case.role, case.name).focus();
        harness.run();
        let control = focused(&harness);
        if matches!(case.job, Job::Caret) {
            // The caret after the first character, so either arrow has room to move it.
            for key in [Key::Home, Key::ArrowRight] {
                press_in_frame(&mut harness, Modifiers::NONE, key);
                harness.run();
            }
        }
        press_in_frame(&mut harness, Modifiers::SHIFT, Key::Tab);
        harness.run();
        *harness.state_mut() = false;
        press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
        assert_eq!(focused(&harness), control, "{}", case.name);
        let before = caret(&harness, control);
        press_in_frame(&mut harness, Modifiers::NONE, case.key);
        harness.run();
        let kept = match case.job {
            Job::Reports => focused(&harness) == control && *harness.state(),
            Job::Moves(then) => harness.get_by_label(then).is_focused(),
            Job::Caret => focused(&harness) == control && caret(&harness, control) != before,
        };
        if !kept {
            wrong.push((case.name, case.key));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
