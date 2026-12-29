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

use apertrust_tools::utility::UTILITIES;
use apertrust_tools::{ControlKind, Group, Reset, TOOLS, Tab, Track, Word};
use apertrust_ui::testing::harness;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::testing::actions::registry;

/// Every utility's page holds no row that edits, which leaves the page drawer nothing
/// of a processing tool's to draw for it; every header follows its declaration: a
/// processing tool's ↺ its own, with presets, a utility's ↺ a registry action's, its
/// own or none, with presets where it declares them, as the header draws them.
#[test]
fn every_page_edits_nothing_and_every_header_is_one_the_header_draws() {
    for utility in UTILITIES {
        let tool = &utility.tool;
        assert_eq!(utility.check(), Ok(()), "{}", tool.id);
        assert_ne!(tool.reset, Reset::Tool, "{}", tool.id);
        if let Reset::Action(id) = tool.reset {
            assert!(registry().named(id).is_some(), "{}: {id}", tool.id);
        }
    }
    for tool in TOOLS {
        let tool = &tool.definition().tool;
        assert_eq!(
            (tool.reset, tool.presets),
            (Reset::Tool, true),
            "{}",
            tool.id
        );
    }
}

/// Every utility names an icon the design system has (decision 115), the one the
/// Toolbar or the tab bar shows for it where there is one, and its header shows it.
#[test]
fn every_utility_names_an_icon_the_design_system_has() {
    use apertrust_ui::Icon;
    let icons: Vec<(&str, Option<Icon>)> = UTILITIES
        .iter()
        .map(|utility| (utility.tool.id, crate::toolbar::named(utility.icon)))
        .collect();
    assert_eq!(
        icons,
        [
            ("scopes", Some(Icon::Histogram)),
            ("history", Some(Icon::History)),
            ("collections", Some(Icon::Library)),
            ("metadata", Some(Icon::Metadata)),
            ("info", Some(Icon::Info)),
            ("styles", Some(Icon::SwatchBook)),
            ("export", Some(Icon::Export)),
            ("import", Some(Icon::Import)),
        ]
    );
    // As the Toolbar and the tab bar show them.
    let toolbar = |id: &str| {
        let utility = apertrust_tools::utility::utility(id).unwrap();
        utility
            .tool
            .toolbar
            .iter()
            .map(|item| item.icon)
            .collect::<Vec<_>>()
    };
    assert!(toolbar("collections").contains(&Some("library")));
    assert!(toolbar("export").contains(&Some("export")));
    assert_eq!(crate::actions::ICONS[0].1, Icon::Import);
    let default = include_str!("../../../../../data/workspaces/complete.toml");
    assert!(default.contains("id = \"history\"\nicon = \"history\""));
}

/// A utility's header starts with its icon, 16 points in the slot's middle, in place of
/// the chevron (decision 115): a texture painted there, hidden from screen readers.
#[test]
fn a_utility_s_header_shows_its_icon_in_its_slot() {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 80.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui(|ui| {
            let mirror = crate::testing::mirror::mirror();
            let (words, mut commands) = (translator(ui.ctx()), Vec::new());
            let settings = Settings::default();
            let mut cx = Context {
                mirror: Some(&mirror),
                registry: Some(registry()),
                settings: &settings,
                words: &words,
                commands: &mut commands,
            };
            section(ui, &mut Sample, &mut cx, Head::default(), false);
        });
    harness.run();
    let header = harness.get_by_label("section-sample").rect();
    let t = apertrust_ui::Theme::default();
    let images: Vec<egui::Rect> = (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
        .collect();
    // The header's toggle starts `xxs` from the section's edge, its slot `xs`.
    let left = header.left() - t.spacing.xxs + t.spacing.xs;
    let slot = egui::Rect::from_x_y_ranges(left..=left + t.sizes.section_slot, header.y_range());
    let icon = images
        .iter()
        .find(|rect| slot.contains_rect(**rect))
        .expect("an icon in the slot");
    assert_eq!(icon.size(), egui::vec2(16.0, 16.0));
    assert!(
        (icon.center().x - slot.center().x).abs() < 0.5,
        "{icon:?} in {slot:?}"
    );
}

/// A utility whose page is a plain group holding a custom row, then a collapsible group
/// holding another.
static SAMPLE: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "sample",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Group(Group {
                    id: "first",
                    kind: GroupKind::Plain,
                    rows: &[Row::Custom {
                        widget: Widget::Scopes,
                        controls: &[],
                    }],
                    ..Group::NONE
                }),
                Row::Group(Group {
                    id: "more",
                    kind: GroupKind::Collapsible,
                    rows: &[Row::Custom {
                        widget: Widget::History,
                        controls: &[],
                    }],
                    ..Group::NONE
                }),
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
    icon: "grid",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};

