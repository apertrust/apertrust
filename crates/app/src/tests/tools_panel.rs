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

//! The Tools panel: its tabs, sections and workspaces.

use super::*;
use crate::actions::Intent;
use crate::testing::tool_panel::GRAPH;
use apertrust_ui::components::ShownAs;

/// History is alone in a tab holding it and nothing else, pinned or in the order.
#[test]
fn history_is_alone_pinned_or_not() {
    assert!(only_history(&[], &[history::ID]));
    assert!(only_history(&[history::ID], &[]));
    assert!(!only_history(&[history::ID], &["export"]));
    assert!(!only_history(&["scopes"], &[history::ID]));
    assert!(!only_history(&[], &[]));
}

#[test]
fn the_complete_workspace_s_tabs_are_where_the_tests_choose_them() {
    let workspace = workspaces::Workspace::builtin_complete();
    assert_eq!(workspace.position("photos"), Some(PHOTOS));
    assert_eq!(workspace.position("adjust"), Some(ADJUST));
    assert_eq!(workspace.position("history"), Some(HISTORY));
    assert_eq!(workspace.holding(collections::ID), Some(COLLECTIONS));
    assert_eq!(workspace.opening(), ADJUST);
    assert_eq!(workspace.tabs().len(), HISTORY + 1);
}

#[test]
fn with_no_photo_every_edit_tab_draws_its_tools_and_scopes_disabled_at_defaults() {
    let folder = crate::testing::settings::Folder::new("panel-no-photo");
    let mut harness = editing(&folder);
    for tab in (ADJUST..HISTORY).filter(|tab| default_enabled()[*tab]) {
        harness.state_mut().shell.workspace.panel_tab = tab;
        harness.run();
        draws_no_photo(&harness, tab);
    }
    // Exposure at its definition's default.
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.run();
    assert_eq!(exposure_slider(&harness), (String::from("+0.000 EV"), true));
}

/// As drawn, a processing tool no one has opened or closed is closed, as its
/// declaration says (`ToolDefinition::open_at_first`): Exposure's header collapsed,
/// its slider not drawn.
#[test]
fn a_processing_tool_is_drawn_closed_at_first() {
    let folder = crate::testing::settings::Folder::new("panel-closed-at-first");
    let mut harness = editing(&folder);
    let fresh = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    harness.state_mut().shell = fresh;
    harness.state_mut().shell.workspace.panel_tab = ADJUST;
    harness.run();
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    assert_eq!(header.accesskit_node().data().is_expanded(), Some(false));
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Exposure")
            .is_none()
    );
}

/// A section starts as its tool declares it (`ToolDefinition::open_at_first`): every
/// processing tool closed, Collections, Scopes and History open, Export closed; a state
/// the person chose, kept in `[edit.sections]`, wins over it both ways, read again as
/// the app starts.
#[test]
fn a_section_starts_as_declared_and_a_kept_state_wins_both_ways() {
    let exposure = &apertrust_tools::processing::exposure::Exposure
        .definition()
        .tool;
    let (collections, scopes) = (&collections::declared().tool, &scopes::declared().tool);
    let (history, export) = (&history::declared().tool, &export::definition().tool);
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let at_first = |shell: &Shell| {
        [exposure, collections, scopes, history, export].map(|tool| shell.section_open(tool))
    };
    assert_eq!(at_first(&shell), [false, true, true, true, false]);
    // Each opened or closed against its declaration, then the app starts again.
    let mut settings = Settings::default();
    settings.edit.sections = BTreeMap::from([
        ("exposure".to_owned(), true),
        ("collections".to_owned(), false),
        ("scopes".to_owned(), false),
        ("history".to_owned(), false),
        ("export".to_owned(), true),
    ]);
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    assert_eq!(at_first(&shell), [true, false, false, false, true]);
    // Toggled, the kept state flips and is kept, whichever way the tool started.
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    shell.toggle_section(exposure, false);
    shell.toggle_section(collections, false);
    assert!(shell.section_open(exposure) && !shell.section_open(collections));
    assert_eq!(shell.workspace.sections.get("exposure"), Some(&true));
    assert_eq!(shell.workspace.sections.get("collections"), Some(&false));
}

/// Whether White Balance, Exposure, Grain and Scopes are open, in that order.
fn four_open(shell: &Shell) -> [bool; 4] {
    let tools = [
        processing("white_balance"),
        processing("exposure"),
        processing("grain"),
        &scopes::declared().tool,
    ];
    tools.map(|tool| shell.section_open(tool))
}

