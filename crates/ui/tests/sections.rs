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

//! Interaction tests for the section frame and the Tools panel's tab bar, driven through
//! AccessKit (`docs/gui.md`, Testing).

use apertrust_ui::components::{
    CollapsibleGroup, EndAction, EndItem, PanelBody, PanelTab, PlainGroup, Rocker, RockerForm,
    SecondView, Section, SectionAction, ShownAs, SliderRow, Slot, TabBar, TabBarAction, TabMenu,
    section_body, section_list,
};
use apertrust_ui::icons::STROKE;
use apertrust_ui::popup::{Item, Submenu};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Locale, Theme};
use egui::Key;
use egui::accesskit::{HasPopup, Role, Toggled};
use egui::epaint::TextShape;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A tool section, open or closed, with tabs, and what it last reported.
#[derive(Default)]
struct Tool {
    open: bool,
    tab: usize,
    actions: Vec<SectionAction>,
    /// Whether the peek keys are held, as the app's actions registry would report.
    peek_held: bool,
    peeking: bool,
}

fn tool(open: bool) -> Harness<'static, Tool> {
    harness()
        .with_size(egui::vec2(400.0, 260.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut Tool| {
                let out = Section::new("White balance", state.open)
                    .edits()
                    .tabs(&["Basic", "Advanced"], state.tab)
                    .peek(state.peek_held)
                    .show(ui, |ui| {
                        SliderRow::new("Tint", 0.0, -100.0..=100.0).show(ui);
                    });
                for action in &out.actions {
                    match action {
                        SectionAction::Toggle => state.open = !state.open,
                        SectionAction::Tab(i) => state.tab = *i,
                        _ => {}
                    }
                }
                state.actions.extend(out.actions);
                state.peeking = out.peeking;
            },
            Tool {
                open,
                ..Default::default()
            },
        )
}

#[test]
fn the_header_opens_and_closes_the_section() {
    let mut harness = tool(false);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Tint")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "White balance")
        .click();
    harness.run();
    assert_eq!(harness.state().actions, vec![SectionAction::Toggle]);
    assert!(harness.state().open);
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Tint")
            .is_some()
    );
}

/// The first row a section's body draws.
#[derive(Clone, Copy, Debug)]
enum First {
    Plain,
    Collapsible,
    Slider,
}

/// An open section, with tabs or none, whose body's first row is `first`; its state is
/// where the body's rows start.
fn first_row(first: First, tabs: bool) -> Harness<'static, f32> {
    harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, start: &mut f32| {
                // Rows stack with no spacing, as in the Tools panel.
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut section = Section::new("White balance", true).edits();
                if tabs {
                    section = section.tabs(&["Basic", "Advanced"], 0);
                }
                section.show(ui, |ui| {
                    *start = ui.cursor().top();
                    let slider = |ui: &mut egui::Ui| {
                        SliderRow::new("Tint", 0.0, -100.0..=100.0).show(ui);
                    };
                    match first {
                        First::Plain => {
                            PlainGroup::new("Look").first(true).show(ui, slider);
                        }
                        First::Collapsible => {
                            CollapsibleGroup::new("Look", true)
                                .first(true)
                                .show(ui, slider);
                        }
                        First::Slider => slider(ui),
                    }
                });
            },
            0.0,
        )
}

/// The first-row rule (decision 100): a group first in its tab draws no space above
/// itself, so the gap from the header to the first row is the body's 4 points for a plain
/// group, a collapsible group and a slider alike, and, under a tab strip, the same for all
/// three too.
#[test]
fn a_group_first_in_a_tab_draws_no_space_above_it() {
    let t = Theme::default();
    for tabs in [false, true] {
        let mut gaps = Vec::new();
        for first in [First::Plain, First::Collapsible, First::Slider] {
            let mut harness = first_row(first, tabs);
            harness.run();
            let start = *harness.state();
            let top = |role, name| harness.get_by_role_and_label(role, name).rect().top();
            let top = match first {
                First::Plain => top(Role::Group, "Look"),
                First::Collapsible => top(Role::Button, "Look"),
                // A slider row carries its own padding inside it, from where it starts.
                First::Slider => start,
            };
            assert_eq!(
                top, start,
                "{first:?} draws no space above it, tabs: {tabs}"
            );
            let header = harness
                .get_by_role_and_label(Role::Button, "White balance")
                .rect();
            gaps.push(top - header.bottom());
        }
        assert!(
            gaps.iter().all(|gap| *gap == gaps[0]),
            "{gaps:?}, tabs: {tabs}"
        );
        if !tabs {
            assert_eq!(gaps[0], t.spacing.xs, "{gaps:?}");
        }
    }
}

#[test]
fn the_header_buttons_report_in_the_wireframe_s_order() {
    let mut harness = tool(true);
    harness.run();
    for name in ["Reset White balance", "White balance presets"] {
        harness.get_by_label(name).click();
        harness.run();
    }
    assert_eq!(
        harness.state().actions,
        vec![SectionAction::Reset, SectionAction::Presets]
    );
}

/// What two sections reported: each action by its section's title, and the section whose
/// header had the focus at the last frame.
#[derive(Default)]
struct Moves {
    actions: Vec<(&'static str, SectionAction)>,
    focused: Option<&'static str>,
}

/// Two sections, Exposure movable and Scopes not, and what they reported.
fn movable_and_not() -> Harness<'static, Moves> {
    harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, moves: &mut Moves| {
                moves.focused = None;
                for (title, movable) in [("Exposure", true), ("Scopes", false)] {
                    let out = Section::new(title, false).movable(movable).show(ui, |_| {});
                    assert!(out.header.is_some());
                    moves
                        .actions
                        .extend(out.actions.into_iter().map(|a| (title, a)));
                    if out.focused {
                        moves.focused = Some(title);
                    }
                }
            },
            Moves::default(),
        )
}

/// Alt+↑ and Alt+↓ on a movable section's focused header are its own keys, reported as a
/// move; an arrow alone, or a section that does not move, reports none (decision 83).
#[test]
fn alt_arrows_on_a_movable_header_report_a_move() {
    let mut harness = movable_and_not();
    harness.run();
    for title in ["Exposure", "Scopes"] {
        harness.get_by_role_and_label(Role::Button, title).focus();
        harness.run();
        assert_eq!(harness.state().focused, Some(title));
        harness.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowUp);
        harness.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowDown);
        harness.key_press(Key::ArrowDown);
        harness.run();
        let moved = std::mem::take(&mut harness.state_mut().actions);
        let expected = match title {
            "Exposure" => vec![
                (title, SectionAction::MoveUp),
                (title, SectionAction::MoveDown),
            ],
            _ => Vec::new(),
        };
        assert_eq!(moved, expected, "{title}");
    }
}

/// A press of `key` with `modifiers`, as the window would send it.
fn press(key: Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Only Alt alone moves a header, Option on a Mac: Alt+Shift, kept for floating panels,
/// and Alt with Ctrl or Cmd do not. Two presses in one frame are reported in the order
/// they came (decision 83).
#[test]
fn only_alt_alone_moves_a_header_each_press_in_its_order() {
    let mut harness = movable_and_not();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    let alt = egui::Modifiers::ALT;
    for modifiers in [
        alt | egui::Modifiers::SHIFT,
        alt | egui::Modifiers::COMMAND,
        alt | egui::Modifiers::CTRL,
    ] {
        harness.event(press(Key::ArrowUp, modifiers));
        harness.run();
    }
    assert!(harness.state().actions.is_empty());
    harness.event(press(Key::ArrowDown, alt));
    harness.event(press(Key::ArrowUp, alt));
    harness.run();
    let moved = std::mem::take(&mut harness.state_mut().actions);
    let expected = [SectionAction::MoveDown, SectionAction::MoveUp].map(|a| ("Exposure", a));
    assert_eq!(moved, expected);
}

/// A tool's section and a utility's, closed, one under the other, presets and options
/// asked of both, enabled or not, and what they reported.
fn editing_tool_and_utility(enabled: bool) -> Harness<'static, Vec<SectionAction>> {
    harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, actions: &mut Vec<SectionAction>| {
                for section in [
                    Section::new("Exposure", false).edits(),
                    Section::new("Scopes", false),
                ] {
                    let out = section.presets(enabled).options(enabled).show(ui, |_| {});
                    actions.extend(out.actions);
                }
            },
            Vec::new(),
        )
}

/// A tool's header ends in its options button, drawn disabled even when asked to run,
/// with a tooltip saying why; a utility's runs. Each button is `sizes.section_button` wide,
/// `spacing.section_button_gap` from the next, and the last ends where both headers' do.
#[test]
fn an_editing_tool_s_options_are_disabled_and_a_utility_s_run() {
    let mut harness = editing_tool_and_utility(true);
    harness.run();
    let t = Theme::default();
    let rect = |name: &str| harness.get_by_label(name).rect();
    let reset = rect("Reset Exposure");
    let presets = rect("Exposure presets");
    let options = rect("Exposure options");
    for button in [reset, presets, options] {
        assert_eq!(button.width(), t.sizes.section_button, "{button:?}");
    }
    assert_eq!(presets.left() - reset.right(), t.spacing.section_button_gap);
    assert_eq!(
        options.left() - presets.right(),
        t.spacing.section_button_gap
    );
    assert_eq!(options.right(), rect("Scopes options").right());

    let tool = harness.get_by_label("Exposure options");
    assert!(tool.accesskit_node().is_disabled());
    // Screen readers hear why without a hover.
    assert_eq!(
        tool.accesskit_node().description(),
        Some("No options yet".to_owned())
    );
    tool.hover();
    harness.run();
    harness.get_by_label("No options yet");
    harness.get_by_label("Exposure options").click();
    harness.run();
    assert!(harness.state().is_empty());
    harness.get_by_label("Scopes options").click();
    harness.run();
    assert_eq!(*harness.state(), vec![SectionAction::Options]);
}