/// Draws each custom row as a line naming its widget, and says it drew it.
struct Sample;

impl UtilityTool for Sample {
    type Action = Widget;

    fn definition(&self) -> &'static UtilityDefinition {
        &SAMPLE
    }

    fn rows_asked(&mut self, _actions: Vec<Widget>, _out: &mut Asked) {}

    fn body(&mut self, widget: Widget, ui: &mut egui::Ui, _: &mut Context<'_>) -> Vec<Widget> {
        ui.label(format!("{widget:?}"));
        vec![widget]
    }
}

/// The one page drawer draws a utility's rows in their order, its label and its group
/// itself, open as the settings keep it, and each custom row by its body.
#[test]
fn the_page_drawer_draws_a_utility_s_rows_and_its_custom_rows_by_its_body() {
    struct Scene {
        settings: Settings,
        drawn: (Vec<Change>, Vec<Widget>),
    }
    let mut settings = Settings::default();
    let open = [("more".to_owned(), true)].into_iter().collect();
    settings.edit.groups.insert("sample".to_owned(), open);
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui_state(
            |ui, scene: &mut Scene| {
                let mirror = crate::testing::mirror::mirror();
                let (words, mut commands) = (translator(ui.ctx()), Vec::new());
                let mut cx = Context {
                    mirror: Some(&mirror),
                    registry: Some(registry()),
                    settings: &scene.settings,
                    words: &words,
                    commands: &mut commands,
                };
                scene.drawn = rows(ui, &mut Sample, &mut cx);
            },
            Scene {
                settings,
                drawn: Default::default(),
            },
        );
    harness.run();
    let (changes, drawn) = &harness.state().drawn;
    assert_eq!(drawn, &[Widget::Scopes, Widget::History]);
    assert!(changes.is_empty());
    let scopes = harness.get_by_label("Scopes").rect();
    let history = harness.get_by_label("History").rect();
    assert!(scopes.bottom() <= history.top());
    // Closed as the settings keep it, the group hides its custom row.
    harness.state_mut().settings.edit.groups.clear();
    harness.run();
    assert_eq!(harness.state().drawn.1, [Widget::Scopes]);
}

/// Declared words: On conflict's, with options named alike in every language.
const CONFLICT: apertrust_tools::SettingWords = apertrust_tools::SettingWords {
    label: "export-on-conflict",
    full: None,
    promise: None,
    options: &[
        Word::Message("export-conflict-unique"),
        Word::Message("export-conflict-overwrite"),
        Word::Name("Skip it"),
        Word::Name("Keep both"),
    ],
};
const UPSCALE: apertrust_tools::SettingWords = apertrust_tools::SettingWords {
    label: "export-upscale",
    full: None,
    promise: None,
    options: &[
        Word::Message("export-option-no"),
        Word::Message("export-option-yes"),
    ],
};

/// A utility whose settings it keeps itself under keys in full, with words of its
/// own: a plain group titled by it holding a choice, and a collapsible group titled by it,
/// open at first, holding a boolean of No and Yes and a custom row with a note under it.
static KEEPER: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "keeper",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Group(Group {
                    id: "first",
                    kind: GroupKind::Plain,
                    rows: &[Row::Setting(SettingRow {
                        id: "conflict",
                        kind: ControlKind::Choice {
                            options: &["unique", "overwrite", "skip", "keep"],
                            default: 0,
                            unported: &["keep"],
                        },
                        decimals: 0,
                        track: Track::Plain,
                        key: Some("keeper.conflict"),
                        words: Some(&CONFLICT),
                        end: &[],
                    })],
                    ..Group::NONE
                }),
                Row::Group(Group {
                    id: "more",
                    kind: GroupKind::Collapsible,
                    rows: &[
                        Row::Setting(SettingRow {
                            id: "upscale",
                            kind: ControlKind::Bool { default: false },
                            decimals: 0,
                            track: Track::Plain,
                            key: Some("keeper.upscale"),
                            words: Some(&UPSCALE),
                            end: &[],
                        }),
                        Row::Custom {
                            widget: Widget::Scopes,
                            controls: &[],
                        },
                    ],
                    ..Group::NONE
                }),
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
    icon: "grid",
    measures: None,
    titles: &[
        ("first", "export-storage-options"),
        ("more", "export-global-options"),
    ],
    open: &["more"],
    rows_shown: false,
    tips: &[],
};

