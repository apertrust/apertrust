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

//! Reveals: View › Collections, Export… and the sections they close.

use apertrust_ui::testing::harness;

use super::*;
use crate::testing::actions::registry;

/// A workspace with Collections in no tab shown keeps View › Collections and L: they
/// reveal it in the Hidden tab, shown for the moment while Show Hidden Tools is off, and
/// gone again once another tab is chosen (decision 96).
#[test]
fn view_collections_reveals_collections_in_the_hidden_tab_where_no_tab_holds_it() {
    let folder = crate::testing::settings::Folder::new("no-collections");
    // Every tool seen, so none is placed as new: Collections is in no tab.
    let seen: Vec<String> = workspaces::known()
        .iter()
        .map(|id| format!("\"{id}\""))
        .collect();
    let seen = seen.join(", ");
    let text =
        format!("seen = [{seen}]\n[[tabs]]\nid = \"skin\"\n[order]\nskin = [\"exposure\"]\n");
    std::fs::write(folder.0.join("own.toml"), text).unwrap();
    let (workspace, _) = workspaces::Workspace::open(Some(&folder.0), "own");
    assert_eq!(workspace.holding(collections::ID), None);
    assert!(workspace.hides(collections::ID));
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.open_workspace(workspace);
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.hidden_tab, None);
    let collections = registry().action(ActionId::SHOW_COLLECTIONS).unwrap();
    assert!(collections.enabled(&state));
    // Closed, it is opened, and scrolled to as the Hidden tab shows, as any reveal.
    shell.set_section_open(collections::ID, false);
    shell.run(ActionId::SHOW_COLLECTIONS, &state, &ctx, &[]);
    assert_eq!(shell.shown_tab().map(|tab| tab.id.as_str()), Some("hidden"));
    assert!(shell.shown_tab().unwrap().holds(collections::ID));
    assert!(shell.collections_open().collections);
    assert_eq!(shell.workspace.reveal, Some(collections::ID));
    assert!(shell.revealing());
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.hidden_tab, Some(true));
    assert!(!state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS));
    // Another tab chosen: the Hidden tab goes, as it was there only for the moment.
    shell.run(ActionId::PANEL_TABS[0], &state, &ctx, &[]);
    assert_eq!(shell.shown_tab().map(|tab| tab.id.as_str()), Some("skin"));
    assert_eq!(shell.state(&ctx, false, false).hidden_tab, None);
}

#[test]
fn view_collections_chooses_the_first_tab_holding_collections_and_pressed_again_nothing() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.state_mut().shell.workspace.panel_tab = 3;
    harness.run();
    harness.key_press(Key::L);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, COLLECTIONS);
    assert_eq!(COLLECTIONS, PHOTOS);
    // Kept as the tab last shown, as a click on a tab keeps it.
    assert_eq!(
        harness.state().shell.recents.tab(workspaces::COMPLETE),
        Some("photos")
    );
    harness.key_press(Key::L);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, COLLECTIONS);
    // From the menu button's menu too, View › Collections, with its key.
    harness.state_mut().shell.workspace.panel_tab = 3;
    alt(&mut harness, Key::V, Some("v"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Collections");
    assert_eq!(item.accesskit_node().data().keyboard_shortcut(), Some("L"));
    item.click();
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, COLLECTIONS);
}

/// `Shell::reveal` on the Metadata tool, which `App::tools_panel` runs for the Info
/// tool's Show in Metadata, opens it in its tab from another, as Add Tool ▸ shows a tool:
/// the Photos tab in the Complete workspace, the Hidden tab in Essentials, which places it
/// in none.
#[test]
fn show_in_metadata_opens_the_metadata_tool_in_its_tab() {
    let metadata = &metadata::definition().tool;
    let mut shell = opened_on("adjust");
    assert!(!shell.section_open(metadata));
    shell.reveal(metadata::ID, &egui::Context::default());
    assert_eq!(shell.shown_tab().map(|tab| tab.id.as_str()), Some("photos"));
    assert!(shell.section_open(metadata));
    assert_eq!(shell.workspace.reveal, Some(metadata::ID));
    let folder = crate::testing::settings::Folder::new("show-in-metadata");
    let mut shell = essentials(&folder, false);
    shell.reveal(metadata::ID, &egui::Context::default());
    assert_eq!(
        shell.shown_tab().map(|tab| tab.id.as_str()),
        Some(workspaces::HIDDEN)
    );
    assert!(shell.section_open(metadata));
}