/// A utility given a reset, as History's header has, draws it before its options, the
/// gap a tool's buttons keep, reporting `Reset` while it can run and drawn disabled
/// while it cannot.
#[test]
fn a_utility_s_reset_sits_before_its_options() {
    let utility = |enabled: bool| {
        harness()
            .with_size(egui::vec2(400.0, 60.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, actions: &mut Vec<SectionAction>| {
                    let out = Section::new("History", false)
                        .utility_reset("Reset edit")
                        .reset(enabled)
                        .options(false)
                        .show(ui, |_| {});
                    actions.extend(out.actions);
                },
                Vec::new(),
            )
    };
    let mut harness = utility(true);
    harness.run();
    let t = Theme::default();
    let (reset, options) = (
        harness.get_by_label("Reset edit").rect(),
        harness.get_by_label("History options").rect(),
    );
    assert_eq!(reset.width(), t.sizes.section_button);
    assert_eq!(options.left() - reset.right(), t.spacing.section_button_gap);
    harness.get_by_label("Reset edit").click();
    harness.run();
    assert_eq!(*harness.state(), vec![SectionAction::Reset]);

    let mut harness = utility(false);
    harness.run();
    let reset = harness.get_by_label("Reset edit");
    assert!(reset.accesskit_node().is_disabled());
    reset.click();
    harness.run();
    assert!(harness.state().is_empty());
}

/// A utility given a presets button, as the Export tool's header has, draws it between its
/// reset and its options, reporting `Presets` while it can run and drawn disabled while it
/// cannot; given its presets' menu, it opens it and reports the item chosen.
#[test]
fn a_utility_s_presets_button_sits_between_its_reset_and_its_options() {
    let utility = |enabled: bool| {
        harness()
            .with_size(egui::vec2(400.0, 60.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, actions: &mut Vec<SectionAction>| {
                    let out = Section::new("Export", false)
                        .utility_reset("Reset export")
                        .utility_presets("Export presets")
                        .presets(enabled)
                        .options(false)
                        .show(ui, |_| {});
                    actions.extend(out.actions);
                },
                Vec::new(),
            )
    };
    let mut harness = utility(true);
    harness.run();
    let t = Theme::default();
    let (reset, presets, options) = (
        harness.get_by_label("Reset export").rect(),
        harness.get_by_label("Export presets").rect(),
        harness.get_by_label("Export options").rect(),
    );
    assert_eq!(presets.left() - reset.right(), t.spacing.section_button_gap);
    assert_eq!(
        options.left() - presets.right(),
        t.spacing.section_button_gap
    );
    harness.get_by_label("Export presets").click();
    harness.run();
    assert_eq!(*harness.state(), vec![SectionAction::Presets]);

    let mut harness = utility(false);
    harness.run();
    let presets = harness.get_by_label("Export presets");
    assert!(presets.accesskit_node().is_disabled());
    presets.click();
    harness.run();
    assert!(harness.state().is_empty());
}

/// A utility's presets given their menu open it, built as it opens, and report the item
/// chosen in place of `Presets`.
#[test]
fn a_utility_s_presets_menu_opens_and_reports_the_item_chosen() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (actions, chosen): &mut (Vec<SectionAction>, Vec<String>)| {
                let out = Section::new("Export", false)
                    .utility_presets("Export presets")
                    .presets(true)
                    .presets_menu(|| {
                        vec![
                            Item::new("preset-default", "Default settings").into(),
                            Item::new("preset-builtin:for-sharing", "For sharing").into(),
                        ]
                    })
                    .options(false)
                    .show(ui, |_| {});
                actions.extend(out.actions);
                chosen.extend(out.preset);
            },
            (Vec::new(), Vec::new()),
        );
    harness.run();
    harness.get_by_label("Export presets").click();
    harness.run();
    harness.get_by_label("For sharing").click();
    harness.run();
    let (actions, chosen) = harness.state();
    assert!(actions.is_empty());
    assert_eq!(*chosen, ["preset-builtin:for-sharing"]);
}

/// The header's last button's ink, not its box, ends where the rows do, `body_margin` from
/// the section's end: ⋯'s last dot ends 4 of its 24 units inside its box less half its
/// line, which the icon's own test holds.
#[test]
fn the_header_s_ink_ends_where_the_rows_do() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, end: &mut f32| {
                *end = ui.max_rect().right();
                Section::new("Exposure", false).edits().show(ui, |_| {});
            },
            0.0,
        );
    harness.run();
    let t = Theme::default();
    let options = harness.get_by_label("Exposure options").rect();
    let ink = options.right() - (4.0 / 24.0 * Icon::Options.size() - STROKE / 2.0);
    let inset = *harness.state() - ink;
    // egui rounds a widget's rect to 1/32 of a point (`emath::GUI_ROUNDING`).
    assert!(
        (inset - Section::body_margin(&t)).abs() <= egui::emath::GUI_ROUNDING,
        "the ink ends {inset} points from the section's end"
    );
}

/// A tool that is off and renders nothing (decision 32) shows nothing more, but its
/// toggle's description starts with "Not applied" for screen readers; one that is on says
/// nothing of it.
#[test]
fn a_tool_not_applied_says_so_to_screen_readers_alone() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            Section::new("Grain", false)
                .edits()
                .not_applied(true)
                .show(ui, |_| {});
            Section::new("Exposure", false)
                .edits()
                .not_applied(false)
                .show(ui, |_| {});
        });
    harness.run();
    let said = |name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .description()
            .unwrap_or_default()
    };
    assert!(
        said("Grain").starts_with("Not applied"),
        "{}",
        said("Grain")
    );
    assert!(
        !said("Exposure").contains("Not applied"),
        "{}",
        said("Exposure")
    );
}

#[test]
fn a_tool_header_has_no_auto_button() {
    let mut harness = tool(true);
    harness.run();
    assert!(harness.query_by_label("Auto").is_none());
}

#[test]
fn presets_and_options_drawn_disabled_do_not_run() {
    let mut harness = editing_tool_and_utility(false);
    harness.run();
    for name in ["Exposure presets", "Exposure options", "Scopes options"] {
        let button = harness.get_by_label(name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
        button.click();
        harness.run();
    }
    harness.get_by_label("Reset Exposure").click();
    harness.run();
    assert_eq!(*harness.state(), vec![SectionAction::Reset]);
}

/// A tool's header with ⋯ holding a menu, and what it reported: its actions and the item
/// chosen in ⋯.
fn with_options() -> Harness<'static, (Vec<SectionAction>, Vec<String>)> {
    harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (actions, chosen): &mut (Vec<SectionAction>, Vec<String>)| {
                // A widget before the section and one after, so Tab neither starts nor
                // ends at its edges.
                let _ = ui.button("Before");
                let entries = vec![Item::new("section-reset", "Reset").into()];
                let out = Section::new("Exposure", false)
                    .edits()
                    .reset(true)
                    .options(true)
                    .options_menu(entries)
                    .show(ui, |_| {});
                actions.extend(out.actions);
                chosen.extend(out.chosen);
                let _ = ui.button("After");
            },
            (Vec::new(), Vec::new()),
        )
}

/// A header takes no context menu (decision 91): Shift+F10 and the Menu key on it open
/// nothing. Tab from a widget before the section reaches ⋯ on its way to the one after,
/// and Space opens it.
#[test]
fn a_focused_header_opens_no_menu_from_the_keys_and_tab_reaches_its_options() {
    let mut harness = with_options();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .focus();
    harness.run();
    for (modifiers, key) in [
        (egui::Modifiers::SHIFT, Key::F10),
        (egui::Modifiers::NONE, Key::Menu),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        assert!(harness.query_by_role(Role::MenuItem).is_none(), "{key:?}");
        assert_eq!(focused(&harness), "Exposure", "{key:?}");
    }
    assert!(harness.state().0.is_empty());
    // From the widget before the section, Tab goes through it to the one after.
    harness
        .get_by_role_and_label(Role::Button, "Before")
        .focus();
    harness.run();
    let mut stops = Vec::new();
    while stops.len() < 8 && stops.last().is_none_or(|stop| stop != "After") {
        harness.key_press(Key::Tab);
        harness.run();
        stops.push(focused(&harness));
    }
    assert!(
        stops.iter().any(|stop| stop == "Exposure options"),
        "{stops:?}"
    );
    assert_eq!(stops.last().map(String::as_str), Some("After"), "{stops:?}");
    harness
        .get_by_role_and_label(Role::Button, "Exposure options")
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Reset")
        .click();
    harness.run();
    assert_eq!(harness.state().1, ["section-reset"]);
}

/// Tab and screen readers go through a header in the order it is drawn, from its start
/// to its end: a processing tool's rocker, its title, ↺, presets and ⋯; a utility's
/// title, its icon no stop, then ↺, ＋, presets and ⋯.
#[test]
fn tab_and_screen_readers_go_through_a_header_in_the_order_it_is_drawn() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (): &mut ()| {
                let _ = ui.button("Before");
                let options = || vec![Item::new("section-reset", "Reset").into()];
                Section::new("Vignetting", false)
                    .edits()
                    .slot(Slot::Rocker(Rocker::new(
                        RockerForm::On,
                        "Apply Vignetting",
                    )))
                    .presets_menu(options)
                    .options_menu(options())
                    .show(ui, |_| {});
                Section::new("Export", false)
                    .slot(Slot::Icon(Icon::Export))
                    .utility_reset("Reset export")
                    .rows_shown("Rows Shown")
                    .rows_menu(options())
                    .utility_presets("Export presets")
                    .options_menu(options())
                    .show(ui, |_| {});
                let _ = ui.button("After");
            },
            (),
        );
    harness.run();
    let drawn = [
        "Apply Vignetting",
        "Vignetting",
        "Reset Vignetting",
        "Vignetting presets",
        "Vignetting options",
        "Export",
        "Reset export",
        "Rows Shown",
        "Export presets",
        "Export options",
    ];
    harness
        .get_by_role_and_label(Role::Button, "Before")
        .focus();
    harness.run();
    let mut stops = Vec::new();
    while stops.len() < 12 && stops.last().is_none_or(|stop| stop != "After") {
        harness.key_press(Key::Tab);
        harness.run();
        stops.push(focused(&harness));
    }
    assert_eq!(stops.pop().as_deref(), Some("After"), "{stops:?}");
    assert_eq!(stops, drawn);
    let read: Vec<String> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| drawn.contains(&label.as_str()))
        .collect();
    assert_eq!(read, drawn);
}