/// Off, a processing tool opens and closes alone; on, opening one closes the tab shown's
/// other processing tools, never a utility nor another tab's, and closing one closes it
/// alone. Shift on its header does the opposite either way, as darktable's
/// `single_module` and Shift-click.
#[test]
fn one_tool_at_a_time_closes_the_tab_s_other_processing_tools_and_shift_inverts_it() {
    let exposure = processing("exposure");
    let mut shell = one_tool_at_a_time(false);
    shell.toggle_section(exposure, false);
    assert_eq!(four_open(&shell), [true, true, true, true]);
    // Shift: the others in Adjust close.
    let mut shell = one_tool_at_a_time(false);
    shell.toggle_section(exposure, true);
    assert_eq!(four_open(&shell), [false, true, true, true]);

    let mut shell = one_tool_at_a_time(true);
    shell.toggle_section(exposure, false);
    assert_eq!(four_open(&shell), [false, true, true, true]);
    // Closed, alone: nothing opens again.
    shell.toggle_section(exposure, false);
    assert_eq!(four_open(&shell), [false, false, true, true]);
    // A utility opened or closed leaves the processing tools as they are.
    shell
        .workspace
        .sections
        .insert("white_balance".to_owned(), true);
    let scopes = &scopes::declared().tool;
    shell.toggle_section(scopes, true);
    shell.toggle_section(scopes, false);
    assert_eq!(four_open(&shell), [true, false, true, true]);
    // Shift: the others stay.
    shell.toggle_section(exposure, true);
    assert_eq!(four_open(&shell), [true, true, true, true]);
    // Closed sections are not written as closed: only those that were open.
    assert_eq!(shell.workspace.sections.get("dynamic_range"), None);
}

/// White Balance's picker on, opening Exposure with Open one processing tool at a time
/// on closes White Balance and turns its picker off, as its own close would; with the
/// setting off, or another tool's picker on, it stays (decision 104).
#[test]
fn a_picker_turns_off_as_one_tool_at_a_time_closes_its_tool() {
    let exposure = processing("exposure");
    let mut shell = one_tool_at_a_time(true);
    shell.toggle_section(exposure, false);
    assert_eq!(
        shell.closed_picker(Some(SPOT_PICKER)),
        Some(cursors::Ended::Closed("white_balance".to_owned()))
    );
    // Taken once.
    assert_eq!(shell.closed_picker(Some(SPOT_PICKER)), None);
    let exposure_picker = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "spot",
    };
    let mut shell = one_tool_at_a_time(true);
    shell.toggle_section(exposure, false);
    assert_eq!(shell.closed_picker(Some(exposure_picker)), None);
    let mut shell = one_tool_at_a_time(false);
    shell.toggle_section(exposure, false);
    assert_eq!(shell.closed_picker(Some(SPOT_PICKER)), None);
}

/// A reveal, as Add Tool ▸'s and History's Shift-click, closes every other section of
/// the tab it shows the tool in, Grain and the pinned Scopes, whether Open one
/// processing tool at a time is on or off; a tool opened in Find Tool…'s results
/// follows the setting.
#[test]
fn a_reveal_closes_its_tab_s_others_and_find_tool_follows_one_tool_at_a_time() {
    for on in [true, false] {
        let mut shell = one_tool_at_a_time(on);
        shell.reveal("vignetting", &egui::Context::default());
        assert_eq!(shown_id(&shell), "effects");
        assert!(shell.section_open(processing("vignetting")));
        assert_eq!(four_open(&shell), [true, false, false, false], "{on}");
    }

    // Find Tool…: among the tools found, for the search alone.
    let mut shell = one_tool_at_a_time(true);
    shell.toggle_find();
    let search = shell.workspace.find.as_mut().expect("open");
    search.text = "e".to_owned();
    search.refresh(&Translator::new(Locale::EnGb));
    assert!(search.found().holds("exposure") && search.found().holds("tone_equalizer"));
    search.opened.insert("tone_equalizer".to_owned());
    shell.set_section_open("exposure", true);
    let search = shell.workspace.find.as_ref().expect("open");
    assert!(search.opened.contains("exposure") && !search.opened.contains("tone_equalizer"));
    // The tab beneath comes back as it was.
    shell.toggle_find();
    assert_eq!(four_open(&shell), [true, false, true, true]);
}

#[test]
fn a_tab_kept_by_its_id_opens_and_is_kept_again() {
    let workspace = workspaces::Workspace::builtin_complete();
    for (tab, shown) in workspace.tabs().iter().enumerate() {
        if !shown.enabled() {
            continue;
        }
        let shell = opened_on(&shown.id);
        assert_eq!(shell.workspace.panel_tab, tab, "{}", shown.id);
        assert_eq!(kept_tab(&shell), Some(shown.id.as_str()));
    }
    let mut shell = opened_on("adjust");
    shell.choose_tab(3);
    assert_eq!(kept_tab(&shell), Some("geometry"));
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    assert_eq!(shell.workspace.panel_tab, ADJUST);
    assert_eq!(kept_tab(&shell), None);
}

/// An older build's tab is read as any unknown id is, under decision 43: darktable's
/// groups' ids, which earlier builds kept for Edit, `library`, which they kept for the
/// Photos tab, and the development builds' `profile`, `optics` and `presets` are no
/// tab of the Complete workspace's, never given to another (decision 38). Adjust is
/// shown, and the id stays in `state.toml` until the user chooses a tab.
#[test]
fn a_tab_this_build_lacks_stays_kept_until_the_user_chooses_one() {
    for old in [
        "base", "color", "correct", "effect", "library", "profile", "optics", "presets",
    ] {
        let mut shell = opened_on(old);
        assert_eq!(shell.workspace.panel_tab, ADJUST, "{old}");
        assert_eq!(kept_tab(&shell), Some(old));
        shell.choose_tab(3);
        assert_eq!(kept_tab(&shell), Some("geometry"));
    }
}