/// The Metadata tool's Title typed in, then Ctrl+E with no press to end it: Export's
/// reveal closes the tool before the field sees its focus leave, and the draft still goes
/// to the photo it began on as the tool closes, before Export can run (decision 110).
#[test]
fn a_metadata_draft_is_sent_as_export_s_reveal_closes_the_tool() {
    use apertrust_engine::session::{CopyState, FieldValue, MetadataState};
    let drafts = |harness: &mut Harness<'_, Bench>| -> Vec<Command> {
        let commands = harness.state_mut().take_commands().into_iter();
        commands
            .filter(|command| matches!(command, Command::SetMetadata { .. }))
            .collect()
    };
    // Tall enough for the tool's fields to show unscrolled.
    let size = egui::vec2(1200.0, 1200.0);
    let mut harness = bench_in(OperatingSystem::Nix, &Settings::default(), size, 1.0);
    let title = "Morning market, Alfama".to_owned();
    let title = FieldValue::LangAlt(vec![("x-default".to_owned(), title)]);
    harness.state().queue(Event::Metadata(MetadataState {
        through: 0,
        photo: PathBuf::from(OPEN_PHOTO),
        fields: vec![("dc:title".to_owned(), Some(title))],
        copy: CopyState {
            name: String::new(),
            number: 1,
            count: 1,
        },
        preserved_file_name: None,
        darktable: false,
    }));
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    harness.get_by_label("Title").click();
    harness.run();
    harness.key_press(Key::End);
    harness.run();
    harness.get_by_label("Title").type_text(" today");
    harness.run();
    assert_eq!(drafts(&mut harness), []);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run();
    harness.run();
    let shell = &harness.state().shell;
    assert!(!shell.section_open(&metadata::definition().tool));
    assert!(shell.section_open(&export::definition().tool));
    assert_eq!(
        drafts(&mut harness),
        [Command::SetMetadata {
            photos: vec![PathBuf::from(OPEN_PHOTO)],
            values: Vec::new(),
            fields: vec![(
                "dc:title".to_owned(),
                Some("Morning market, Alfama today".to_owned())
            )],
        }]
    );
}

/// Ctrl+E (Cmd+E on the Mac) reveals the Export tool from another tab: it chooses the
/// Photos tab, opens the section and scrolls it into view, and opens no dialog.
#[test]
fn ctrl_e_reveals_the_export_tool_from_another_tab() {
    for (os, modifiers) in [
        (OperatingSystem::Mac, Modifiers::COMMAND),
        (OperatingSystem::Windows, Modifiers::COMMAND),
        (OperatingSystem::Nix, Modifiers::COMMAND),
    ] {
        let mut harness = bench(os);
        harness.run();
        assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST, "{os:?}");
        assert!(harness.query_by_label("Export 1 photo").is_none());
        harness.key_press_modifiers(modifiers, Key::E);
        harness.run_steps(4);
        let state = harness.state();
        assert_eq!(state.shell.workspace.panel_tab, PHOTOS, "{os:?}");
        assert!(
            state.shell.section_open(&export::definition().tool),
            "{os:?}"
        );
        assert_eq!(
            state.shell.workspace.reveal, None,
            "{os:?}: scrolled to once"
        );
        assert!(state.host.0.borrow().shown.is_none(), "{os:?}: no dialog");
        // Its header is scrolled to the top of the panel, Collections' above it, out of
        // view.
        let header = harness.get_by_role_and_label(Role::Button, "Export").rect();
        let tabs = harness.get_by_role_and_label(Role::Tab, "Photos").rect();
        let collections = harness
            .get_by_role_and_label(Role::Button, "Collections")
            .rect();
        assert!(
            header.top() < tabs.bottom() + 44.0,
            "{os:?} {header:?} {tabs:?}"
        );
        assert!(collections.bottom() <= header.top(), "{os:?}");
    }
}