#[test]
fn the_tabs_switch() {
    let mut harness = tool(true);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    assert_eq!(harness.state().tab, 1);
    assert_eq!(harness.state().actions, vec![SectionAction::Tab(1)]);
}

/// A section with two tabs and the Show as switch, which `second` says the tab has a second
/// view for, showing `shown`; what it last reported is the state.
fn with_switch(shown: ShownAs, second: bool) -> Harness<'static, Option<ShownAs>> {
    harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, chosen: &mut Option<ShownAs>| {
                let out = Section::new("Tone equalizer", true)
                    .edits()
                    .tabs(&["Tones", "Zones"], 0)
                    .show_as(shown, second)
                    .show(ui, |_| {});
                *chosen = chosen.or(out.show_as);
            },
            None,
        )
}

#[test]
fn the_show_as_switch_is_a_radio_group_and_reports_the_other_view() {
    let mut harness = with_switch(ShownAs::Sliders, true);
    harness.run();
    harness.get_by_role_and_label(Role::RadioGroup, "Show as");
    let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
    assert_eq!(sliders.accesskit_node().toggled(), Some(Toggled::True));
    let graph = harness.get_by_role_and_label(Role::RadioButton, "Show as Graph");
    assert_eq!(graph.accesskit_node().toggled(), Some(Toggled::False));
    // The lit view, pressed again, says nothing: it is the view shown already.
    sliders.click();
    harness.run();
    assert_eq!(*harness.state(), None);
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    assert_eq!(*harness.state(), Some(ShownAs::Graph));
}

#[test]
fn the_show_as_switch_names_its_second_view_wheels_for_the_colour_wheels() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, chosen: &mut Option<ShownAs>| {
                let out = Section::new("Colour balance", true)
                    .edits()
                    .tabs(&["Master", "Colour grading"], 1)
                    .show_as(ShownAs::Graph, true)
                    .second_view(SecondView::Wheels)
                    .show(ui, |_| {});
                *chosen = chosen.or(out.show_as);
            },
            None,
        );
    harness.run();
    let wheels = harness.get_by_role_and_label(Role::RadioButton, "Show as Wheels");
    assert_eq!(wheels.accesskit_node().toggled(), Some(Toggled::True));
    assert!(harness.query_by_label("Show as Graph").is_none());
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .click();
    harness.run();
    assert_eq!(*harness.state(), Some(ShownAs::Sliders));
}

#[test]
fn the_show_as_switch_on_a_tab_with_one_view_stays_disabled_showing_its_view() {
    let mut harness = with_switch(ShownAs::Graph, false);
    harness.run();
    let graph = harness.get_by_role_and_label(Role::RadioButton, "Show as Graph");
    assert!(graph.accesskit_node().is_disabled());
    // Still showing the view the other tab chose.
    assert_eq!(graph.accesskit_node().toggled(), Some(Toggled::True));
    let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
    assert!(sliders.accesskit_node().is_disabled());
    sliders.hover();
    harness.run();
    harness.get_by_label("This tab has one view");
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .click();
    harness.run();
    assert_eq!(*harness.state(), None);
}

#[test]
fn the_tab_strip_stops_before_the_show_as_switch() {
    let mut harness = with_switch(ShownAs::Sliders, true);
    harness.run();
    let last = harness.get_by_role_and_label(Role::Tab, "Zones").rect();
    let first = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
    let switch = first.rect();
    assert!(last.right() <= switch.left() + 0.5, "{last:?} {switch:?}");
    // The tab row ends where the switch begins, and the switch's two buttons are side by side.
    let row = harness.get_by_role(Role::TabList).rect();
    assert!(
        (row.right() - switch.left()).abs() < 1.0,
        "{row:?} {switch:?}"
    );
    let graph = harness.get_by_role_and_label(Role::RadioButton, "Show as Graph");
    assert!((switch.right() - graph.rect().left()).abs() < 1.0);
}

/// A tool with one untitled tab draws no tabs, and the strip's row holds the Show as switch
/// alone at its end: no tab list, the switch under the header with the body below it, the
/// keyboard's Tab reaching its two buttons in order, and either one reporting the view.
#[test]
fn the_show_as_switch_has_the_strip_s_row_alone_where_a_tool_has_no_tabs() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, chosen: &mut Option<ShownAs>| {
                let _ = ui.button("Before");
                let out = Section::new("Tone equalizer", true)
                    .edits()
                    .show_as(ShownAs::Sliders, true)
                    .show(ui, |ui| {
                        let _ = ui.button("Body");
                    });
                *chosen = chosen.or(out.show_as);
            },
            None,
        );
    harness.run();
    assert!(harness.query_by_role(Role::TabList).is_none());
    assert!(harness.query_by_role(Role::Tab).is_none());
    let header = harness
        .get_by_role_and_label(Role::Button, "Tone equalizer")
        .rect();
    let sliders = harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .rect();
    let graph = harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .rect();
    let body = harness.get_by_role_and_label(Role::Button, "Body").rect();
    // The row is under the header, the buttons side by side, the body under the row.
    assert!(
        sliders.top() >= header.bottom() - 0.5,
        "{header:?} {sliders:?}"
    );
    assert!((sliders.right() - graph.left()).abs() < 1.0);
    assert!(body.top() >= sliders.bottom() - 0.5, "{sliders:?} {body:?}");
    // Tab goes through both buttons, in order, to the body.
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .focus();
    harness.run();
    let mut stops = vec![focused(&harness)];
    while stops.len() < 4 && stops.last().is_none_or(|stop| stop != "Body") {
        harness.key_press(Key::Tab);
        harness.run();
        stops.push(focused(&harness));
    }
    let at = |name: &str| stops.iter().position(|stop| stop == name);
    assert!(
        at("Show as Sliders") < at("Show as Graph") && at("Show as Graph") < at("Body"),
        "{stops:?}"
    );
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    assert_eq!(*harness.state(), Some(ShownAs::Graph));
}

#[test]
fn a_tab_with_nothing_behind_it_is_disabled_and_says_so() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, actions: &mut Vec<SectionAction>| {
                let out = Section::new("Curves", true)
                    .edits()
                    .tabs(&["Luma", "RGB", "Advanced"], 0)
                    .disabled_tabs(&[1], "Coming in a later version")
                    .show(ui, |_| {});
                actions.extend(out.actions);
            },
            Vec::new(),
        );
    harness.run();
    let later = harness.get_by_role_and_label(Role::Tab, "RGB");
    assert!(later.accesskit_node().is_disabled());
    later.hover();
    harness.run();
    harness.get_by_label("Coming in a later version");
    harness.get_by_role_and_label(Role::Tab, "RGB").click();
    harness.run();
    assert!(harness.state().is_empty());
    // The others still switch.
    harness.get_by_role_and_label(Role::Tab, "Advanced").click();
    harness.run();
    assert_eq!(*harness.state(), vec![SectionAction::Tab(2)]);
}

#[test]
fn a_marked_tab_shows_a_dot_after_its_name_and_says_it_is_set() {
    let names = ["Luma", "RGB", "Red"];
    let tabs = |marked: &'static [usize]| {
        let mut harness = harness()
            .with_size(egui::vec2(400.0, 120.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui(move |ui| {
                Section::new("Curves", true)
                    .edits()
                    .tabs(&names, 0)
                    .marked_tabs(marked)
                    .show(ui, |_| {});
            });
        harness.run();
        let rects: Vec<egui::Rect> = (names.iter())
            .map(|name| harness.get_by_role_and_label(Role::Tab, name).rect())
            .collect();
        let said: Vec<Option<String>> = (names.iter())
            .map(|name| {
                let tab = harness.get_by_role_and_label(Role::Tab, name);
                tab.accesskit_node()
                    .description()
                    .map(|said| said.to_string())
            })
            .collect();
        (rects, said)
    };
    let (plain, unsaid) = tabs(&[]);
    let (marked, said) = tabs(&[1]);
    assert_eq!(unsaid, [None, None, None]);
    assert_eq!(said, [None, Some("Set".to_owned()), None]);
    // The dot takes its room in the marked tab, the others as wide as before.
    let dot = marked[1].width() - plain[1].width();
    assert!((dot - 9.0).abs() < 0.01, "{plain:?} {marked:?}");
    assert_eq!(marked[0], plain[0]);
    assert!((marked[2].width() - plain[2].width()).abs() < 0.01);
}

/// A tool section with `tabs`, at `width` in the Tools panel's body, and the tab chosen.
fn tabbed(tabs: Vec<String>, width: f32, locale: Locale) -> Harness<'static, usize> {
    harness()
        .with_size(egui::vec2(width + 40.0, 160.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_locale(ctx, locale);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            move |ui, tab: &mut usize| {
                let names: Vec<&str> = tabs.iter().map(String::as_str).collect();
                ui.allocate_ui(egui::vec2(width, 140.0), |ui| {
                    PanelBody::new().show(ui, |ui| {
                        let out = Section::new("Tool", true)
                            .edits()
                            .tabs(&names, *tab)
                            .show(ui, |_| {});
                        for action in out.actions {
                            if let SectionAction::Tab(i) = action {
                                *tab = i;
                            }
                        }
                    });
                });
            },
            0,
        )
}

/// Each tab's rectangle, by name, in order, and the row's.
fn tab_rects<State>(
    harness: &Harness<'_, State>,
    names: &[String],
) -> (Vec<egui::Rect>, egui::Rect) {
    let tabs = names
        .iter()
        .map(|name| harness.get_by_role_and_label(Role::Tab, name).rect())
        .collect();
    (tabs, harness.get_by_role(Role::TabList).rect())
}

/// Colour calibration's two tabs in `locale`, Adaptation first.
fn calibration_tabs(locale: Locale) -> Vec<String> {
    let words = apertrust_ui::Translator::new(locale);
    ["adaptation", "mixer"]
        .map(|tab| words.text(&format!("tool-colour_calibration-tab-{tab}")))
        .to_vec()
}

/// A crowded strip of seven tabs, the names of the seven darktable's color calibration
/// has, which the strip's rules are tried on: Curves' five where the locale is the
/// pseudo-locale's, whose words come from the translations.
fn crowded_tabs(locale: Locale) -> Vec<String> {
    match locale {
        Locale::Uk => ["CAT", "R", "G", "B", "Барвистість", "Яскравість", "Сірий"]
            .map(String::from)
            .to_vec(),
        Locale::Pseudo => {
            let words = apertrust_ui::Translator::new(locale);
            ["luma", "rgb", "red", "green", "blue"]
                .map(|tab| words.text(&format!("tool-curves-tab-{tab}")))
                .to_vec()
        }
        _ => ["CAT", "R", "G", "B", "Colourfulness", "Brightness", "Grey"]
            .map(String::from)
            .to_vec(),
    }
}

/// Colour calibration's two tabs, Adaptation and Mixer, are whole with their padding at the
/// Tools panel's narrowest, 240 points, in every language.
#[test]
fn colour_calibration_s_two_tabs_fit_whole_at_the_narrowest_tools_panel() {
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let names = calibration_tabs(locale);
        let mut harness = tabbed(names.clone(), 240.0, locale);
        harness.run();
        let (tabs, _) = tab_rects(&harness, &names);
        for (name, tab) in names.iter().zip(&tabs) {
            let drawn = drawn_name(&harness, name);
            assert!(!drawn.galley.elided, "{name} is cut in {locale:?}");
            // The padding kept at 8 points each end, the name measured SemiBold.
            assert!(
                tab.width() - 16.0 >= drawn.galley.size().x - 0.01,
                "{name} has not its whole padding in {locale:?}: {tab:?}"
            );
        }
        on_one_row(&harness, &names);
    }
}