/// A tab that cannot be chosen yet, Detail until its first tool, is kept by its id
/// but opens Adjust, and stays kept until the user chooses a tab (decision 38).
#[test]
fn a_tab_drawn_disabled_opens_adjust_and_is_kept() {
    let workspace = workspaces::Workspace::builtin_complete();
    let detail = workspace.position("detail").unwrap();
    assert!(!workspace.enabled()[detail]);
    let mut shell = opened_on("detail");
    assert_eq!(shell.workspace.panel_tab, ADJUST);
    assert_eq!(kept_tab(&shell), Some("detail"));
    shell.choose_tab(5);
    assert_eq!(kept_tab(&shell), Some("raw"));
}

/// The History tab, drawn disabled before its section was built, is kept and opened
/// by its id as every tab is; the Photos tab's opens the Photos tab.
#[test]
fn the_history_tab_is_kept_and_opened_by_its_id() {
    assert_eq!(opened_on("photos").workspace.panel_tab, PHOTOS);
    let shell = opened_on("history");
    assert_eq!(shell.workspace.panel_tab, HISTORY);
    assert_eq!(kept_tab(&shell), Some("history"));
    assert_eq!(shell.workspace.shown.position("history"), Some(HISTORY));
}

/// `settings.toml`'s `workspace` is kept as read, one with no workspace too, which
/// shows the Complete workspace until another is chosen (decision 96).
#[test]
fn the_workspace_settings_name_is_kept_as_read() {
    let ctx = egui::Context::default();
    let settings = Settings {
        workspace: "portraits".to_owned(),
        ..Settings::default()
    };
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix);
    let (workspace, warnings) = workspaces::Workspace::open(None, &settings.workspace);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    shell.open_workspace(workspace);
    assert_eq!(shell.workspace.shown.id, workspaces::COMPLETE);
    assert_eq!(shell.to_settings(&ctx).workspace, "portraits");
}

/// View › Workspace's items and the shell's switching (decision 96): the built-in
/// workspaces, then a person's own by its file's name, the one shown checked. Choosing
/// one shows it on the tab last shown in it, else the tab it opens on, Essentials'
/// Adjust, a tab kept that it lacks too; keeps it in settings and its tab in
/// `state.toml`, each workspace its own; chosen again, nothing changes.
#[test]
fn switching_shows_each_workspace_on_its_own_tab_last_shown() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let folder = crate::testing::settings::Folder::new("switching");
    let files = folder.0.join("workspaces");
    std::fs::create_dir_all(&files).expect("made");
    let own = "name = \"Portraits\"\n[[tabs]]\nid = \"photos\"\n\
               [[tabs]]\nid = \"skin\"\ntitle = \"Skin\"\n\
               [order]\nphotos = [\"collections\", \"export\"]\nskin = [\"exposure\"]\n";
    std::fs::write(files.join("portraits.toml"), own).expect("written");
    let (workspaces, warnings) = workspaces::Workspaces::read(Some(&files));
    assert!(warnings.is_empty(), "{warnings:?}");
    let (recents, _) = Recents::open(folder.0.join("state.toml"), Vec::new);
    let mut shell = Shell {
        recents,
        ..Shell::listing(
            &Settings::default(),
            Locale::EnGb,
            OperatingSystem::Nix,
            workspaces,
        )
    };
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    let choose = |shell: &mut Shell, id: &str| {
        let state = shell.state(&ctx, false, false);
        shell.run(actions::workspace(id), &state, &ctx, &[]);
    };
    shell.choose_tab(5);
    choose(&mut shell, workspaces::ESSENTIALS);
    assert_eq!(shell.workspace.shown.id, workspaces::ESSENTIALS);
    let adjust = shell.workspace.shown.position("adjust").expect("Adjust");
    assert_eq!(shell.workspace.panel_tab, adjust);
    assert_eq!(shell.to_settings(&ctx).workspace, workspaces::ESSENTIALS);
    let history = shell.workspace.shown.position("history").expect("History");
    shell.choose_tab(history);
    choose(&mut shell, workspaces::COMPLETE);
    assert_eq!(
        (shell.workspace.shown.id.as_str(), shell.workspace.panel_tab),
        ("complete", 5)
    );
    choose(&mut shell, workspaces::ESSENTIALS);
    assert_eq!(shell.workspace.panel_tab, history);
    shell.recents.flush();
    let kept = std::fs::read_to_string(folder.0.join("state.toml")).expect("written");
    assert!(kept.contains("complete = \"raw\""), "{kept}");
    assert!(kept.contains("essentials = \"history\""), "{kept}");
    // Chosen again, nothing changes.
    choose(&mut shell, workspaces::ESSENTIALS);
    assert_eq!(shell.workspace.panel_tab, history);
    // A tab kept that this workspace lacks opens the one it opens on.
    shell.recents.set_tab(workspaces::ESSENTIALS, "raw");
    choose(&mut shell, workspaces::COMPLETE);
    choose(&mut shell, workspaces::ESSENTIALS);
    assert_eq!(shell.workspace.panel_tab, adjust);
    // A person's own, from its file, listed by its name and checked once shown.
    choose(&mut shell, "portraits");
    assert_eq!(shell.workspace.shown.id, "portraits");
    assert_eq!(
        shell
            .workspace
            .shown
            .tab(shell.workspace.panel_tab)
            .expect("a tab")
            .id,
        "skin"
    );
    assert_eq!(shell.to_settings(&ctx).workspace, "portraits");
    let state = shell.state(&ctx, false, false);
    let items = shell.workspace_items(&ctx);
    let lists = menus::Lists {
        recents: &[],
        workspaces: &items,
        tabs: &[],
    };
    let anchor = egui::Rect::NOTHING;
    let menu = menus::request(&ctx, shell.bound(), &state, lists, &shell.steps, anchor);
    let workspace = menu
        .entries
        .iter()
        .filter_map(|entry| match entry {
            popup::Entry::Submenu(menu) => Some(menu),
            _ => None,
        })
        .flat_map(|menu| &menu.entries)
        .find_map(|entry| match entry {
            popup::Entry::Submenu(submenu) if submenu.id == "menu-workspace" => Some(submenu),
            _ => None,
        })
        .expect("View › Workspace");
    let shown: Vec<(&str, &str, Option<bool>)> = workspace
        .entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) => (item.id.as_str(), item.text.as_str(), item.checked),
            popup::Entry::Separator => ("-", "-", None),
            other => panic!("not a workspace: {other:?}"),
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("workspace-complete", "Complete", Some(false)),
            ("workspace-essentials", "Essentials", Some(false)),
            ("workspace-portraits", "Portraits", Some(true)),
            ("-", "-", None),
            ("customise-workspace", "Customise Workspace…", None),
        ]
    );
}