/// Ctrl+E's reveal leaves the focus on the Export button, so Return exports; Esc gives
/// it back. Ctrl+Shift+E (Cmd+Shift+E) runs Export Again, its key shown in File.
#[test]
fn ctrl_e_focuses_the_export_button_and_ctrl_shift_e_runs_export_again() {
    for os in [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Nix,
    ] {
        let mut harness = bench(os);
        harness.run();
        harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
        harness.run_steps(4);
        let button = harness.get_by_role_and_label(Role::Button, "Export 1 photo");
        assert!(button.is_focused(), "{os:?}");
        harness.key_press(Key::Escape);
        harness.run_steps(4);
        assert_eq!(harness.ctx.memory(|m| m.focused()), None, "{os:?}");
        harness.state_mut().forget_sent();
        harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::E);
        harness.run_steps(4);
        // Export Again exports the photo open at once, as On conflict asks nothing.
        let sent = harness.state().commands();
        let exports: Vec<&[PathBuf]> = sent
            .iter()
            .filter_map(|command| match command {
                Command::Export { photos, .. } => Some(&photos[..]),
                _ => None,
            })
            .collect();
        assert_eq!(exports, [[PathBuf::from(OPEN_PHOTO)]], "{os:?}: {sent:?}");
    }
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Export Again");
    assert_eq!(
        item.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+Shift+E")
    );
}

/// File › Export… does the same from the menu button's menu, with its key shown, and
/// closed it leaves the tool open for the next time.
#[test]
fn export_in_the_menu_reveals_the_tool_and_the_tool_stays_open_until_it_is_closed() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.workspace.panel_tab = 3;
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Export…");
    assert_eq!(
        item.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+E")
    );
    item.click();
    harness.run_steps(4);
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
    assert!(
        harness
            .state()
            .shell
            .section_open(&export::definition().tool)
    );
    harness.get_by_role_and_label(Role::Button, "Export 1 photo");
    // A click on its header closes it, kept as `export` in `edit.sections`.
    harness
        .get_by_role_and_label(Role::Button, "Export")
        .click();
    harness.run_steps(4);
    assert!(
        !harness
            .state()
            .shell
            .section_open(&export::definition().tool)
    );
    assert!(harness.query_by_label("Export 1 photo").is_none());
    let kept = harness.state().shell.to_settings(&harness.ctx).edit;
    assert_eq!(kept.sections.get(export::ID), Some(&false));
    // Asked for again, it opens.
    harness.state_mut().shell.workspace.panel_tab = 3;
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    assert!(
        harness
            .state()
            .shell
            .section_open(&export::definition().tool)
    );
    harness.get_by_role_and_label(Role::Button, "Export 1 photo");
}

/// The Export tool is the Photos tab's last section, after Collections, and the tab
/// lists it last.
#[test]
fn the_export_tool_is_last_in_the_photos_tab() {
    assert_eq!(default_tools(PHOTOS).last(), Some(&export::ID));
    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().shell.workspace.panel_tab = PHOTOS;
    harness.state_mut().shell.set_section_open(export::ID, true);
    harness.run_steps(4);
    let collections = harness
        .get_by_role_and_label(Role::Button, "Collections")
        .rect();
    let export = harness.get_by_role_and_label(Role::Button, "Export").rect();
    assert!(
        collections.top() < export.top(),
        "{collections:?} {export:?}"
    );
    // Every row of the tool is under its header, and its button under them all.
    let button = harness
        .get_by_role_and_label(Role::Button, "Export 1 photo")
        .rect();
    for row in ["Target storage", "On conflict", "File format", "Profile"] {
        let at = harness.get_by_role_and_label(Role::ComboBox, row).rect();
        assert!(
            export.bottom() <= at.top() && at.bottom() <= button.top(),
            "{row}"
        );
    }
}

/// The Photos tab's shell and its Export tool, kept from frame to frame.
struct Photos {
    shell: Shell,
    export: export::Export,
}