#[test]
fn each_tab_is_as_wide_as_its_name_from_the_row_s_start() {
    let names = ["Grey", "R", "Colourfulness", "Brightness"].map(String::from);
    let mut harness = tabbed(names.to_vec(), 600.0, Locale::EnGb);
    harness.run();
    let (tabs, row) = tab_rects(&harness, &names);
    // Wider as their names are longer: R, Grey, Brightness, Colourfulness.
    let width = |i: usize| tabs[i].width();
    assert!(
        width(1) < width(0) && width(0) < width(3) && width(3) < width(2),
        "{tabs:?}"
    );
    // The chosen one's name, SemiBold, with 8 points at each end.
    let chosen = drawn_name(&harness, "Grey");
    assert!(
        (width(0) - 16.0 - chosen.galley.size().x).abs() < 0.01,
        "{tabs:?}"
    );
    // One after another from the row's start, the rest of the row empty.
    assert_eq!(tabs[0].left(), row.left());
    for pair in tabs.windows(2) {
        assert!((pair[1].left() - pair[0].right()).abs() < 0.01, "{tabs:?}");
    }
    assert!(tabs[3].right() < row.right() - 300.0, "{tabs:?} in {row:?}");
    for name in &names {
        assert!(!drawn_name(&harness, name).galley.elided, "{name} is cut");
    }
    // Choosing another tab, SemiBold now, moves none of them.
    harness.get_by_role_and_label(Role::Tab, "R").click();
    harness.run();
    assert_eq!(*harness.state(), 1);
    assert_eq!(tab_rects(&harness, &names).0, tabs);
}

/// Curves' five tabs in English and a sixth, Advanced, to crowd the bar.
fn six_tabs() -> Vec<String> {
    let words = apertrust_ui::Translator::new(Locale::EnGb);
    ["luma", "rgb", "red", "green", "blue"]
        .map(|tab| words.text(&format!("tool-curves-tab-{tab}")))
        .into_iter()
        .chain(["Advanced".to_owned()])
        .collect()
}

/// At the Tools panel's 320 points seven crowded tabs and six English tabs
/// are too wide with 8 points at each end: the padding gives way, all tabs alike, and
/// every name stays whole.
#[test]
fn at_the_tools_panel_s_usual_width_the_padding_gives_way_before_the_names() {
    for names in [crowded_tabs(Locale::EnGb), six_tabs()] {
        let mut wide = tabbed(names.clone(), 600.0, Locale::EnGb);
        wide.run();
        let (natural, _) = tab_rects(&wide, &names);
        let mut harness = tabbed(names.clone(), 320.0, Locale::EnGb);
        harness.run();
        let (tabs, row) = tab_rects(&harness, &names);
        // Each tab loses the same room, under 8 points of its 16.
        let lost = natural[0].width() - tabs[0].width();
        assert!(lost > 0.0 && lost <= 8.0, "{names:?}: {lost}");
        for (i, name) in names.iter().enumerate() {
            assert!(
                (natural[i].width() - tabs[i].width() - lost).abs() < 1e-3,
                "{name} is {:?}, {:?} at full width",
                tabs[i],
                natural[i]
            );
            assert!(!drawn_name(&harness, name).galley.elided, "{name} is cut");
        }
        assert!(
            (tabs[names.len() - 1].right() - row.right()).abs() < 0.01,
            "{tabs:?} in {row:?}"
        );
    }
}

/// What a drawn name shows, cut or whole.
fn shown(drawn: &TextShape) -> String {
    drawn
        .galley
        .rows
        .iter()
        .flat_map(|row| row.glyphs.iter().map(|glyph| glyph.chr))
        .collect()
}

/// The tabs one after another on one row from its start, inside it, each name drawn on
/// one line inside its tab, where a wrapped name would run under the tab's line.
fn on_one_row<State>(harness: &Harness<'_, State>, names: &[String]) {
    let (tabs, row) = tab_rects(harness, names);
    for (name, tab) in names.iter().zip(&tabs) {
        assert_eq!(tab.y_range(), row.y_range(), "{name}");
        let drawn = drawn_name(harness, name);
        assert_eq!(drawn.galley.rows.len(), 1, "{name}");
        let drawn = drawn.visual_bounding_rect();
        assert!(
            tab.contains_rect(drawn),
            "{name} drawn over {drawn:?}, outside its tab {tab:?}"
        );
    }
    assert_eq!(tabs[0].left(), row.left());
    for pair in tabs.windows(2) {
        assert!((pair[1].left() - pair[0].right()).abs() < 0.01, "{tabs:?}");
    }
    let last = tabs[tabs.len() - 1];
    assert!(last.right() <= row.right() + 0.01, "{tabs:?} in {row:?}");
}

/// Seven crowded Ukrainian tabs at the Tools panel's narrowest, 240 points: 4
/// points at each end, the names sharing the rest in proportion to their widths, none below
/// its first two characters and an ellipsis, each cut at its end with one; a single letter,
/// R, G or B, and CAT, no wider than "CA…", stay whole with their padding.
#[test]
fn at_the_narrowest_tools_panel_the_tabs_shrink_in_proportion_down_to_two_characters() {
    let names = crowded_tabs(Locale::Uk);
    let mut wide = tabbed(names.clone(), 600.0, Locale::Uk);
    wide.run();
    let (natural, _) = tab_rects(&wide, &names);
    // A name's own width: its tab's at full width, less 8 points at each end.
    let name_width = |i: usize| natural[i].width() - 16.0;
    let mut harness = tabbed(names.clone(), 240.0, Locale::Uk);
    harness.run();
    let (tabs, _) = tab_rects(&harness, &names);
    let ratio = |i: usize| (tabs[i].width() - 8.0) / name_width(i);
    // The names that give way all keep one share of their widths, the least.
    let share = (0..names.len()).map(ratio).fold(f32::INFINITY, f32::min);
    assert!(share < 0.8, "{share}");
    let mut floored = 0;
    for (i, name) in names.iter().enumerate() {
        let drawn = drawn_name(&harness, name);
        let start: String = name.chars().take(2).collect();
        if i < 4 {
            assert!((ratio(i) - 1.0).abs() < 1e-3, "{name} {:?}", tabs[i]);
            assert!(!drawn.galley.elided, "{name}");
            assert_eq!(shown(&drawn), *name);
        } else if (ratio(i) - share).abs() < 1e-3 {
            assert!(drawn.galley.elided, "{name}");
            assert!(shown(&drawn).starts_with(&start), "{name}");
        } else {
            // More than its share, which would leave less than its floor: just that.
            assert_eq!(shown(&drawn), format!("{start}…"), "{name}");
            floored += 1;
        }
    }
    // Сірий, whose share would show "С…".
    assert_eq!(floored, 1, "{tabs:?}");
    on_one_row(&harness, &names);
}

/// Where even the names' floors don't fit, as the pseudo-locale's bracketed ones at 240
/// points, they share the row in proportion to them, still on one row inside it.
#[test]
fn where_even_the_floors_do_not_fit_the_tabs_stay_on_one_row() {
    let names = crowded_tabs(Locale::Pseudo);
    let mut harness = tabbed(names.clone(), 240.0, Locale::Pseudo);
    harness.run();
    for name in &names {
        assert!(drawn_name(&harness, name).galley.elided, "{name}");
    }
    on_one_row(&harness, &names);
}

#[test]
fn a_cut_tab_says_its_whole_name_in_its_tooltip_and_to_screen_readers() {
    let names = crowded_tabs(Locale::Uk);
    let mut harness = tabbed(names.clone(), 240.0, Locale::Uk);
    harness.run();
    // Барвистість, Яскравість and Сірий, after CAT, R, G and B.
    for name in &names[4..] {
        assert!(drawn_name(&harness, name).galley.elided, "{name} is whole");
        // The tab itself carries the whole name for screen readers.
        let tab = harness.get_by_role_and_label(Role::Tab, name);
        tab.hover();
        harness.run();
        assert!(
            harness
                .query_all_by_label(name)
                .any(|node| node.accesskit_node().role() != Role::Tab),
            "no tooltip says {name}"
        );
    }
}

/// What has the keyboard focus, by its accessible name.
fn focused<State>(harness: &Harness<'_, State>) -> String {
    let node = harness.get_by(|node| node.is_focused());
    node.accesskit_node().label().unwrap_or_default()
}

