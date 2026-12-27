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

//! Settings kept: what Settings changes and what a new shell reads back.

use super::*;
use crate::testing::actions::registry;
use apertrust_base::settings::CONF_FLAG;
use apertrust_ui::testing::harness;

/// What Settings changes reaches the shell, which keeps it, and the main window, which
/// shows it at once; the dialog's own drawing is the dialog's (`settings_dialog::tests`)
/// and the host's (`dialog_host::tests`), on every platform.
#[test]
fn settings_change_the_theme_and_the_language_at_once() {
    let (mut keeper, settings) = Keeper::nowhere();
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Windows);
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    set_in_settings(&mut shell, &mut keeper, "theme", "light", &ctx);
    assert_eq!(shell.theme, Builtin::Light);
    assert_eq!(theme(&ctx).colors, Theme::builtin(Builtin::Light).colors);
    set_in_settings(&mut shell, &mut keeper, "locale", "uk", &ctx);
    assert_eq!(
        (shell.locale, shell.kept_locale),
        (Locale::Uk, Some(Locale::Uk))
    );
    assert_eq!(apertrust_ui::translator(&ctx).locale(), Locale::Uk);
    // Reset, the language follows the system's again.
    let reset = settings_dialog::Change::Reset("locale");
    apply_settings(&[reset], &mut shell, &mut keeper, &ctx);
    assert_eq!((shell.locale, shell.kept_locale), (Locale::EnGb, None));
    // The dialog it opens shows what is kept.
    let view = settings_dialog::Settings::new(&keeper, true);
    let theme = view.row("theme").expect("the theme's row");
    assert_eq!(theme.value, Some("light".into()));
    assert!(theme.changed());
}

/// A row `--conf` sets for this run is handed to the dialog as overridden, which draws
/// it disabled, saying why (decision 43; drawn in `settings_dialog::tests`), and the
/// run keeps the value it gives.
#[test]
fn settings_set_by_conf_are_drawn_disabled_saying_why() {
    let overrides = settings::overrides(&["theme=light".to_owned(), "locale=pl".to_owned()]);
    let (keeper, settings) = Keeper::open_in(None, &overrides.expect("read"));
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Windows);
    assert_eq!((shell.theme, shell.locale), (Builtin::Light, Locale::Pl));
    let view = settings_dialog::Settings::new(&keeper, true);
    let overridden: Vec<&str> = view
        .rows
        .iter()
        .filter(|row| row.overridden)
        .map(|row| row.id)
        .collect();
    assert_eq!(overridden, ["theme", "locale"]);
    // In each language, with the flag as it is typed.
    for (locale, words) in [
        (Locale::Uk, "Задано через --conf для цього запуску"),
        (Locale::Pl, "Ustawione przez --conf na to uruchomienie"),
    ] {
        let mut args = apertrust_ui::i18n::Args::new();
        args.set("flag", CONF_FLAG);
        let said = Translator::new(locale).text_with("settings-overridden", Some(&args));
        assert_eq!(said, words);
    }
}

/// The shell and its settings' keeper, as the app's frame runs them.
struct Kept {
    shell: Shell,
    keeper: Keeper,
    changes: Vec<settings_dialog::Change>,
}