/// Where `--conf` sets `workspace` for the run, it is shown, and no other can be chosen,
/// as the settings store refuses the change: View › Workspace's items are disabled,
/// each saying why, as a Settings row does, and choosing one changes nothing (decision
/// 43).
#[test]
fn a_workspace_given_by_conf_cannot_be_switched() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let folder = crate::testing::settings::Folder::new("workspace-given");
    let given = settings::overrides(&["workspace=essentials".to_owned()]).expect("read");
    let (keeper, settings) = Keeper::open_with(folder.storage(), &given);
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix);
    shell.workspace.given = keeper.overridden(&settings::registry::WORKSPACE);
    let (workspace, _) = shell.workspace.workspaces.open(&settings.workspace);
    shell.open_workspace(workspace);
    assert_eq!(shell.workspace.shown.id, workspaces::ESSENTIALS);
    let state = shell.state(&ctx, false, false);
    shell.run(actions::workspace(workspaces::COMPLETE), &state, &ctx, &[]);
    assert_eq!(shell.workspace.shown.id, workspaces::ESSENTIALS);
    assert_eq!(shell.to_settings(&ctx).workspace, workspaces::ESSENTIALS);
    let workspaces = shell.workspace_items(&ctx);
    let lists = menus::Lists {
        recents: &[],
        workspaces: &workspaces,
        tabs: &[],
    };
    let anchor = egui::Rect::NOTHING;
    let menu = menus::request(&ctx, shell.bound(), &state, lists, &shell.steps, anchor);
    fn items(entries: &[popup::Entry]) -> Vec<&popup::Item> {
        let each = entries.iter().flat_map(|entry| match entry {
            popup::Entry::Item(item) => vec![item],
            popup::Entry::Submenu(submenu) => items(&submenu.entries),
            popup::Entry::Separator | popup::Entry::Heading(_) | popup::Entry::Group(_) => {
                Vec::new()
            }
        });
        each.collect()
    }
    let drawn = items(&menu.entries);
    for id in ["workspace-complete", "workspace-essentials"] {
        let item = drawn.iter().find(|item| item.id == id).expect(id);
        assert!(!item.enabled, "{id}");
        assert_eq!(
            item.tip.as_deref(),
            Some("Set by --conf for this run"),
            "{id}"
        );
    }
}

/// The tab an earlier build kept in settings, `edit.tab`, moves once into `state.toml` as
/// the Complete workspace's, as the app starts (`launch::run`); one this build lacks, or one
/// that cannot be chosen yet, opens Adjust and is forgotten once the user chooses a tab,
/// after Geometry and then Adjust, which the next start opens. `settings.toml` keeps the
/// old key as it was, never read again (decision 96).
#[test]
fn the_old_tab_moves_into_state_and_is_forgotten_once_the_user_chooses_one() {
    let ctx = egui::Context::default();
    for old in ["optics", "base", "detail", "raw"] {
        let folder = crate::testing::settings::Folder::new(&format!("moved-tab-{old}"));
        let text = format!("version = 1\n\n[edit]\ntab = \"{old}\"\n");
        std::fs::write(folder.settings(), text).expect("written");
        let state = folder.0.join("state.toml");
        let start = || {
            let (keeper, settings) = Keeper::open(folder.storage());
            let (mut recents, _) = Recents::open(state.clone(), Vec::new);
            recents.move_tab(workspaces::COMPLETE, || keeper.old_tab());
            let mut shell = Shell {
                recents,
                ..Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix)
            };
            shell.open_workspace(workspaces::Workspace::builtin_complete());
            shell
        };
        let mut shell = start();
        assert_eq!(kept_tab(&shell), Some(old));
        let opens = if old == "raw" { 5 } else { ADJUST };
        assert_eq!(shell.workspace.panel_tab, opens, "{old}");
        for tab in [3, ADJUST] {
            shell.apply(Intent::PanelTab(tab), &ctx, &[]);
        }
        shell.recents.flush();
        drop(shell);
        let written = std::fs::read_to_string(&state).expect("written");
        assert!(
            written.contains("complete = \"adjust\""),
            "{old}: {written}"
        );
        assert!(folder.text().contains(&format!("tab = \"{old}\"")));
        let shell = start();
        assert_eq!(shell.workspace.panel_tab, ADJUST, "{old}");
        assert_eq!(kept_tab(&shell), Some("adjust"));
    }
}