/// The keys move between tabs of any width: the arrows to the neighbour on either side,
/// however narrow, Tab and Shift+Tab in order, Enter or Space choosing.
#[test]
fn the_keys_move_between_tabs_and_choose_one() {
    let names = crowded_tabs(Locale::Uk);
    let mut harness = tabbed(names.clone(), 240.0, Locale::Uk);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, &names[0]).focus();
    harness.run();
    for name in &names[1..] {
        harness.key_press(egui::Key::ArrowRight);
        harness.run();
        assert_eq!(&focused(&harness), name);
    }
    for name in names[..names.len() - 1].iter().rev() {
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert_eq!(&focused(&harness), name);
    }
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert_eq!(focused(&harness), names[1]);
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 1);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    assert_eq!(focused(&harness), names[0]);
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_eq!(*harness.state(), 0);
}

#[test]
fn the_section_peeks_while_the_peek_keys_are_held_over_it_or_its_header_has_focus() {
    let mut harness = tool(true);
    harness.run();
    let header = harness
        .get_by_role_and_label(Role::Button, "White balance")
        .rect();
    harness.hover_at(header.center());
    harness.run();
    assert!(!harness.state().peeking);
    harness.state_mut().peek_held = true;
    harness.run();
    assert!(harness.state().peeking);
    harness.state_mut().peek_held = false;
    harness.run();
    assert!(!harness.state().peeking);

    // Away from the pointer, a section peeks only while its header has focus.
    harness.event(egui::Event::PointerGone);
    harness.state_mut().peek_held = true;
    harness.run();
    assert!(!harness.state().peeking);
    harness
        .get_by_role_and_label(Role::Button, "White balance")
        .focus();
    harness.run();
    assert!(harness.state().peeking);
}

#[test]
fn only_the_section_under_the_pointer_peeks() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 400.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, peeking: &mut [bool; 2]| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, title) in ["White balance", "Exposure"].into_iter().enumerate() {
                    let out = Section::new(title, true).peek(true).show(ui, |ui| {
                        SliderRow::new("Tint", 0.0, -100.0..=100.0)
                            .name(&format!("{title} tint"))
                            .show(ui);
                    });
                    peeking[i] = out.peeking;
                }
            },
            [false; 2],
        );
    harness.run();
    let below = harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .rect();
    harness.hover_at(below.center());
    harness.run();
    assert_eq!(*harness.state(), [false, true]);
    // Over the first section's body, not its header.
    let body = harness
        .get_by_role_and_label(Role::Slider, "White balance tint")
        .rect();
    harness.hover_at(body.center());
    harness.run();
    assert_eq!(*harness.state(), [true, false]);
    // Below both.
    harness.hover_at(egui::pos2(200.0, 395.0));
    harness.run();
    assert_eq!(*harness.state(), [false, false]);
}

/// Six tabs, as a workspace of darktable's four groups has them (decision 38), Photos and
/// History drawn disabled as tabs with nothing behind them, each with its key.
fn tab_bar(width: f32) -> Harness<'static, (usize, bool, Vec<TabBarAction>)> {
    harness()
        .with_size(egui::vec2(width, 240.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, state: &mut (usize, bool, Vec<TabBarAction>)| {
                let tabs: Vec<PanelTab> = [
                    (Icon::Folder, "Photos", false),
                    (Icon::Base, "Base", true),
                    (Icon::Color, "Colour", true),
                    (Icon::Correct, "Correct", true),
                    (Icon::Effect, "Effect", true),
                    (Icon::History, "History", false),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (icon, name, enabled))| PanelTab {
                    icon,
                    name,
                    shortcut: Some(format!("Ctrl+{}", i + 1)),
                    enabled,
                })
                .collect();
                if let Some(action) = TabBar::new(&tabs, state.0, state.1).show(ui) {
                    match action {
                        TabBarAction::Select(i) => state.0 = i,
                        TabBarAction::ShowNames(on) => state.1 = on,
                        TabBarAction::Customise
                        | TabBarAction::Chosen(_)
                        | TabBarAction::Menu(_) => {}
                    }
                    state.2.push(action);
                }
            },
            (1, true, Vec::new()),
        )
}

#[test]
fn a_tab_is_chosen_by_clicking_it() {
    let mut harness = tab_bar(440.0);
    harness.run();
    assert!(harness.query_by_label("More tabs").is_none());
    harness.get_by_role_and_label(Role::Tab, "Correct").click();
    harness.run();
    assert_eq!(harness.state().0, 3);
}

/// A right-click on a tab's icon, one drawn disabled too, or on the bar's empty end asks
/// for the tab bar's menu at the pointer, on that tab or none, choosing no tab; Shift+F10
/// on a focused tab asks for it under the tab, with the tab as its opener (decision 96).
#[test]
fn the_tab_bar_asks_for_its_menu_on_a_right_click_or_the_keys() {
    let mut harness = tab_bar(440.0);
    harness.run();
    let right_click = |harness: &mut Harness<'_, (usize, bool, Vec<TabBarAction>)>, at| {
        harness.hover_at(at);
        harness.run();
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        harness.run();
        harness.state_mut().2.pop()
    };
    let tab = |harness: &Harness<'_, _>, name| {
        let node = harness.get_by_role_and_label(Role::Tab, name);
        node.rect()
    };
    let correct = tab(&harness, "Correct").center();
    let history = tab(&harness, "History");
    let options = harness.get_by_label("Tab options").rect();
    let end = egui::pos2((history.right() + options.left()) / 2.0, history.center().y);
    assert!(end.x > history.right() + 2.0 && end.x < options.left());
    let asked = [(correct, Some(3)), (history.center(), Some(5)), (end, None)];
    for (at, on) in asked {
        let menu = TabMenu {
            tab: on,
            at,
            opener: None,
        };
        assert_eq!(
            right_click(&mut harness, at),
            Some(TabBarAction::Menu(menu))
        );
        assert_eq!(harness.state().0, 1, "no tab chosen");
    }
    let node = harness.get_by_role_and_label(Role::Tab, "Correct");
    node.focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::F10);
    harness.run();
    let Some(TabBarAction::Menu(menu)) = harness.state().2.last() else {
        panic!("asked for no menu: {:?}", harness.state().2);
    };
    assert_eq!(menu.tab, Some(3));
    assert_eq!(menu.at, tab(&harness, "Correct").left_bottom());
    assert!(menu.opener.is_some());
}

#[test]
fn tabs_that_do_not_fit_are_in_the_more_menu() {
    let mut harness = tab_bar(220.0);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Effect")
            .is_none()
    );
    harness.get_by_label("More tabs").click();
    harness.run();
    harness.get_by_label("Effect").click();
    harness.run();
    assert_eq!(harness.state().2, vec![TabBarAction::Select(4)]);
}

/// Photos and History, with nothing behind them yet: drawn disabled, reported so to
/// screen readers, never chosen, in the bar or under », and saying they are to come,
/// with no key.
#[test]
fn a_tab_with_nothing_behind_it_cannot_be_chosen_and_says_it_is_to_come() {
    let mut harness = tab_bar(440.0);
    harness.run();
    let photos = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert!(photos.accesskit_node().is_disabled());
    assert_eq!(photos.accesskit_node().data().keyboard_shortcut(), None);
    let base = harness.get_by_role_and_label(Role::Tab, "Base");
    assert!(!base.accesskit_node().is_disabled());
    assert_eq!(
        base.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+2")
    );
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    assert_eq!(harness.state().0, 1);
    assert!(harness.state().2.is_empty());
    harness.get_by_role_and_label(Role::Tab, "Photos").hover();
    harness.run();
    assert!(
        harness
            .query_by_label("Photos: coming in a later version")
            .is_some()
    );
    // History is under » in a narrow bar, disabled there too.
    let mut harness = tab_bar(220.0);
    harness.run();
    harness.get_by_label("More tabs").click();
    harness.run();
    let history = harness.get_by_label("History");
    assert!(history.accesskit_node().is_disabled());
    history.click();
    harness.run();
    assert_eq!(harness.state().0, 1);
    assert!(harness.state().2.is_empty());
}

/// Without names the tiles are 36 by 32 points, so the tab bar is as deep as the
/// viewer bar beside it; with names they keep their 52.
#[test]
fn without_names_the_tab_bar_is_as_deep_as_the_viewer_bar() {
    for (names, expected) in [(false, None), (true, Some(52.0 + 4.0))] {
        let mut harness = harness()
            .with_size(egui::vec2(320.0, 120.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                move |ui, state: &mut (f32, f32)| {
                    let tabs: Vec<PanelTab> = [Icon::Folder, Icon::Base, Icon::History]
                        .into_iter()
                        .map(|icon| PanelTab {
                            icon,
                            name: "Tab",
                            shortcut: None,
                            enabled: true,
                        })
                        .collect();
                    let top = ui.cursor().top();
                    let _ = TabBar::new(&tabs, 0, names).show(ui);
                    state.0 = ui.min_rect().bottom() - top;
                    state.1 = apertrust_ui::components::ViewerBar::height(ui.ctx());
                },
                (0.0, 0.0),
            );
        harness.run();
        let (bar, central) = *harness.state();
        assert_eq!(bar, expected.unwrap_or(central), "names {names}");
    }
}

/// A tab given the focus takes it that frame, as one a section moved to does (decision 83);
/// one drawn disabled gives it to ⋮, and one folded under » to ».
#[test]
fn a_tab_given_the_focus_takes_it() {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, focus: &mut Option<usize>| {
                let tabs: Vec<PanelTab> = [
                    ("Photos", Icon::Folder, true),
                    ("Adjust", Icon::Base, true),
                    ("Detail", Icon::Detail, false),
                    ("Raw", Icon::Raw, true),
                    ("Effect", Icon::Effect, true),
                    ("History", Icon::History, true),
                ]
                .into_iter()
                .map(|(name, icon, enabled)| PanelTab {
                    icon,
                    name,
                    shortcut: None,
                    enabled,
                })
                .collect();
                let _ = TabBar::new(&tabs, 0, true).focus(focus.take()).show(ui);
            },
            None,
        );
    harness.run();
    let adjust = |h: &Harness<'_, Option<usize>>| {
        let tab = h.get_by_role_and_label(Role::Tab, "Adjust");
        tab.accesskit_node().is_focused()
    };
    assert!(!adjust(&harness));
    *harness.state_mut() = Some(1);
    harness.run();
    assert!(adjust(&harness));
    let focused = |h: &Harness<'_, Option<usize>>, label: &str| {
        h.get_by_label(label).accesskit_node().is_focused()
    };
    *harness.state_mut() = Some(2);
    harness.run();
    assert!(focused(&harness, "Tab options"));
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "History")
            .is_none()
    );
    *harness.state_mut() = Some(5);
    harness.run();
    assert!(focused(&harness, "More tabs"));
}