/// Settings' choice of the view tools with two views open in, through the frame, is kept
/// with the tools' own choices cleared, and the next start opens the tools in it.
#[test]
fn the_view_tools_with_two_views_open_in_survives_a_new_shell() {
    use apertrust_ui::components::ShownAs::Sliders;
    let folder = crate::testing::settings::Folder::new("two-views");
    let windows = OperatingSystem::Windows;
    let (keeper, settings) = Keeper::open(folder.storage());
    let mut shell = Shell::new(&settings, Locale::EnGb, windows);
    // A tool's own choice, kept before Settings' choice.
    shell.toggle_shown_as("tone_equalizer");
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, kept: &mut Kept| {
                let ctx = ui.ctx().clone();
                let changes = std::mem::take(&mut kept.changes);
                apply_settings(&changes, &mut kept.shell, &mut kept.keeper, &ctx);
                keep(&mut kept.shell, &mut kept.keeper, &ctx, true, None);
            },
            Kept {
                shell,
                keeper,
                changes: Vec::new(),
            },
        );
    harness.run();
    harness.state_mut().keeper.save();
    let own = std::fs::read_to_string(folder.settings()).expect("kept");
    assert!(own.contains("tone_equalizer = false"), "{own}");
    harness.state_mut().changes = vec![settings_dialog::Change::Set(
        "tools_panel.two_views_open_in",
        "sliders".into(),
    )];
    harness.run();
    harness.state_mut().keeper.save();
    drop(harness);
    let kept = std::fs::read_to_string(folder.settings()).expect("kept");
    assert!(kept.contains("two_views_open_in = \"sliders\""), "{kept}");
    assert!(!kept.contains("tone_equalizer"), "{kept}");
    let (_, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, windows);
    assert_eq!(shell.shown_as("tone_equalizer"), Sliders);
    assert_eq!(shell.shown_as("colour_balance"), Sliders);
}

#[test]
fn the_theme_and_the_language_survive_a_new_shell() {
    let folder = crate::testing::settings::Folder::new("survive");
    let windows = OperatingSystem::Windows;
    let (keeper, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, windows);
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, kept: &mut Kept| {
                let ctx = ui.ctx().clone();
                // What Settings' window changed, as `App::logic` hands it on.
                let changes = std::mem::take(&mut kept.changes);
                apply_settings(&changes, &mut kept.shell, &mut kept.keeper, &ctx);
                keep(&mut kept.shell, &mut kept.keeper, &ctx, true, None);
            },
            Kept {
                shell,
                keeper,
                changes: Vec::new(),
            },
        );
    harness.run();
    harness.state_mut().changes = vec![
        settings_dialog::Change::Set("theme", "light".into()),
        settings_dialog::Change::Set("locale", "uk".into()),
    ];
    harness.run();
    // The app ends, and starts again.
    harness.state_mut().keeper.flush();
    drop(harness);
    let (_, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, windows);
    assert_eq!(shell.theme, Builtin::Light);
    assert_eq!(
        (shell.locale, shell.kept_locale),
        (Locale::Uk, Some(Locale::Uk))
    );
    // The next start's first frame is in them.
    let ctx = egui::Context::default();
    prepare(&ctx, &shell, settings.scale);
    assert_eq!(theme(&ctx).colors, Theme::builtin(Builtin::Light).colors);
    assert_eq!(
        tr(&ctx, "settings-close"),
        Translator::new(Locale::Uk).text("settings-close")
    );
}