/// The Photos tab as `App::tools_panel` draws it, `height` points tall, in the Complete
/// workspace: Collections pinned and open, as declared, over Metadata, Styles and
/// Export, all drawn by [`utility_section`], Export on a photo ready; the reveal ended as
/// the app ends it, and Export's header opening or closing it.
fn photos_panel(height: f32) -> Harness<'static, Photos> {
    harness()
        .with_size(egui::vec2(320.0, height))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, photos: &mut Photos| {
                let ctx = ui.ctx().clone();
                ui.spacing_mut().item_spacing.y = 0.0;
                let shell = &photos.shell;
                let mirror = crate::testing::mirror::mirror();
                let (settings, state) = editing_state(&ctx, shell, &mirror);
                let revealed = shell.revealing();
                photos.export.set_shown(&export::Shown {
                    summary: export::SUMMARY_OPEN,
                    photo: export::Photo::Ready {
                        name: "IMG_2041.ARW".to_owned(),
                    },
                    others: export::Others::default(),
                    jobs: export::Jobs::default(),
                });
                let keys = collections::Keys::default();
                let mut collections = collections::Collections {
                    folder: &folder::Folder::None,
                    root: None,
                    counts: &HashMap::new(),
                    recent: &[],
                    open: shell.collections_open(),
                    tree: &shell.collections.tree,
                    inside: &HashMap::new(),
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                let no_titles = |id: &str| id.to_owned();
                let kept = styles::tool::Kept::default();
                let mut styles = styles::tool::StylesTool {
                    listed: &[],
                    applied: None,
                    kept: &kept,
                    unavailable: None,
                    titles: &no_titles,
                    alerts: true,
                    photos: 1,
                    clearable: true,
                    custom: true,
                    mode: shell.style_mode,
                    mode_given: false,
                };
                let mut metadata = metadata::Metadata::new(metadata::View::default());
                let mut drawn = tool_panel::utility::Asked::default();
                let mut utilities: [&mut dyn tool_panel::utility::PanelTool; 4] = [
                    &mut collections,
                    &mut styles,
                    &mut metadata,
                    &mut photos.export,
                ];
                let mut others =
                    |ui: &mut egui::Ui, id, cx: &mut tool_panel::utility::Context<'_>| {
                        utility_section(ui, id, cx, &mut utilities, shell, &state, &mut drawn);
                    };
                let panels = tool_panel::Panels::default();
                edit_tab(
                    ui,
                    shell,
                    &mirror,
                    &settings,
                    &state,
                    &panels,
                    false,
                    &mut others,
                );
                if revealed {
                    photos.shell.workspace.reveal = None;
                }
                if drawn.toggled.iter().any(|tool| tool.id == export::ID) {
                    photos
                        .shell
                        .toggle_section(&export::definition().tool, false);
                }
            },
            Photos {
                shell: opened_on("photos"),
                export: export::Export::new(export::Values::default()),
            },
        )
}

/// Where Collections' and Export's headers are drawn.
fn photos_drawn(harness: &Harness<'_, Photos>) -> (egui::Rect, egui::Rect) {
    let header = |name| harness.get_by_role_and_label(Role::Button, name).rect();
    (header("Collections"), header("Export"))
}

/// Export…'s reveal with Collections, Metadata and Styles open in the Photos tab: Export
/// is the only section left open there, its header at the top of the scrolling part,
/// under Collections' header and the band, its button taking the focus; the others are
/// kept closed as their headers' close keeps them, Collections still pinned.
#[test]
fn revealing_export_collapses_every_other_section_of_its_tab() {
    let mut harness = photos_panel(560.0);
    let others = [collections::ID, metadata::ID, styles::tool::ID];
    for id in others {
        harness.state_mut().shell.set_section_open(id, true);
    }
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(export::ID, &ctx);
    harness.run_steps(4);
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.reveal, None);
    assert!(shell.section_open(&export::definition().tool));
    let kept = shell.to_settings(&harness.ctx).edit;
    for id in others {
        assert_eq!(kept.sections.get(id), Some(&false), "{id}");
    }
    let pinned = shell.shown_tab().map(|tab| tab.pinned.clone());
    assert_eq!(pinned, Some(vec![collections::ID]));
    let (collections, export) = photos_drawn(&harness);
    let band = 4.0;
    assert!(
        (export.top() - (collections.bottom() + band)).abs() < 1.0,
        "{collections:?} {export:?}"
    );
    let button = harness.get_by_role_and_label(Role::Button, "Export 1 photo");
    assert!(button.is_focused());
}