#[test]
fn the_options_menu_hides_tab_names_and_opens_customise() {
    let mut harness = tab_bar(440.0);
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Show tab names").click();
    harness.run();
    assert_eq!(harness.state().2, vec![TabBarAction::ShowNames(false)]);
    assert!(!harness.state().1);
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Customise tabs…").click();
    harness.run();
    assert_eq!(harness.state().2.last(), Some(&TabBarAction::Customise));
}

/// ⋮ holds the app's items first, a submenu among them, before its own: Workspace ▸ as the
/// app hands it in, the one shown checked and one that cannot be chosen disabled with its
/// reason; a choice inside it is reported by its id (decision 96).
#[test]
fn the_options_menu_holds_the_app_s_items_first_and_reports_the_one_chosen() {
    let mut harness = harness()
        .with_size(egui::vec2(440.0, 320.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, chosen: &mut Vec<TabBarAction>| {
                let tabs = [PanelTab {
                    icon: Icon::Folder,
                    name: "Photos",
                    shortcut: None,
                    enabled: true,
                }];
                let workspaces = vec![
                    Item::new("workspace-default", "Default")
                        .checked(true)
                        .into(),
                    Item::new("workspace-essentials", "Essentials")
                        .checked(false)
                        .into(),
                    Item::new("workspace-portraits", "Portraits")
                        .checked(false)
                        .enabled(false)
                        .tip("Set by --conf for this run")
                        .into(),
                ];
                let items = vec![
                    Item::new("tools-panel-show-hidden", "Show hidden tools")
                        .checked(false)
                        .into(),
                    Submenu::new("menu-workspace", "Workspace", workspaces).into(),
                ];
                let bar = TabBar::new(&tabs, 0, true).items(items);
                if let Some(action) = bar.show(ui) {
                    chosen.push(action);
                }
            },
            Vec::new(),
        );
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let top = |label: &str| harness.get_by_label(label).rect().top();
    assert!(top("Show hidden tools") < top("Workspace"));
    assert!(top("Workspace") < top("Show tab names"));
    harness.get_by_label("Workspace").click();
    harness.run();
    let default = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Default");
    assert_eq!(
        default.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert!(
        harness
            .get_by_label("Portraits")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Essentials").click();
    harness.run();
    assert_eq!(
        harness.state(),
        &vec![TabBarAction::Chosen("workspace-essentials".to_owned())]
    );
}

/// » is a pull-down of the popup service: a list of menu items, a tab that cannot be chosen
/// disabled and saying it is to come, the keys and the focus as every popup has them.
#[test]
fn the_more_menu_is_a_popup_list_and_gives_the_focus_back() {
    let mut harness = tab_bar(220.0);
    harness.run();
    // A pull-down's button says it has a menu and whether it is open (`pull_down`).
    let expanded = |harness: &Harness<'_, _>| {
        let data = harness
            .get_by_role_and_label(Role::Button, "More tabs")
            .accesskit_node();
        assert_eq!(data.data().has_popup(), Some(HasPopup::Menu));
        data.data().is_expanded()
    };
    assert_eq!(expanded(&harness), Some(false));
    // Focused as a key left it, so the list can give the focus back.
    harness.get_by_label("More tabs").focus();
    harness.run();
    harness.get_by_label("More tabs").click();
    harness.run();
    assert_eq!(expanded(&harness), Some(true));
    let menu = harness.get_by_role(Role::Menu);
    assert_eq!(menu.accesskit_node().label().as_deref(), Some("More tabs"));
    let effect = harness.get_by_role_and_label(Role::MenuItem, "Effect");
    assert!(!effect.accesskit_node().is_disabled());
    let history = harness.get_by_role_and_label(Role::MenuItem, "History");
    assert!(history.accesskit_node().is_disabled());
    // The keys: the first line that can be chosen has the focus, ↓ stays on the one, Esc
    // closes the list with the focus back on the button.
    assert_eq!(focused(&harness), "Colour");
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(focused(&harness), "Correct");
    harness
        .get_by_role_and_label(Role::MenuItem, "History")
        .hover();
    harness.run();
    assert!(
        harness
            .query_by_label("History: coming in a later version")
            .is_some()
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none());
    assert_eq!(focused(&harness), "More tabs");
    assert_eq!(expanded(&harness), Some(false));
    assert!(harness.state().2.is_empty());
    // Opened again, Enter chooses its first line.
    harness.get_by_label("More tabs").click();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().2, vec![TabBarAction::Select(2)]);
    assert!(harness.query_by_role(Role::Menu).is_none());
}

/// ⋮ holds items only: Show tab names is an item with a check mark, not a checkbox.
#[test]
fn the_options_menu_is_a_popup_list_with_a_checked_item() {
    let mut harness = tab_bar(440.0);
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    assert!(harness.query_by_role(Role::CheckBox).is_none());
    let names = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Show tab names");
    assert_eq!(names.accesskit_node().toggled(), Some(Toggled::True));
    let customise = harness.get_by_role_and_label(Role::MenuItem, "Customise tabs…");
    assert!(!customise.accesskit_node().is_disabled());
    assert_eq!(focused(&harness), "Show tab names");
    // Choosing it toggles the setting and closes the menu.
    names.click();
    harness.run();
    assert_eq!(harness.state().2, vec![TabBarAction::ShowNames(false)]);
    assert!(harness.query_by_role(Role::Menu).is_none());
    // Opened again, it is unchecked; Esc gives the focus back to the button.
    harness.get_by_label("Tab options").focus();
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let names = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Show tab names");
    assert_eq!(names.accesskit_node().toggled(), Some(Toggled::False));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none());
    assert_eq!(focused(&harness), "Tab options");
    assert_eq!(harness.state().2.len(), 1);
}

