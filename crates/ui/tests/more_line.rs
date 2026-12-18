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

//! The More line at a tool's foot (decision 152): what it says in every language, what a
//! press or a key does, what screen readers hear, and how it looks at the foot of a tool's
//! rows in each theme and in the pseudo-locale.

use apertrust_ui::components::{MoreLine, SliderRow};
use apertrust_ui::i18n::Args;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme, Translator};
use egui::accesskit::Role;
use egui::{Key, Pos2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

/// What the line says, as the app words it: its words, the changed rows' and its name.
struct Words {
    line: String,
    changed: Option<String>,
    name: String,
}

/// The words of a line with `hidden` lines behind it, `changed` of them off their defaults,
/// open or not, in the language `tr` speaks.
fn words(tr: &Translator, open: bool, hidden: usize, changed: usize) -> Words {
    let mut args = Args::new();
    args.set("count", hidden);
    args.set("changed", changed);
    if open {
        let less = tr.text("more-line-less");
        return Words {
            line: less.clone(),
            changed: None,
            name: less,
        };
    }
    let name = if changed > 0 {
        "more-line-name-changed"
    } else {
        "more-line-name"
    };
    Words {
        line: tr.text_with("more-line-more", Some(&args)),
        changed: (changed > 0).then(|| tr.text_with("more-line-changed", Some(&args))),
        name: tr.text_with(name, Some(&args)),
    }
}

/// What the harness's line is given, and how often it was pressed.
struct Line {
    open: bool,
    hidden: usize,
    changed: usize,
    presses: usize,
}

/// A tool's last rows, a slider and the line after it, in `theme` and `locale`.
fn foot(theme: Builtin, locale: Locale, state: Line) -> Harness<'static, Line> {
    let mut harness = harness()
        .with_size(egui::vec2(344.0, 100.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(theme));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui_state(
            |ui, state: &mut Line| {
                let t = apertrust_ui::theme(ui.ctx());
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, t.colors.panel);
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new().inner_margin(t.spacing.l).show(ui, |ui| {
                    SliderRow::new("Brightness", 0.5, 0.0..=1.0).show(ui);
                    let tr = apertrust_ui::translator(ui.ctx());
                    let said = words(&tr, state.open, state.hidden, state.changed);
                    let line = MoreLine::new(&said.line, state.open)
                        .changed(said.changed.as_deref())
                        .name(&said.name);
                    if line.show(ui) {
                        state.open = !state.open;
                        state.presses += 1;
                    }
                });
            },
            state,
        );
    harness.run();
    harness
}

fn closed() -> Line {
    Line {
        open: false,
        hidden: 5,
        changed: 0,
        presses: 0,
    }
}

fn click_at(harness: &mut Harness<'_, Line>, at: Pos2) {
    harness.hover_at(at);
    harness.run();
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

/// The words are More (n) and Less, with "· N changed" after More while rows are changed,
/// in every language, the count in each.
#[test]
fn the_line_says_more_with_its_count_and_less_in_every_language() {
    let english = Translator::new(Locale::EnGb);
    let said = words(&english, false, 5, 2);
    assert_eq!(said.line, "More (5)");
    assert_eq!(said.changed.as_deref(), Some("· 2 changed"));
    assert_eq!(said.name, "More, 5 hidden, 2 changed");
    assert_eq!(words(&english, false, 5, 0).name, "More, 5 hidden");
    assert_eq!(words(&english, false, 5, 0).changed, None);
    assert_eq!(words(&english, true, 5, 2).name, "Less");
    for locale in [Locale::EnUs, Locale::Uk, Locale::Pl, Locale::Pseudo] {
        let tr = Translator::new(locale);
        let said = words(&tr, false, 5, 2);
        let less = words(&tr, true, 5, 2);
        for text in [&said.line, &said.name, &less.line] {
            assert!(!text.starts_with("more-line"), "{locale:?}: {text}");
        }
        assert!(said.line.contains('5'), "{locale:?}: {}", said.line);
        assert!(said.name.contains('5') && said.name.contains('2'));
        assert!(said.changed.is_some_and(|text| text.contains('2')));
        assert_ne!(said.line, less.line, "{locale:?}");
    }
}

/// A press anywhere on its row, Enter and Space each report one press.
#[test]
fn a_click_or_a_key_presses_the_line() {
    let mut harness = foot(Builtin::Dark, Locale::EnGb, closed());
    let row = harness.get_by_role_and_label(Role::Button, "More, 5 hidden");
    let row = row.rect();
    // On its words, on its hairline and on its chevron.
    for (n, x) in [row.left() + 4.0, row.center().x, row.right() - 4.0]
        .into_iter()
        .enumerate()
    {
        click_at(&mut harness, Pos2::new(x, row.center().y));
        assert_eq!(harness.state().presses, n + 1, "click {n}");
    }
    // Open, it is Less; focused, a key presses it.
    assert!(harness.state().open);
    harness.get_by_role_and_label(Role::Button, "Less").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(harness.state().presses, 5);
}

/// To screen readers it is a button named "More, 5 hidden, 2 changed" or "Less", with its
/// open state.
#[test]
fn screen_readers_hear_a_button_with_its_count_its_changes_and_its_state() {
    let mut harness = foot(
        Builtin::Dark,
        Locale::EnGb,
        Line {
            changed: 2,
            ..closed()
        },
    );
    let node = harness.get_by_role_and_label(Role::Button, "More, 5 hidden, 2 changed");
    assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));
    harness.state_mut().open = true;
    harness.run();
    let node = harness.get_by_role_and_label(Role::Button, "Less");
    assert_eq!(node.accesskit_node().data().is_expanded(), Some(true));
}

/// The line is one focus stop, the first after the rows above it.
#[test]
fn the_line_is_one_focus_stop_after_the_rows_above_it() {
    let mut harness = foot(Builtin::Dark, Locale::EnGb, closed());
    harness
        .get_by_role_and_label(Role::Slider, "Brightness")
        .focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    let on = |harness: &Harness<'_, Line>| {
        let buttons = harness.root().get_all_by_role(Role::Button);
        let focused = buttons.into_iter().find(|node| node.is_focused());
        focused.and_then(|node| node.accesskit_node().label().map(|label| label.to_string()))
    };
    assert_eq!(on(&harness).as_deref(), Some("More, 5 hidden"));
    // Tab again leaves it for the next stop, which is not the line.
    harness.key_press(Key::Tab);
    harness.run();
    assert_ne!(on(&harness).as_deref(), Some("More, 5 hidden"));
}

/// The line at a tool's foot in each theme: closed, open, and closed with changed rows, then
/// in the pseudo-locale, accented and longer, closed with changed rows.
#[test]
fn the_line_at_a_tool_s_foot_in_every_theme_and_the_pseudo_locale() {
    let mut results = SnapshotResults::new();
    for theme in Builtin::ALL {
        let name = format!("{theme:?}").to_lowercase();
        let states = [
            ("closed", closed()),
            (
                "open",
                Line {
                    open: true,
                    ..closed()
                },
            ),
            (
                "changed",
                Line {
                    changed: 2,
                    ..closed()
                },
            ),
        ];
        for (state, line) in states {
            let mut harness = foot(theme, Locale::EnGb, line);
            harness.snapshot(format!("more-line-{state}-{name}"));
            results.extend_harness(&mut harness);
        }
    }
    let line = Line {
        changed: 12,
        hidden: 15,
        ..closed()
    };
    let mut harness = foot(Builtin::Dark, Locale::Pseudo, line);
    harness.snapshot("more-line-changed-pseudo");
    results.extend_harness(&mut harness);
}