/// The Metadata tool's commands the app sent since the test last looked.
fn metadata_sent(harness: &mut Harness<'_, Bench>) -> Vec<Command> {
    let commands = harness.state_mut().take_commands().into_iter();
    commands
        .filter(|command| matches!(command, Command::SetMetadata { .. }))
        .collect()
}

/// The draft [`title_typed`] leaves, as Return would send it to the photo open.
fn title_sent(typed: &str) -> Command {
    Command::SetMetadata {
        photos: vec![PathBuf::from(OPEN_PHOTO)],
        values: Vec::new(),
        fields: vec![("dc:title".to_owned(), Some(typed.to_owned()))],
    }
}

/// Export moved to Adjust, then Ctrl+E with Title typed and no press to end it: in the
/// Photos tab, the reveal leaves that tab, whose Metadata section stays open but is drawn
/// no more to see the field's focus leave; in Find Tool…'s search over Adjust, the reveal
/// closes the search onto Adjust, its tab unchanged. Either way the draft goes to the photo
/// it began on (decision 110).
#[test]
fn a_draft_is_sent_when_a_reveal_leaves_its_tab() {
    for searched in [false, true] {
        let mut harness = metadata_bench();
        let moved = workspaces::Move::ToTab {
            tool: export::ID,
            from: Some("photos".to_owned()),
            to: "adjust".to_owned(),
        };
        assert!(harness.state_mut().shell.workspace.shown.apply(&moved));
        if searched {
            harness.state_mut().shell.choose_tab(ADJUST);
            harness.state_mut().shell.toggle_find();
            harness.run();
            let field = harness.get_by_role_and_label(Role::SearchInput, "Find a tool");
            field.type_text("metadata");
            harness.run();
            harness.key_press(Key::Enter);
        } else {
            let ctx = harness.ctx.clone();
            harness.state_mut().shell.reveal(metadata::ID, &ctx);
        }
        harness.run();
        type_title(&mut harness, "Morning market");
        assert_eq!(metadata_sent(&mut harness), [], "{searched}");
        harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
        harness.run();
        let shell = &harness.state().shell;
        assert_eq!(shell.workspace.panel_tab, ADJUST, "{searched}");
        assert!(shell.workspace.find.is_none(), "{searched}");
        assert!(shell.section_open(&export::definition().tool), "{searched}");
        assert_eq!(shell.workspace.reveal, None, "the reveal handled");
        let sent = metadata_sent(&mut harness);
        assert_eq!(sent, [title_sent("Morning market")], "{searched}");
    }
}

/// Title typed in the Photos tab, then Adjust chosen by its key with no press to end it:
/// the draft goes to the photo it began on, once. A click on the tab needs none of this,
/// its press ending the field as any press elsewhere does.
#[test]
fn a_draft_is_sent_when_a_tab_key_leaves_its_tab() {
    let mut harness = title_typed("Morning market");
    assert_eq!(metadata_sent(&mut harness), []);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    assert_eq!(metadata_sent(&mut harness), [title_sent("Morning market")]);
    // Back in its tab, nothing goes again.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.run();
    assert_eq!(metadata_sent(&mut harness), []);
}

/// The bench of [`metadata_bench`] with its photo one of two copies, the tool revealed and
/// `typed` typed into Copy with no press to end it: a draft, nothing sent yet.
fn copy_typed(typed: &str) -> Harness<'static, Bench> {
    use apertrust_engine::session::{CopyState, MetadataState};
    let mut harness = metadata_bench();
    harness.state().queue(Event::Metadata(MetadataState {
        through: 0,
        photo: PathBuf::from(OPEN_PHOTO),
        fields: Vec::new(),
        copy: CopyState {
            name: String::new(),
            number: 1,
            count: 2,
        },
        preserved_file_name: None,
        darktable: false,
    }));
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    harness.get_by_label("Copy").click();
    harness.run();
    harness.get_by_label("Copy").type_text(typed);
    harness.run();
    harness
}

/// The `RenameCopy` commands the app sent since the test last looked.
fn renames_sent(harness: &mut Harness<'_, Bench>) -> Vec<Command> {
    let commands = harness.state_mut().take_commands().into_iter();
    commands
        .filter(|command| matches!(command, Command::RenameCopy { .. }))
        .collect()
}