#[test]
fn customise_tabs_is_a_disabled_item_while_it_cannot_run() {
    let mut harness = harness()
        .with_size(egui::vec2(440.0, 240.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, chosen: &mut Vec<TabBarAction>| {
                let tabs = [PanelTab {
                    icon: Icon::Base,
                    name: "Base",
                    shortcut: None,
                    enabled: true,
                }];
                if let Some(action) = TabBar::new(&tabs, 0, true).customise(false).show(ui) {
                    chosen.push(action);
                }
            },
            Vec::new(),
        );
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let customise = harness.get_by_role_and_label(Role::MenuItem, "Customise tabs…");
    assert!(customise.accesskit_node().is_disabled());
    customise.click();
    harness.run();
    assert!(harness.state().is_empty());
}

/// Edit's tabs, as the app has them (decision 38).
const TAB_IDS: [(Icon, &str); 7] = [
    (Icon::Photos, "tab-photos"),
    (Icon::Sliders, "tab-adjust"),
    (Icon::Detail, "tab-detail"),
    (Icon::Compass, "tab-geometry"),
    (Icon::Sparkles, "tab-effects"),
    (Icon::Raw, "tab-raw"),
    (Icon::History, "tab-history"),
];

/// The Tools panel's tabs, named in `locale`, in a panel wide enough to show all seven. A
/// disabled tab's name is measured and drawn as any other's, so every tab here can be
/// chosen.
fn named_tabs(locale: Locale) -> Harness<'static> {
    harness()
        .with_size(egui::vec2(520.0, 120.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_locale(ctx, locale);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui(|ui| {
            let names: Vec<String> = TAB_IDS
                .iter()
                .map(|(_, id)| apertrust_ui::tr(ui.ctx(), id))
                .collect();
            let tabs: Vec<PanelTab> = TAB_IDS
                .iter()
                .zip(&names)
                .map(|((icon, _), name)| PanelTab {
                    icon: *icon,
                    name,
                    shortcut: None,
                    enabled: true,
                })
                .collect();
            TabBar::new(&tabs, 1, true).show(ui);
        })
}

/// The text the tab bar drew for the tab called `name`.
fn drawn_name<State>(harness: &Harness<'_, State>, name: &str) -> TextShape {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == name => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"))
}

#[test]
fn long_tab_names_fit_their_tiles_and_keep_their_full_names() {
    let mut harness = named_tabs(Locale::Pseudo);
    harness.run();
    let translator = apertrust_ui::Translator::new(Locale::Pseudo);
    let mut shortened = Vec::new();
    for (_, id) in TAB_IDS {
        let name = translator.text(id);
        let tile = harness.get_by_role_and_label(Role::Tab, &name).rect();
        let text = drawn_name(&harness, &name);
        // Shrunk to fit whole, not shortened: at 9 points, the most the names may shrink,
        // as `docs/gui.md` (Translation) says; Geometry's, 40% longer, still ends in an
        // ellipsis inside its tile.
        if text.galley.elided {
            shortened.push(id);
        }
        let size = text.galley.job.sections[0].format.font_id.size;
        let caption = Theme::default().text.caption;
        assert_eq!(size, caption - 2.0, "{name}");
        let drawn = text.visual_bounding_rect();
        assert!(
            drawn.left() >= tile.left() && drawn.right() <= tile.right(),
            "{name} is drawn over {drawn:?}, wider than its tile {tile:?}"
        );
        // The full name in the tooltip, as well as the tab's for screen readers.
        harness.get_by_role_and_label(Role::Tab, &name).hover();
        harness.run();
        assert!(
            harness
                .query_all_by_label(&name)
                .any(|node| node.accesskit_node().role() != Role::Tab),
            "no tooltip says {name}"
        );
    }
    assert_eq!(shortened, ["tab-geometry"]);
}

#[test]
fn a_name_too_long_to_shrink_into_its_tile_ends_in_an_ellipsis() {
    let name = "A tab whose name no tile could hold";
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(move |ui| {
            let tabs = [
                PanelTab {
                    icon: Icon::Base,
                    name,
                    shortcut: None,
                    enabled: true,
                },
                PanelTab {
                    icon: Icon::Color,
                    name: "Colour",
                    shortcut: None,
                    enabled: true,
                },
            ];
            TabBar::new(&tabs, 1, true).show(ui);
        });
    harness.run();
    let tile = harness.get_by_role_and_label(Role::Tab, name).rect();
    let drawn = drawn_name(&harness, name);
    assert!(drawn.galley.elided);
    let drawn = drawn.visual_bounding_rect();
    assert!(drawn.left() >= tile.left() && drawn.right() <= tile.right());
    // Its neighbour shrinks with it, and fits whole.
    let colour = drawn_name(&harness, "Colour");
    assert!(!colour.galley.elided);
    assert!(colour.galley.job.sections[0].format.font_id.size < Theme::default().text.caption);
}

#[test]
fn tab_names_that_fit_keep_the_theme_s_size() {
    let mut harness = named_tabs(Locale::EnGb);
    harness.run();
    let caption = Theme::default().text.caption;
    for name in [
        "Photos", "Adjust", "Detail", "Geometry", "Effects", "Raw", "History",
    ] {
        let drawn = drawn_name(&harness, name);
        assert!(!drawn.galley.elided, "{name} is shortened");
        let format = &drawn.galley.job.sections[0].format;
        assert_eq!(format.font_id.size, caption, "{name}");
        assert_eq!(format.extra_letter_spacing, 0.0, "{name}");
    }
}

/// The longest Ukrainian tool title, Highlight reconstruction's, in a section at the Tools
/// panel's narrowest, 240 points, with every button a header has: cut at its end before the
/// buttons, and whole in its tooltip and to screen readers.
#[test]
fn a_long_title_is_cut_before_the_header_s_buttons_at_the_narrowest_tools_panel() {
    let words = apertrust_ui::Translator::new(Locale::Uk);
    let title = words.text("tool-highlights-title");
    let shown = title.clone();
    let mut harness = harness()
        .with_size(egui::vec2(280.0, 120.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_locale(ctx, Locale::Uk);
        })
        .build_ui(move |ui| {
            ui.allocate_ui(egui::vec2(240.0, 100.0), |ui| {
                Section::new(&shown, false).edits().show(ui, |_| {});
            });
        });
    harness.run();
    // Screen readers hear it whole.
    let toggle = harness.get_by_role_and_label(Role::Button, &title).rect();
    let drawn = drawn_name(&harness, &title);
    assert!(drawn.galley.elided, "{title} fits whole");
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("section", &title);
    let reset = harness
        .get_by_role_and_label(Role::Button, &words.text_with("section-reset", Some(&args)))
        .rect();
    let end = drawn.visual_bounding_rect().right();
    assert!(
        end <= toggle.right() && toggle.right() <= reset.left(),
        "{end} before {toggle:?} before {reset:?}"
    );
    // The tooltip has it whole, on a line of its own before what the header does.
    harness.get_by_role_and_label(Role::Button, &title).hover();
    harness.run();
    assert!(
        harness
            .query_by_label_contains(&format!("{title}\n"))
            .is_some(),
        "no tooltip says {title}"
    );
}

/// Ukrainian's and Polish's names for Edit's tabs, set as written, fit whole at the
/// theme's size, shrinking no further than they need (decision 38).
#[test]
fn ukrainian_and_polish_names_shrink_no_further_than_they_need() {
    let caption = Theme::default().text.caption;
    for (locale, size) in [(Locale::Uk, caption), (Locale::Pl, caption)] {
        let mut harness = named_tabs(locale);
        harness.run();
        let translator = apertrust_ui::Translator::new(locale);
        for (_, id) in TAB_IDS {
            let name = translator.text(id);
            let tile = harness.get_by_role_and_label(Role::Tab, &name).rect();
            let drawn = drawn_name(&harness, &name);
            assert!(!drawn.galley.elided, "{name} is shortened");
            let format = &drawn.galley.job.sections[0].format;
            assert_eq!(format.font_id.size, size, "{name}");
            assert_eq!(format.extra_letter_spacing, 0.0, "{name}");
            let drawn = drawn.visual_bounding_rect();
            assert!(
                drawn.left() >= tile.left() && drawn.right() <= tile.right(),
                "{name} is drawn over {drawn:?}, wider than its tile {tile:?}"
            );
        }
    }
}

/// An open tool of one toggle, with the tabs asked for, in a 400-point window.
fn rhythm(tabs: &'static [&'static str]) -> Harness<'static> {
    harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(move |ui| {
            // A tool panel stacks its rows with no item spacing.
            ui.spacing_mut().item_spacing.y = 0.0;
            Section::new("Exposure", true)
                .edits()
                .tabs(tabs, 0)
                .show(ui, |ui| {
                    apertrust_ui::components::ToggleRow::new("Use camera bias", true).show(ui);
                });
        })
}

/// The tool header is 34 points (`sizes.section_header`) and all of it is the click
/// target; the buttons are centred in it.
#[test]
fn the_header_is_thirty_four_points_and_clickable_all_over() {
    let t = Theme::default();
    assert_eq!(t.sizes.section_header, 34.0);
    let mut harness = tool(false);
    harness.run();
    let toggle = harness
        .get_by_role_and_label(Role::Button, "White balance")
        .rect();
    assert_eq!(toggle.height(), t.sizes.section_header);
    let reset = harness.get_by_label("Reset White balance").rect();
    assert!(
        (reset.center().y - toggle.center().y).abs() < 0.01,
        "{reset:?} in {toggle:?}"
    );
    for y in [toggle.top() + 0.5, toggle.bottom() - 0.5] {
        let at = egui::pos2(toggle.left() + 40.0, y);
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run();
        harness.state_mut().open = false;
    }
    assert_eq!(harness.state().actions, vec![SectionAction::Toggle; 2]);
}

/// Without tabs the first row starts 4 points under the header (`spacing.xs`).
#[test]
fn a_tool_without_tabs_starts_four_points_under_its_header() {
    let t = Theme::default();
    let mut harness = rhythm(&[]);
    harness.run();
    let header = harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .rect();
    let row = harness
        .get_by_role_and_label(Role::Switch, "Use camera bias")
        .rect();
    // The switch's row is 26 points.
    let first = row.center().y - t.sizes.panel_line / 2.0;
    assert!(
        (first - (header.bottom() + t.spacing.xs)).abs() < 0.01,
        "{header:?} then {row:?}"
    );
}

/// With tabs the strip is a row high (26) right under the header, and the first name is
/// on the content's 12-point edge.
#[test]
fn the_tab_strip_is_a_row_high_and_its_first_name_is_on_the_content_edge() {
    let t = Theme::default();
    let mut harness = rhythm(&["Basic", "Advanced"]);
    harness.run();
    let header = harness
        .get_by_role_and_label(Role::Button, "Exposure")
        .rect();
    let strip = harness.get_by_role(Role::TabList).rect();
    assert_eq!(strip.height(), t.sizes.row);
    assert!(
        (strip.top() - header.bottom()).abs() < 0.01,
        "{header:?} {strip:?}"
    );
    let edge = header.left() - t.spacing.xxs + t.spacing.l;
    let left = drawn_name(&harness, "Basic").pos.x;
    assert!((left - edge).abs() < 0.01, "{left} against the edge {edge}");
}

/// The section body's rectangle, the panel's height and where the section starts.
type Listed = (egui::Rect, f32, f32);

/// A section of `lines` lines, in a [`section_list`] where `list`, then a line after it,
/// in the Tools panel's body where `panel`, recording the section body's rectangle, the
/// panel's height and where the section starts.
fn listed(lines: usize, list: bool, panel: bool) -> Harness<'static, Listed> {
    harness()
        .with_size(egui::vec2(320.0, 700.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, (body, height, top): &mut Listed| {
                *height = ui.available_height();
                *top = ui.cursor().top();
                let mut sections = |ui: &mut egui::Ui| {
                    Section::new("Listed", true).show(ui, |ui| {
                        *body = ui.max_rect();
                        let rows = |ui: &mut egui::Ui| {
                            for i in 0..lines {
                                ui.label(format!("Line {i}"));
                            }
                        };
                        if list {
                            section_list(ui, "lines", rows);
                        } else {
                            rows(ui);
                        }
                    });
                    ui.label("After the section");
                };
                if panel {
                    PanelBody::new().show(ui, sections);
                } else {
                    sections(ui);
                }
            },
            (egui::Rect::NOTHING, 0.0, 0.0),
        )
}

/// Where the line after the section starts.
fn end(harness: &Harness<'_, Listed>) -> f32 {
    harness.get_by_label("After the section").rect().top()
}

/// A short list ends right after its last row, the section as high as with its rows
/// drawn straight into its body.
#[test]
fn a_short_section_list_leaves_no_space_under_its_last_row() {
    for panel in [true, false] {
        let mut listed_rows = listed(3, true, panel);
        listed_rows.run();
        let mut plain = listed(3, false, panel);
        plain.run();
        assert_eq!(end(&listed_rows), end(&plain), "panel {panel}");
    }
}