/// Settings › Import's Default folder and Subfolder are written to `settings.toml` and
/// kept by the shell, so the frames after the change keep them, and the next Import
/// opens with them, as the next start does.
#[test]
fn import_s_folders_from_settings_reach_the_file_and_the_next_import() {
    let folder = crate::testing::settings::Folder::new("import-folders");
    let (keeper, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, kept: &mut Kept| {
                let ctx = ui.ctx().clone();
                let changes = std::mem::take(&mut kept.changes);
                apply_settings(&changes, &mut kept.shell, &mut kept.keeper, &ctx);
                keep(&mut kept.shell, &mut kept.keeper, &ctx, true, None);
            },
            Kept {
                shell,
                keeper,
                changes: Vec::new(),
            },
        );
    harness.run();
    let (inbox, by_year) = ("~/Photos/Inbox", "$(YEAR)");
    harness.state_mut().changes = vec![
        settings_dialog::Change::Set("import.default_folder", inbox.into()),
        settings_dialog::Change::Set("import.subfolder", by_year.into()),
    ];
    harness.run();
    harness.run();
    harness.state_mut().keeper.flush();
    let text = folder.text();
    assert!(
        text.contains(r#"default_folder = "~/Photos/Inbox""#),
        "{text}"
    );
    assert!(text.contains(r#"subfolder = "$(YEAR)""#), "{text}");
    // What the next Import opens with (`Shell::open_import`).
    let opened = (harness.state().shell.import.settings).settings(export::places());
    assert_eq!(
        (opened.default_folder.as_str(), opened.subfolder.as_str()),
        (inbox, by_year)
    );
    drop(harness);
    let (_, settings) = Keeper::open(folder.storage());
    let import = settings.import;
    assert_eq!(
        (import.default_folder.as_str(), import.subfolder.as_str()),
        (inbox, by_year)
    );
}

/// Settings › Import's Open Import is written to `settings.toml` and kept by the shell,
/// so the frames after the change keep it, and the next Import opens as it says, as the
/// next start does (decision 114).
#[test]
fn open_import_from_settings_reaches_the_file_and_the_next_import() {
    let folder = crate::testing::settings::Folder::new("import-window");
    let (keeper, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let mut harness = harness()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, kept: &mut Kept| {
                let ctx = ui.ctx().clone();
                let changes = std::mem::take(&mut kept.changes);
                apply_settings(&changes, &mut kept.shell, &mut kept.keeper, &ctx);
                keep(&mut kept.shell, &mut kept.keeper, &ctx, true, None);
            },
            Kept {
                shell,
                keeper,
                changes: Vec::new(),
            },
        );
    harness.run();
    // How the next Import opens (`App::open_task`).
    let opens = |harness: &Harness<'_, Kept>| {
        let shell = &harness.state().shell;
        task::presentation(shell.import.opens, shell.mode, false)
    };
    assert_eq!(opens(&harness), task::Presentation::Window);
    let inside = settings_dialog::Change::Set("import.window", "inside".into());
    harness.state_mut().changes = vec![inside];
    harness.run();
    harness.run();
    harness.state_mut().keeper.flush();
    let text = folder.text();
    assert!(text.contains(r#"window = "inside""#), "{text}");
    assert_eq!(opens(&harness), task::Presentation::Inside);
    drop(harness);
    let (_, settings) = Keeper::open(folder.storage());
    assert_eq!(settings.import_opens, components::ImportWindow::Inside);
}

#[test]
fn a_collapsible_group_opened_stays_open_in_the_next_run() {
    use apertrust_engine::session::{ControlState, ToolState};
    use apertrust_tools::ProcessingTool as _;
    use apertrust_tools::testing::Sample;

    let folder = crate::testing::settings::Folder::new("groups");
    let windows = OperatingSystem::Windows;
    let (keeper, settings) = Keeper::open(folder.storage());
    let shell = Shell::new(&settings, Locale::EnGb, windows);
    let definition = Sample.definition();
    let state = ToolState {
        tool: definition.tool.id,
        always_on: definition.always_on,
        off: false,
        enabled: true,
        edited: false,
        hidden: false,
        view: None,
        controls: definition
            .controls
            .iter()
            .map(|control| ControlState {
                control: control.id,
                value: control.default(),
                default: control.default(),
                mark: None,
                available: true,
                options: Vec::new(),
                range: None,
                visible: true,
                label_value: None,
            })
            .collect(),
        presets: Vec::new(),
        views: Vec::new(),
        computed: Vec::new(),
        readouts: Vec::new(),
        actions: Vec::new(),
        warnings: Vec::new(),
        turned: false,
        stage: None,
        worked: Vec::new(),
        unavailable: Vec::new(),
        notes: Vec::new(),
    };
    // Its Shape tab, where the Midtones group is.
    let mut panels = tool_panel::Panels::default();
    panels.apply(&Change::Tab {
        tool: "sample",
        tab: 1,
    });
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, kept: &mut Kept| {
                let ctx = ui.ctx().clone();
                let shell = &kept.shell;
                let groups = |group: &str| shell.group_open("sample", group);
                let changes = tool_panel::processing::section(
                    ui,
                    registry(),
                    &Sample,
                    &state,
                    tool_panel::header::Head {
                        open: true,
                        ..tool_panel::header::Head::default()
                    },
                    &panels,
                    &groups,
                    apertrust_ui::components::ShownAs::Sliders,
                    true,
                    None,
                    &tool_panel::picker_rows::Pickers::NONE,
                    &crate::readouts::Readouts::default(),
                    apertrust_ui::components::Scale::Linear,
                    &apertrust_plugin::ImageContext::full(8, 8),
                    None,
                );
                for change in changes {
                    if let Change::Group { tool, group } = change {
                        kept.shell.toggle_group(tool, group);
                    }
                }
                keep(&mut kept.shell, &mut kept.keeper, &ctx, true, None);
            },
            Kept {
                shell,
                keeper,
                changes: Vec::new(),
            },
        );
    harness.run();
    let midtones = "tool-sample-collapsible-midtones";
    let group = harness.get_by_role_and_label(Role::Button, midtones);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(false));
    group.click();
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, midtones);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(true));
    // The app ends, and starts again: open, the others still closed.
    harness.state_mut().keeper.flush();
    drop(harness);
    let (_, settings) = Keeper::open(folder.storage());
    let open = BTreeMap::from([("midtones".to_owned(), true)]);
    assert_eq!(
        settings.edit.groups,
        BTreeMap::from([("sample".to_owned(), open)])
    );
    let shell = Shell::new(&settings, Locale::EnGb, windows);
    assert!(shell.group_open("sample", "midtones"));
    assert!(!shell.group_open("sample", "grain"));
    assert!(!shell.group_open("exposure", "midtones"));
}