/// Copy's name typed, the photo one of two copies, and Adjust chosen by its key with no
/// press to end the field: the photo stays, so the draft goes as Return sends it, one
/// `RenameCopy`, and back in the Photos tab the field shows the name, nothing sent again.
#[test]
fn a_copy_draft_is_sent_when_its_tab_is_left() {
    let mut harness = copy_typed("Black and white");
    assert_eq!(renames_sent(&mut harness), []);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    let named = Command::RenameCopy {
        name: "Black and white".to_owned(),
    };
    assert_eq!(renames_sent(&mut harness), [named]);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.run();
    assert_eq!(renames_sent(&mut harness), []);
    let copy = harness.get_by_label("Copy").accesskit_node().value();
    assert_eq!(copy.as_deref(), Some("Black and white"));
}

/// Copy's name typed with no press to end the field, then Ctrl+E revealing Export in the
/// Photos tab, which closes Metadata: the photo stays, so the draft goes as Return sends it.
#[test]
fn a_copy_draft_is_sent_as_export_s_reveal_closes_the_tool() {
    let mut harness = copy_typed("Black and white");
    assert_eq!(renames_sent(&mut harness), []);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run();
    harness.run();
    let shell = &harness.state().shell;
    assert!(!shell.section_open(&metadata::definition().tool));
    assert!(shell.section_open(&export::definition().tool));
    let named = Command::RenameCopy {
        name: "Black and white".to_owned(),
    };
    assert_eq!(renames_sent(&mut harness), [named]);
}

/// Copy's name typed with no press to end the field, then File › Close leaving the photo:
/// `RenameCopy` names no photo, so the draft is dropped with the photo, never sent.
#[test]
fn a_copy_draft_is_dropped_as_its_photo_leaves() {
    let mut harness = copy_typed("Black and white");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .run_actions([ActionId::CLOSE], &ctx, &[]);
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(renames_sent(&mut harness), []);
}

/// Colour Calibration through the app's frame, in the Tools panel as it draws it: two
/// tabs, Adaptation and Mixer; on Mixer the six groups, closed at first; and Red opened, a
/// slider of it writing its control as it did on darktable's own tab.
#[test]
fn colour_calibration_s_mixer_tab_holds_six_closed_groups_and_a_red_slider_writes() {
    let mut harness = bench(OperatingSystem::Mac);
    harness
        .state_mut()
        .shell
        .set_section_open("colour_calibration", true);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Adaptation");
    assert_eq!(harness.query_all_by_label("CAT").count(), 0);
    harness.get_by_role_and_label(Role::ComboBox, "Method");
    harness.get_by_role_and_label(Role::Tab, "Mixer").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Method")
            .is_none()
    );
    let groups = [
        "Red",
        "Green",
        "Blue",
        "Colourfulness",
        "Brightness",
        "Black & white",
    ];
    for group in groups {
        let node = harness.get_by_role_and_label(Role::Button, group);
        assert_eq!(
            node.accesskit_node().data().is_expanded(),
            Some(false),
            "{group}"
        );
    }
    harness.get_by_role_and_label(Role::Button, "Red").click();
    harness.run();
    harness.run();
    let red = harness.get_by_role_and_label(Role::Button, "Red");
    assert_eq!(red.accesskit_node().data().is_expanded(), Some(true));
    let slider = harness.get_by_role_and_label(Role::Slider, "Red, from green");
    slider.focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    let written = harness.state().commands().into_iter().any(|command| {
        matches!(
            &command,
            Command::SetControl { tool, control, .. }
                if tool == "colour_calibration" && control == "red_from_green"
        )
    });
    assert!(written, "{:?}", harness.state().commands());
}

/// A middle-click on the Tone Equalizer's band graph shows Sliders, the change the switch
/// makes, as darktable's middle-click switches its two layouts; a primary click on it shows
/// the graph still.
#[test]
fn a_middle_click_on_the_tone_equalizer_s_graph_shows_sliders() {
    // A window tall enough to show the graph.
    let size = egui::vec2(1200.0, 3000.0);
    let mut harness = bench_in(OperatingSystem::Mac, &Settings::default(), size, 1.0);
    harness
        .state_mut()
        .shell
        .set_section_open("tone_equalizer", true);
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    harness.run();
    let shown = |harness: &Harness<'_, Bench>| harness.state().shell.shown_as("tone_equalizer");
    assert_eq!(shown(&harness), ShownAs::Graph);
    harness.get_by_role_and_label(Role::Group, GRAPH).click();
    harness.run();
    harness.run();
    assert_eq!(shown(&harness), ShownAs::Graph, "after a primary click");
    harness
        .get_by_role_and_label(Role::Group, GRAPH)
        .click_button_modifiers(egui::PointerButton::Middle, Modifiers::NONE);
    harness.run();
    harness.run();
    assert_eq!(shown(&harness), ShownAs::Sliders);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, GRAPH)
            .is_none()
    );
    harness.get_by_role_and_label(Role::Slider, "−8 EV, blacks");
}