/// A list inside a section grows until the section is two thirds of the Tools panel's
/// body, its header included, or the list `sizes.section_list` outside one, and scrolls
/// beyond; its scroll bar shows only with the pointer over the list, and then in the body's
/// end margin.
#[test]
fn a_long_section_list_stops_at_its_cap_scrolls_and_floats_its_bar_in_the_end_margin() {
    let mut short = listed(3, true, true);
    short.run();
    let mut long = listed(60, true, true);
    long.run();
    assert!(end(&short) < end(&long));
    // The section, from its header to its hairline, is two thirds of the panel high; the
    // line after it follows by the item spacing.
    let t = apertrust_ui::theme(&long.ctx);
    let (_, height, top) = *long.state();
    let two_thirds = height * 2.0 / 3.0;
    let tall = end(&long) - top;
    assert!(
        tall >= two_thirds - 0.5 && tall < two_thirds + t.spacing.l,
        "{tall} against {two_thirds}"
    );
    let first = long.get_by_label("Line 0").rect();
    // Outside the panel, `sizes.section_list`.
    let mut alone = listed(60, true, false);
    alone.run();
    let tall = end(&alone) - alone.get_by_label("Line 0").rect().top();
    assert!(tall >= t.sizes.section_list, "{tall}");
    assert!(tall < t.sizes.section_list + 2.0 * t.spacing.l, "{tall}");

    // Painted in the body's end margin, with some colour: the bar.
    let body = long.state().0;
    let margin = egui::Rangef::new(body.right(), body.right() + Section::body_margin(&t));
    let bar = |harness: &Harness<'_, Listed>| {
        harness
            .output()
            .shapes
            .iter()
            .any(|shape| match &shape.shape {
                egui::Shape::Rect(rect) => {
                    rect.fill.a() > 0
                        && rect.rect.width() > 0.0
                        && margin.contains(rect.rect.left())
                        && margin.contains(rect.rect.right())
                }
                _ => false,
            })
    };
    assert!(!bar(&long), "hidden with the pointer away");
    long.hover_at(first.center());
    long.run_steps(20);
    assert!(bar(&long), "shown with the pointer over the list");
    // A list that fits has none.
    short.hover_at(short.get_by_label("Line 0").rect().center());
    short.run_steps(20);
    assert!(!bar(&short));

    // The lines scroll under the wheel, the section staying as it was.
    let before = end(&long);
    assert!(long.get_by_label("Line 59").rect().top() > before);
    long.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -4000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    long.run_steps(60);
    assert!(long.get_by_label("Line 59").rect().bottom() < end(&long));
    assert_eq!(end(&long), before);
}

/// A section of `lines` labels in the Tools panel's body, its header drawn apart and kept
/// over the scrolling body where `apart`, else as any section.
fn utility(lines: usize, apart: bool) -> Harness<'static> {
    harness()
        .with_size(egui::vec2(300.0, 240.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(move |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let rows = |ui: &mut egui::Ui| {
                for line in 0..lines {
                    ui.label(format!("Line {line}"));
                }
            };
            let section = || Section::new("History", true).utility_reset("Reset edit");
            if apart {
                PanelBody::new()
                    .header(|ui| {
                        section().show_header(ui);
                    })
                    .show(ui, |ui| section_body(ui, rows));
            } else {
                PanelBody::new().show(ui, |ui| {
                    section().show(ui, rows);
                });
            }
        })
}

/// A header drawn apart lays its body out as any section's, and stays at the top while
/// the body scrolls under it.
#[test]
fn a_header_drawn_apart_stays_over_its_body_as_it_scrolls() {
    let mut whole = utility(3, false);
    let mut apart = utility(3, true);
    whole.run();
    apart.run();
    let at = |harness: &Harness<'_>, label: &str| harness.get_by_label(label).rect();
    assert_eq!(at(&apart, "Line 0"), at(&whole, "Line 0"));
    assert_eq!(at(&apart, "Line 2"), at(&whole, "Line 2"));
    let header = |harness: &Harness<'_>| {
        harness
            .get_by_role_and_label(Role::Button, "History")
            .rect()
    };
    assert_eq!(header(&apart), header(&whole));
    // A long body scrolls under the header, which stays where it was.
    let mut long = utility(40, true);
    long.run();
    let top = header(&long);
    long.get_by_label("Line 39").scroll_to_me();
    long.run();
    assert_eq!(header(&long), top);
    assert!(at(&long, "Line 39").bottom() <= 240.0);
    assert!(at(&long, "Line 0").top() < top.bottom());
}

/// Two groups, a collapsible one and an options one, each with a wand and an eye at its
/// header's end, and a third, collapsible, with a warning button before them: whether each
/// is open, how often each was opened or closed, and the end items pressed as `(group,
/// item)`.
#[derive(Default)]
struct Ends {
    open: [bool; 3],
    toggles: [usize; 3],
    pressed: Vec<(usize, usize, EndAction)>,
    /// Whether the wand is enabled.
    stopped: bool,
}

fn group_ends() -> Harness<'static, Ends> {
    harness()
        .with_size(egui::vec2(344.0, 240.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, state: &mut Ends| {
                let t = apertrust_ui::theme(ui.ctx());
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, t.colors.panel);
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new().inner_margin(t.spacing.l).show(ui, |ui| {
                    for (i, title) in ["Zones", "Details", "Margins"].into_iter().enumerate() {
                        let ends = vec![
                            EndItem::Icon {
                                icon: Icon::WandSparkles,
                                name: "Fit to photo",
                                promise: Some("Fits the options to the photo."),
                                enabled: !state.stopped,
                            },
                            EndItem::Mode {
                                icon: Icon::Eye,
                                name: "Show zones",
                                tip: "Shows the zones on the photo.",
                                on: false,
                                enabled: true,
                            },
                        ];
                        let mut group = CollapsibleGroup::new(title, state.open[i])
                            .options(i == 1)
                            .set(i % 2)
                            .ends(ends);
                        if i == 2 {
                            group = group.end_warning("Two margins are cropped", Vec::new());
                        }
                        let out = group.show_with(ui, |ui| {
                            SliderRow::new("Feather", 0.0, -1.0..=1.0).show(ui);
                        });
                        if out.toggled {
                            state.open[i] = !state.open[i];
                            state.toggles[i] += 1;
                        }
                        if let Some((item, action)) = out.end {
                            state.pressed.push((i, item, action));
                        }
                    }
                });
            },
            Ends::default(),
        )
}

/// A collapsible and an options group's header with a wand and an eye, closed and open, and
/// a warning button before them: the buttons at the right end before the chevron, the
/// hairline ending before them.
#[test]
fn a_group_s_header_draws_its_buttons_at_its_right_end() {
    let mut harness = group_ends();
    harness.state_mut().open = [true, false, false];
    harness.run();
    harness.snapshot("group-header-buttons");
}

/// A press on a header button runs its action and leaves the group as it was, open or
/// closed; one on the header beside the buttons still opens it.
#[test]
fn a_press_on_a_header_button_leaves_the_group_open_or_closed_as_it_was() {
    for open in [false, true] {
        let mut harness = group_ends();
        harness.state_mut().open = [open; 3];
        harness.run();
        // Each group's wand, then its eye, in the order the page draws them.
        for group in 0..3 {
            for name in ["Fit to photo", "Show zones"] {
                let button = harness
                    .query_all_by_role_and_label(Role::Button, name)
                    .nth(group)
                    .expect("a button");
                button.click();
                harness.run();
            }
        }
        let state = harness.state();
        assert_eq!(state.toggles, [0; 3], "open {open}");
        assert_eq!(state.open, [open; 3], "open {open}");
        let pressed: Vec<(usize, usize)> = state.pressed.iter().map(|p| (p.0, p.1)).collect();
        assert_eq!(
            pressed,
            [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)],
            "open {open}"
        );
        assert!(state.pressed.iter().all(|p| p.2 == EndAction::Pressed));
    }
}

/// The header beside its buttons is still the group's button: a press there opens and closes
/// it, and reports no end item.
#[test]
fn a_press_on_the_header_beside_the_buttons_still_opens_the_group() {
    let mut harness = group_ends();
    harness.run();
    let row = harness.get_by_role_and_label(Role::Button, "Zones").rect();
    for n in 0..2 {
        // The title's start, clear of the buttons at the other end.
        let at = row.left_center() + egui::vec2(10.0, 0.0);
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run();
        assert_eq!(harness.state().toggles[0], n + 1);
        assert_eq!(harness.state().open[0], n == 0);
    }
    assert!(harness.state().pressed.is_empty());
}

/// Every end is a button of its own to screen readers, named by its name, apart from the
/// header's, with its promise as its description, in the order they are drawn, and Tab goes
/// from the header to each end and then to the next group's.
#[test]
fn the_header_and_each_end_are_buttons_of_their_own_in_tab_order() {
    let mut harness = group_ends();
    harness.run();
    for (name, description) in [
        ("Fit to photo", Some("Fits the options to the photo.")),
        ("Show zones", None),
    ] {
        let node = harness
            .query_all_by_role_and_label(Role::Button, name)
            .next()
            .expect("a button of its own");
        assert_ne!(
            node.rect(),
            harness.get_by_role_and_label(Role::Button, "Zones").rect()
        );
        if let Some(description) = description {
            assert_eq!(
                node.accesskit_node().description().as_deref(),
                Some(description)
            );
        }
    }
    harness.get_by_role_and_label(Role::Button, "Zones").focus();
    harness.run();
    let mut stops = Vec::new();
    for _ in 0..3 {
        harness.key_press(Key::Tab);
        harness.run();
        stops.push(focused(&harness));
    }
    assert_eq!(stops, ["Fit to photo", "Show zones", "Details, options"]);
    // The header stays one button for opening and closing, naming no end.
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Button, "Zones")
            .count(),
        1
    );
}

/// The keys act on what has the focus, wherever the pointer rests: Enter on the header opens
/// the group with the pointer over its wand, and Enter on the wand runs it, the group left
/// as it was.
#[test]
fn the_keys_open_the_group_or_run_a_button_wherever_the_pointer_rests() {
    let mut harness = group_ends();
    harness.run();
    let wand = harness
        .query_all_by_role_and_label(Role::Button, "Fit to photo")
        .next()
        .expect("the wand")
        .rect();
    harness.hover_at(wand.center());
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Zones").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().toggles[0], 1);
    assert!(harness.state().pressed.is_empty());
    harness
        .query_all_by_role_and_label(Role::Button, "Fit to photo")
        .next()
        .expect("the wand")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().toggles[0], 1);
    let pressed: Vec<(usize, usize)> = harness.state().pressed.iter().map(|p| (p.0, p.1)).collect();
    assert_eq!(pressed, [(0, 0)]);
}

/// A disabled end is drawn disabled and reports no press, as a line's end is.
#[test]
fn a_disabled_header_button_runs_nothing() {
    let mut harness = group_ends();
    harness.state_mut().stopped = true;
    harness.run();
    let wand = harness
        .query_all_by_role_and_label(Role::Button, "Fit to photo")
        .next()
        .expect("the wand");
    assert!(wand.accesskit_node().is_disabled());
    wand.click();
    harness.run();
    assert!(harness.state().pressed.is_empty());
    assert_eq!(harness.state().toggles, [0; 3]);
}