#[test]
fn a_tool_s_tabs_shown_as_a_graph_are_kept_in_settings_and_read_back() {
    use apertrust_ui::components::ShownAs;
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    // Sliders until the person chooses the other view, which is kept for the tool alone.
    assert_eq!(shell.shown_as("tone_equalizer"), ShownAs::Sliders);
    assert!(shell.to_settings(&ctx).edit.show_as_sliders.is_empty());
    shell.toggle_shown_as("tone_equalizer");
    assert_eq!(shell.shown_as("tone_equalizer"), ShownAs::Graph);
    let kept = shell.to_settings(&ctx);
    assert_eq!(
        kept.edit.show_as_sliders,
        BTreeMap::from([("tone_equalizer".to_owned(), false)])
    );
    let mut shell = Shell::new(&kept, Locale::EnGb, OperatingSystem::Nix);
    assert_eq!(shell.shown_as("tone_equalizer"), ShownAs::Graph);
    // The Colour Equalizer's tabs open in their graph, kept for no tool but their own.
    assert_eq!(shell.shown_as("colour_equalizer"), ShownAs::Graph);
    shell.toggle_shown_as("tone_equalizer");
    assert_eq!(shell.shown_as("tone_equalizer"), ShownAs::Sliders);
}

#[test]
fn colour_balance_opens_in_its_wheels_until_the_person_chooses_the_sliders() {
    use apertrust_ui::components::ShownAs;
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    // Its definition's view at first, nothing kept until the person chooses.
    assert_eq!(shell.shown_as("colour_balance"), ShownAs::Graph);
    assert!(shell.to_settings(&ctx).edit.show_as_sliders.is_empty());
    shell.toggle_shown_as("colour_balance");
    assert_eq!(shell.shown_as("colour_balance"), ShownAs::Sliders);
    let kept = shell.to_settings(&ctx);
    assert_eq!(
        kept.edit.show_as_sliders,
        BTreeMap::from([("colour_balance".to_owned(), true)])
    );
    let shell = Shell::new(&kept, Locale::EnGb, OperatingSystem::Nix);
    assert_eq!(shell.shown_as("colour_balance"), ShownAs::Sliders);
}

/// Each choice of Settings › Editing › Tools with two views open in opens the Tone
/// equalizer and Colour Balance in the view the wireframe's table gives: each tool's own
/// (sliders, wheels), sliders for both, graph and wheels for both.
#[test]
fn tools_with_two_views_open_in_the_view_settings_gives() {
    use apertrust_ui::components::ShownAs::{Graph, Sliders};
    use apertrust_ui::components::TwoViewsOpenIn;
    let opening = |open_in| {
        let settings = Settings {
            two_views_open_in: open_in,
            ..Settings::default()
        };
        let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix);
        (
            shell.shown_as("tone_equalizer"),
            shell.shown_as("colour_balance"),
        )
    };
    assert_eq!(opening(TwoViewsOpenIn::ToolsDefault), (Sliders, Graph));
    assert_eq!(opening(TwoViewsOpenIn::Sliders), (Sliders, Sliders));
    assert_eq!(opening(TwoViewsOpenIn::Graphs), (Graph, Graph));
}