/// The Tone Equalizer through the app's frame: one page with no tab, the Show as switch alone
/// on the strip's row and never disabled, turning the bands to their graph and the shell
/// keeping it with the Zones group opened or closed.
#[test]
fn the_tone_equalizer_s_one_page_and_its_show_as_switch_work_in_the_frame() {
    let mut harness = bench(OperatingSystem::Mac);
    harness
        .state_mut()
        .shell
        .set_section_open("tone_equalizer", true);
    harness.run();
    for old in ["Simple", "Advanced", "Masking", "Tones", "Zones"] {
        assert!(harness.query_by_role_and_label(Role::Tab, old).is_none());
    }
    // Sliders first, the switch lit on them.
    harness.get_by_role_and_label(Role::Slider, "−8 EV, blacks");
    let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
    assert_eq!(sliders.accesskit_node().toggled(), Some(Toggled::True));
    assert!(
        harness
            .query_by_role_and_label(Role::Group, GRAPH)
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().shell.shown_as("tone_equalizer"),
        ShownAs::Graph
    );
    harness.get_by_role_and_label(Role::Group, GRAPH);
    harness.get_by_role_and_label(Role::Slider, "Curve smoothing");
    // Zones is a group of the same page, closed at first: opened, the graph and the switch
    // stay, live.
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "Zone shift")
            .is_none()
    );
    harness
        .state_mut()
        .shell
        .set_group_open("tone_equalizer", "zones", true);
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "Zone shift");
    harness.get_by_role_and_label(Role::Group, GRAPH);
    for view in ["Show as Sliders", "Show as Graph"] {
        let button = harness.get_by_role_and_label(Role::RadioButton, view);
        assert!(!button.accesskit_node().is_disabled(), "{view}");
    }
}

/// The tone equalizer's session values with the tool on and the wand allowed, counted
/// through `through`.
fn fit_zones_values(through: u64) -> Values {
    let mut values = photo_values(0.0, through);
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == "tone_equalizer")
        .expect("the Tone Equalizer among the tools");
    state.enabled = true;
    state.off = false;
    for action in &mut state.actions {
        action.available = true;
    }
    values
}

/// The zones' reading, counted through `through`.
fn zones_reading(through: u64) -> Event {
    use apertrust_engine::session::ReadoutReading;
    use apertrust_plugin::{Histogram, ReadoutValue};
    Event::Readout(ReadoutReading {
        tool: "tone_equalizer".to_owned(),
        readout: "mask_histogram".to_owned(),
        through,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [-8.0, 0.0],
            channels: vec![vec![10; 256]],
            pixels: 2560,
            percentiles: Vec::new(),
        })),
        too_large: false,
    })
}

/// Whether the wand, Fit zones, is drawn disabled.
fn wand_disabled(harness: &Harness<'_, Bench>) -> bool {
    let wand = harness.get_by_role_and_label(Role::Button, "Fit zones");
    wand.accesskit_node().is_disabled()
}

/// The bench with the Tone Equalizer on and its reading in, Fit zones pressed once: the
/// command's number, and the number of commands the reading and the values counted before.
/// With `typed`, a value of the tool's was set just before the press, still shown over the
/// session's report.
fn fit_zones_pressed(typed: bool) -> (Harness<'static, Bench>, u64, u64) {
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &Settings::default(),
        egui::vec2(1200.0, 3000.0),
        1.0,
    );
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Values(fit_zones_values(through)));
    harness
        .state_mut()
        .shell
        .set_section_open("tone_equalizer", true);
    harness.state().queue(zones_reading(through));
    harness.run();
    harness.run();
    assert!(!wand_disabled(&harness), "a reading has come");
    if typed {
        let typed = Pending::Control {
            tool: "tone_equalizer",
            control: "zone_shift",
            value: ControlValue::Number(1.0),
        };
        harness.state_mut().mirror.pend(through + 50, typed);
    }
    harness
        .get_by_role_and_label(Role::Button, "Fit zones")
        .click();
    harness.run();
    harness.run();
    assert!(
        wand_disabled(&harness),
        "pressed, it waits for the new reading"
    );
    let pressed = harness.state().record.count();
    (harness, through, pressed)
}

/// Fit zones, pressed, waits for a reading newer than its press: the wand is drawn disabled
/// from the press, where the session would refuse a second press for want of a current
/// reading, and enabled again when a reading counted through the compute comes (decision
/// 107); one counted before it leaves it waiting.
#[test]
fn fit_zones_waits_for_a_reading_newer_than_its_press() {
    let (mut harness, through, pressed) = fit_zones_pressed(false);
    harness.state().queue(zones_reading(through));
    harness.run();
    assert!(
        wand_disabled(&harness),
        "a reading counted before the press"
    );
    harness.state().queue(zones_reading(pressed));
    harness.run();
    harness.run();
    assert!(
        !wand_disabled(&harness),
        "the reading counted through the press"
    );
}

/// A Fit zones pressed with a value typed in the tool just before it, still shown over the
/// session's report, is enabled again by values that leave the report's controls as they
/// were, as one pressed with none is.
#[test]
fn a_fit_zones_that_changed_nothing_enables_the_wand_again_over_a_typed_value() {
    let (mut harness, _, pressed) = fit_zones_pressed(true);
    harness
        .state()
        .queue(Event::Values(fit_zones_values(pressed)));
    harness.run();
    harness.run();
    assert!(!wand_disabled(&harness));
}