/// View › Collections (`show-collections`, L, the Toolbar's Collections) with Metadata,
/// Styles and Export open in the Photos tab and Collections closed: Collections opens,
/// the only section open there, at the top of the panel, the others kept closed.
#[test]
fn revealing_collections_collapses_every_other_section_of_its_tab() {
    let mut harness = photos_panel(560.0);
    let others = [metadata::ID, styles::tool::ID, export::ID];
    {
        let shell = &mut harness.state_mut().shell;
        shell.set_section_open(collections::ID, false);
        for id in others {
            shell.set_section_open(id, true);
        }
    }
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Export 1 photo");
    let (closed, _) = photos_drawn(&harness);
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SHOW_COLLECTIONS, &state, &ctx, &[]);
    harness.run_steps(4);
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.reveal, None);
    assert_eq!(shell.workspace.panel_tab, PHOTOS);
    assert!(shell.section_open(&collections::declared().tool));
    let kept = shell.to_settings(&harness.ctx).edit;
    assert_eq!(kept.sections.get(collections::ID), Some(&true));
    for id in others {
        assert_eq!(kept.sections.get(id), Some(&false), "{id}");
    }
    let (collections, export) = photos_drawn(&harness);
    assert_eq!(collections.top(), closed.top());
    assert!(
        collections.bottom() < export.top(),
        "{collections:?} {export:?}"
    );
    assert!(harness.query_by_label("Export 1 photo").is_none());
}

/// A reveal closes sections of its own tab alone: Export revealed in the Photos tab
/// leaves Adjust's open sections open, Scopes, pinned there, among them.
#[test]
fn a_reveal_never_touches_other_tabs() {
    let mut shell = opened_on("adjust");
    shell.workspace.single_tool = false;
    let open = ["white_balance", "colour_calibration", "exposure"];
    for tool in open {
        shell.set_section_open(tool, true);
    }
    let scopes = &scopes::declared().tool;
    assert!(shell.section_open(scopes));
    shell.reveal(export::ID, &egui::Context::default());
    assert_eq!(shell.workspace.panel_tab, PHOTOS);
    assert!(shell.section_open(&export::definition().tool));
    for tool in open {
        assert!(shell.section_open(processing(tool)), "{tool}");
    }
    assert!(shell.section_open(scopes));
}

/// A click on a header inside the panel opens its section alone, as it always has:
/// Export opened by its header leaves Collections and Metadata open, in a panel tall
/// enough to show its header under them.
#[test]
fn a_click_on_a_header_never_collapses_another_section() {
    let mut harness = photos_panel(3000.0);
    harness
        .state_mut()
        .shell
        .set_section_open(metadata::ID, true);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Export")
        .click();
    harness.run_steps(4);
    let shell = &harness.state().shell;
    assert!(shell.section_open(&export::definition().tool));
    assert!(shell.section_open(&collections::declared().tool));
    assert!(shell.section_open(&metadata::definition().tool));
}

/// White balance's picker on, Exposure revealed in its tab with Open one processing
/// tool at a time off closes White balance and turns its picker off, once, as its
/// header's close would (decision 104); the revealed tool's own picker stays on.
#[test]
fn a_reveal_turns_off_a_collapsed_tool_s_picker() {
    let mut shell = one_tool_at_a_time(false);
    shell.reveal("exposure", &egui::Context::default());
    assert!(!shell.section_open(processing("white_balance")));
    assert_eq!(
        shell.closed_picker(Some(SPOT_PICKER)),
        Some(cursors::Ended::Closed("white_balance".to_owned()))
    );
    assert_eq!(shell.closed_picker(Some(SPOT_PICKER)), None);
    let exposure_picker = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "spot",
    };
    let mut shell = one_tool_at_a_time(false);
    shell.reveal("exposure", &egui::Context::default());
    assert_eq!(shell.closed_picker(Some(exposure_picker)), None);
}