/// Keeps its two settings, says Overwrite cannot be chosen now and why, while Keep
/// both is still to come, puts a tip on the
/// choice and a note with a fix under its custom row, and counts one setting there.
#[derive(Default)]
struct Keeper {
    conflict: u32,
    upscale: bool,
    fixed: bool,
    /// The setting `--conf` gives for the run, if one.
    given: Option<&'static str>,
}

impl UtilityTool for Keeper {
    type Action = ();

    fn definition(&self) -> &'static UtilityDefinition {
        &KEEPER
    }

    fn rows_asked(&mut self, _actions: Vec<()>, _out: &mut Asked) {}

    fn body(&mut self, _: Widget, ui: &mut egui::Ui, _: &mut Context<'_>) -> Vec<()> {
        ui.label("graph");
        Vec::new()
    }

    fn setting(&self, row: &SettingRow) -> Option<ControlValue> {
        match row.key? {
            "keeper.conflict" => Some(ControlValue::Choice(self.conflict)),
            "keeper.upscale" => Some(ControlValue::Bool(self.upscale)),
            _ => None,
        }
    }

    fn set(&mut self, key: &str, value: &ControlValue) {
        match (key, value) {
            ("keeper.conflict", ControlValue::Choice(at)) => self.conflict = *at,
            ("keeper.upscale", ControlValue::Bool(on)) => self.upscale = *on,
            _ => {}
        }
    }

    fn disabled(&self, row: &SettingRow, _: &Translator) -> Option<(Vec<usize>, String)> {
        (row.id == "conflict").then(|| (vec![1], "Not on this computer".to_owned()))
    }

    fn tip(&self, row: &Row, _: &Translator) -> Option<String> {
        matches!(row, Row::Setting(SettingRow { id: "conflict", .. }))
            .then(|| "What happens to a file there".to_owned())
    }

    fn note(&self, row: &Row, _: &Translator) -> Option<Note> {
        matches!(row, Row::Custom { .. }).then(|| Note {
            text: "Something stops it".to_owned(),
            fix: (!self.fixed).then(|| "Fix it".to_owned()),
        })
    }

    fn fix(&mut self, _: &Row, _: &Translator) {
        self.fixed = true;
    }

    fn given(&self, key: &str) -> bool {
        self.given == Some(key)
    }

    fn set_in(&self, _: Widget) -> usize {
        1
    }
}