/// A Fit zones the session refuses changes nothing, so no reading follows it: the wand is
/// enabled again by the refusal, one of another command leaving it waiting.
#[test]
fn a_refused_fit_zones_enables_the_wand_again() {
    let (mut harness, _, pressed) = fit_zones_pressed(false);
    let refused = |command| {
        Event::Failed(SessionError::Refused {
            command,
            error: Box::new(SessionError::NotComputed {
                tool: "tone_equalizer".to_owned(),
                compute: "fit_zones".to_owned(),
            }),
        })
    };
    harness.state().queue(refused(pressed + 1));
    harness.run();
    assert!(wand_disabled(&harness), "another command's refusal");
    harness.state().queue(refused(pressed));
    harness.run();
    harness.run();
    assert!(!wand_disabled(&harness), "its own refusal");
}

/// A Fit zones whose values the session reports with the tool's controls as they were
/// changed nothing, so no render and no reading follows: the wand is enabled again by those
/// values, not by ones that do not include it yet or that moved the controls.
#[test]
fn a_fit_zones_that_changed_nothing_enables_the_wand_again() {
    let (mut harness, _, pressed) = fit_zones_pressed(false);
    let mut before = fit_zones_values(pressed - 1);
    harness.state().queue(Event::Values(before.clone()));
    harness.run();
    assert!(wand_disabled(&harness), "values that do not include it");
    let state = (before.tools.iter_mut()).find(|state| state.tool == "tone_equalizer");
    let state = state.expect("the Tone Equalizer among the tools");
    state.enabled = false;
    before.through = pressed;
    harness.state().queue(Event::Values(before));
    harness.run();
    assert!(wand_disabled(&harness), "values that moved the controls");
    harness
        .state()
        .queue(Event::Values(fit_zones_values(pressed)));
    harness.run();
    harness.run();
    assert!(
        !wand_disabled(&harness),
        "values with the controls as they were"
    );
}

/// The Tone Equalizer's Zones group closed: Fit zones, the wand on its header, sends the
/// session's compute once the zones' reading has come, and Show zones, the eye beside it,
/// turns the zones view on; neither opens the group, which stays as it was (decisions 100
/// and 107).
#[test]
fn the_zones_header_s_wand_and_eye_work_with_the_group_closed() {
    use apertrust_engine::session::ReadoutReading;
    use apertrust_plugin::{Histogram, Percentile, ReadoutValue};
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &Settings::default(),
        egui::vec2(1200.0, 3000.0),
        1.0,
    );
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    let through = harness.state().record.count();
    // The session's values with the tool on, as the wand and the eye need, and it allowing
    // the wand, the zones view shown as `view` says.
    let reported = |view| {
        let mut values = photo_values(0.0, through);
        let state = (values.tools.iter_mut())
            .find(|state| state.tool == "tone_equalizer")
            .expect("the Tone Equalizer among the tools");
        state.enabled = true;
        state.off = false;
        state.view = view;
        for action in &mut state.actions {
            action.available = true;
        }
        values
    };
    harness.state().queue(Event::Values(reported(None)));
    harness
        .state_mut()
        .shell
        .set_section_open("tone_equalizer", true);
    harness.run();
    harness.run();
    let closed =
        |harness: &Harness<'_, Bench>| !harness.state().shell.group_open("tone_equalizer", "zones");
    assert!(closed(&harness));
    harness.state_mut().forget_sent();

    // The wand waits for the zones' reading.
    let wand = harness.get_by_role_and_label(Role::Button, "Fit zones");
    assert!(wand.accesskit_node().is_disabled());
    harness.state().queue(Event::Readout(ReadoutReading {
        tool: "tone_equalizer".to_owned(),
        readout: "mask_histogram".to_owned(),
        through,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [-8.0, 0.0],
            channels: vec![vec![10; 256]],
            pixels: 2560,
            percentiles: [(0.05, -6.0), (0.95, -1.0)]
                .map(|(share, value)| Percentile { share, value })
                .to_vec(),
        })),
        too_large: false,
    }));
    harness.run();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Fit zones")
        .click();
    harness.run();
    let sent = harness.state_mut().take_commands();
    let computes: Vec<_> = sent
        .iter()
        .filter(|command| matches!(command, Command::Compute { .. }))
        .collect();
    assert_eq!(
        computes,
        [&Command::Compute {
            tool: "tone_equalizer".to_owned(),
            compute: "fit_zones".to_owned(),
        }]
    );
    assert!(closed(&harness), "the wand left the group closed");

    // The eye turns the zones view on.
    harness.get_by_label("Show zones").click();
    harness.run();
    let shown = (harness.state_mut().take_commands().into_iter())
        .any(|command| matches!(command, Command::ShowView(Some(_))));
    assert!(shown, "the eye asked for the zones view");
    assert!(closed(&harness), "the eye left the group closed");

    // The view on, pressed again it asks for none.
    harness
        .state()
        .queue(Event::Values(reported(Some("zones"))));
    harness.run();
    harness.run();
    harness.get_by_label("Show zones").click();
    harness.run();
    let off = (harness.state_mut().take_commands().into_iter())
        .any(|command| matches!(command, Command::ShowView(None)));
    assert!(off, "the eye asked for no view");
    assert!(closed(&harness), "the eye left the group closed");
}