/// Choosing in Settings sets every tool: it clears the views chosen on the tools, in the
/// shell and in what is kept; the switch on a tool afterwards changes that tool alone, and
/// choosing the same again clears nothing.
#[test]
fn choosing_in_settings_clears_a_tool_s_own_choice() {
    use apertrust_ui::components::ShownAs::{Graph, Sliders};
    use apertrust_ui::components::TwoViewsOpenIn;
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.toggle_shown_as("tone_equalizer");
    shell.toggle_shown_as("colour_balance");
    assert_eq!(shell.shown_as("tone_equalizer"), Graph);
    assert_eq!(shell.shown_as("colour_balance"), Sliders);
    // The same choice again, the tools' own, changes nothing.
    shell.follow(&shell.to_settings(&ctx), &ctx);
    assert_eq!(shell.shown_as("tone_equalizer"), Graph);
    // Sliders for every tool: the tools' own choices go, and so do they from what is kept.
    let chosen = Settings {
        two_views_open_in: TwoViewsOpenIn::Sliders,
        ..shell.to_settings(&ctx)
    };
    shell.follow(&chosen, &ctx);
    assert_eq!(shell.shown_as("tone_equalizer"), Sliders);
    assert_eq!(shell.shown_as("colour_balance"), Sliders);
    let kept = shell.to_settings(&ctx);
    assert!(kept.edit.show_as_sliders.is_empty());
    assert_eq!(kept.two_views_open_in, TwoViewsOpenIn::Sliders);
    // The switch on a tool then changes that tool alone.
    shell.toggle_shown_as("tone_equalizer");
    assert_eq!(shell.shown_as("tone_equalizer"), Graph);
    assert_eq!(shell.shown_as("colour_balance"), Sliders);
    shell.follow(&shell.to_settings(&ctx), &ctx);
    assert_eq!(shell.shown_as("tone_equalizer"), Graph);
}

#[test]
fn the_system_s_language_is_kept_only_once_the_user_chooses_one() {
    let shell = Shell::new(&Settings::default(), Locale::Pl, OperatingSystem::Nix);
    assert_eq!(shell.locale, Locale::Pl);
    let ctx = egui::Context::default();
    assert_eq!(shell.to_settings(&ctx).locale, None);
    let chosen = Settings {
        locale: Some(Locale::Uk),
        ..Settings::default()
    };
    let shell = Shell::new(&chosen, Locale::Pl, OperatingSystem::Nix);
    assert_eq!(shell.locale, Locale::Uk);
    assert_eq!(shell.to_settings(&ctx).locale, Some(Locale::Uk));
}

#[test]
fn the_pseudo_locale_is_only_a_debug_build_s() {
    assert!(offered(Locale::Pseudo, true));
    assert!(!offered(Locale::Pseudo, false));
    assert!(offered(Locale::Uk, false));
}

/// Settings open inside the main window, the frame hands it why `settings.toml` cannot be
/// written as the store finds it, and takes the line away once it can again.
#[test]
fn the_open_settings_dialog_gets_the_line_from_the_frame() {
    const LINE: &str = "Changes won't be saved: settings.toml is from a newer Apertrust.";
    let folder = crate::testing::settings::Folder::new("unsaved-line");
    std::fs::write(folder.settings(), "version = 3\n").expect("a newer file");
    let mut harness = dialogged(FakeHost::on(OperatingSystem::Mac));
    press_action(&mut harness, ActionId::TOUCH_MODE);
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run_steps(8);
    assert!(harness.query_by_label(LINE).is_none());
    harness.state_mut().app.keeper = Keeper::open(folder.storage()).0;
    harness.run_steps(8);
    assert!(harness.query_by_label(LINE).is_some());
    harness.state_mut().app.keeper = Keeper::nowhere().0;
    harness.run_steps(8);
    assert!(harness.query_by_label(LINE).is_none());
}