/// The page drawer draws a utility's settings by their keys in full with their own
/// words, its titles its own, its group open at first, an option disabled with the
/// utility's reason, a tooltip and a note with its fix from the utility, a boolean as
/// No and Yes, and counts the settings set in a closed group; a change is reported by
/// its key, for the app to route to the utility (decision 93).
#[test]
fn a_utility_s_settings_are_drawn_by_their_keys_with_its_words_tips_and_notes() {
    use apertrust_ui::testing::harness;
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    struct Scene {
        settings: Settings,
        keeper: Keeper,
        changes: Vec<Change>,
    }
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 400.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui_state(
            |ui, scene: &mut Scene| {
                let mirror = crate::testing::mirror::mirror();
                let (words, mut commands) = (translator(ui.ctx()), Vec::new());
                let mut cx = Context {
                    mirror: Some(&mirror),
                    registry: Some(registry()),
                    settings: &scene.settings,
                    words: &words,
                    commands: &mut commands,
                };
                let (changes, _) = rows(ui, &mut scene.keeper, &mut cx);
                // As the app routes them: the utility's settings to it, the groups to
                // the settings.
                for change in changes {
                    match &change {
                        Change::Setting { setting, value, .. } => {
                            scene.keeper.set(setting, value);
                        }
                        Change::Group { tool, group } => {
                            let groups = scene.settings.edit.groups.entry(tool.to_string());
                            let open = groups.or_default().entry(group.to_string());
                            let open = open.or_insert(true);
                            *open = !*open;
                        }
                        _ => {}
                    }
                    scene.changes.push(change);
                }
            },
            Scene {
                settings: Settings::default(),
                keeper: Keeper::default(),
                changes: Vec::new(),
            },
        );
    harness.run();
    harness.get_by_label("Storage options");
    let group = harness.get_by_role_and_label(Role::Button, "Global options");
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(true));
    let conflict = harness.get_by_role_and_label(Role::ComboBox, "On conflict");
    let tip = conflict.accesskit_node().description();
    assert_eq!(tip.as_deref(), Some("What happens to a file there"));
    harness.get_by_label("Something stops it");
    harness
        .get_by_role_and_label(Role::Button, "Fix it")
        .click();
    harness.run();
    assert!(harness.state().keeper.fixed);
    assert!(harness.query_by_label("Fix it").is_none());
    // Overwrite can't be chosen now, nor Keep both, still to come, each saying its own
    // reason; Skip it, a name, can.
    harness
        .get_by_role_and_label(Role::ComboBox, "On conflict")
        .click();
    harness.run();
    for (option, why) in [
        ("Overwrite", "Not on this computer"),
        ("Keep both", "Coming in a later version"),
    ] {
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, option);
        assert!(item.accesskit_node().is_disabled(), "{option}");
        item.hover();
        harness.run();
        harness.run();
        assert!(harness.query_by_label(why).is_some(), "{option}: {why}");
    }
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Skip it")
        .click();
    harness.run();
    let upscale = harness.get_by_role_and_label(Role::ComboBox, "Allow upscaling");
    upscale.click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Yes")
        .click();
    harness.run();
    let keeper = &harness.state().keeper;
    assert_eq!((keeper.conflict, keeper.upscale), (2, true));
    let keys: Vec<&str> = (harness.state().changes.iter())
        .filter_map(|change| match change {
            Change::Setting { setting, .. } => Some(*setting),
            _ => None,
        })
        .collect();
    assert_eq!(keys, ["keeper.conflict", "keeper.upscale"]);
    // Closed, the group counts its setting set and its custom row's one.
    harness
        .get_by_role_and_label(Role::Button, "Global options")
        .click();
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, "Global options");
    assert_eq!(
        group.accesskit_node().description().as_deref(),
        Some("2 set")
    );
    // A setting `--conf` gives for the run is drawn disabled at its value, saying so;
    // the other stays live.
    harness.state_mut().keeper.given = Some("keeper.upscale");
    harness
        .get_by_role_and_label(Role::Button, "Global options")
        .click();
    harness.run();
    let upscale = harness.get_by_role_and_label(Role::ComboBox, "Allow upscaling");
    assert!(upscale.accesskit_node().is_disabled());
    assert_eq!(upscale.accesskit_node().value().as_deref(), Some("Yes"));
    let why = upscale.accesskit_node().description();
    assert_eq!(why.as_deref(), Some("Set by --conf for this run"));
    let conflict = harness.get_by_role_and_label(Role::ComboBox, "On conflict");
    assert!(!conflict.accesskit_node().is_disabled());
}

/// A width whose words declare a promise, and a height with none, which the page's
/// tooltip names: a line of fields of `sizer.width` and `sizer.height`.
const WIDE: apertrust_tools::SettingWords = apertrust_tools::SettingWords {
    label: "export-width",
    full: None,
    promise: Some("export-high-quality-tip"),
    options: &[],
};
const HIGH: apertrust_tools::SettingWords = apertrust_tools::SettingWords {
    label: "export-height",
    full: None,
    promise: None,
    options: &[],
};
const SIDE: SettingRow = SettingRow {
    id: "width",
    kind: ControlKind::Number {
        min: 0.0,
        max: 100_000.0,
        step: 1.0,
        default: 0.0,
    },
    decimals: 0,
    track: Track::Plain,
    key: Some("sizer.width"),
    words: Some(&WIDE),
    end: &[],
};
static SIZER: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "sizer",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Fields(apertrust_tools::Fields {
                id: "size",
                words: "export-size-pixels",
                labelled: false,
                controls: &[],
                fields: &[
                    apertrust_tools::Field {
                        of: apertrust_tools::FieldOf::Setting(SIDE),
                        before: None,
                        unit: Some(apertrust_tools::Unit::Pixels),
                    },
                    apertrust_tools::Field {
                        of: apertrust_tools::FieldOf::Setting(SettingRow {
                            id: "height",
                            key: Some("sizer.height"),
                            words: Some(&HIGH),
                            ..SIDE
                        }),
                        before: Some(apertrust_tools::Separator::Times),
                        unit: Some(apertrust_tools::Unit::Pixels),
                    },
                ],
            })],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: apertrust_tools::Lives::ToolsPanel,
    },
    icon: "grid",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};

/// Keeps its width and height, gives the height a tooltip of the page's, and says
/// which `--conf` gives.
#[derive(Default)]
struct Sizer {
    given: Option<&'static str>,
}

impl UtilityTool for Sizer {
    type Action = ();

    fn definition(&self) -> &'static UtilityDefinition {
        &SIZER
    }

    fn rows_asked(&mut self, _actions: Vec<()>, _out: &mut Asked) {}

    fn body(&mut self, _: Widget, _: &mut egui::Ui, _: &mut Context<'_>) -> Vec<()> {
        Vec::new()
    }

    fn setting(&self, row: &SettingRow) -> Option<ControlValue> {
        row.key.map(|_| ControlValue::Number(2048.0))
    }

    fn tip(&self, row: &Row, _: &Translator) -> Option<String> {
        matches!(row, Row::Setting(SettingRow { id: "height", .. }))
            .then(|| "What the photo will be".to_owned())
    }

    fn given(&self, key: &str) -> bool {
        self.given == Some(key)
    }
}

/// A line of fields' tooltips are its settings' rows': the page's for a field where it
/// gives one, else the setting's promise; a field `--conf` gives says so instead.
#[test]
fn a_line_of_fields_says_what_its_settings_rows_would() {
    use apertrust_ui::testing::harness;
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    let sizer = |given: Option<&'static str>| {
        let mut harness = harness()
            .with_size(egui::vec2(320.0, 200.0))
            .with_context_setup(|ctx| {
                apertrust_ui::install(ctx, apertrust_ui::Theme::default());
            })
            .build_ui_state(
                |ui, sizer: &mut Sizer| {
                    let mirror = crate::testing::mirror::mirror();
                    let (words, mut commands) = (translator(ui.ctx()), Vec::new());
                    let settings = Settings::default();
                    let mut cx = Context {
                        mirror: Some(&mirror),
                        registry: Some(registry()),
                        settings: &settings,
                        words: &words,
                        commands: &mut commands,
                    };
                    drop(rows(ui, sizer, &mut cx));
                },
                Sizer { given },
            );
        harness.run();
        harness
    };
    let says = |harness: &mut Harness<'_, Sizer>, field: &str, tip: &str| {
        let at = harness.get_by_role_and_label(Role::TextInput, field).rect();
        harness.hover_at(at.center());
        harness.run_steps(40);
        assert!(harness.query_by_label(tip).is_some(), "{field}: {tip}");
        harness.hover_at(egui::pos2(300.0, 190.0));
        harness.run_steps(40);
    };
    let promise = "Do high quality resampling during export: every operation at full \
                   size, then scaled down.";
    let mut harness = sizer(None);
    says(&mut harness, "Width, in px", promise);
    says(&mut harness, "Height, in px", "What the photo will be");
    // Given for the run, it says so in place of either.
    let mut harness = sizer(Some("sizer.width"));
    let width = harness.get_by_role_and_label(Role::TextInput, "Width, in px");
    assert!(width.accesskit_node().is_disabled());
    let why = width.accesskit_node().description();
    assert_eq!(why.as_deref(), Some("Set by --conf for this run"));
    says(&mut harness, "Width, in px", "Set by --conf for this run");
}
