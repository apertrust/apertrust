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

use super::*;
use crate::testing::actions::registry;
use crate::tool_panel::header::Head;
use crate::tool_panel::utility::PanelTool;

/// Collections drawn as the Tools panel draws it (`utility_section`): its header every
/// tool's, open as `collections.open` says, with its own ⋯ items, its page through its
/// `UtilityTool`. Returns what it asked for.
fn drawn(ui: &mut egui::Ui, collections: &mut Collections<'_>) -> Vec<Action> {
    let (mirror, settings) = (crate::testing::mirror::mirror(), Settings::default());
    let (words, mut commands) = (translator(ui.ctx()), Vec::new());
    let mut cx = Context {
        mirror: Some(&mirror),
        registry: Some(registry()),
        settings: &settings,
        words: &words,
        commands: &mut commands,
    };
    let head = Head {
        open: collections.open.collections,
        enabled: true,
        ..Head::default()
    };
    let mut asked = Asked::default();
    let layout = Head::default();
    PanelTool::draw(collections, ui, &mut cx, head, layout, false, &mut asked);
    crate::testing::collections(asked.requests)
}
use crate::folder::Listing;

fn listing(photos: usize, done: bool) -> Folder {
    let photo = |i: usize| apertrust_engine::session::library::Photo {
        name: format!("IMG_{i}.ARW"),
        size: 1,
        modified: None,
        edit: apertrust_engine::session::library::EditState::None,
        rating: Default::default(),
        fields: Default::default(),
    };
    Folder::Open(Listing {
        name: "Wedding".to_owned(),
        path: PathBuf::from("/photos/Wedding"),
        subfolders: Vec::new(),
        photos: (0..photos).map(photo).collect(),
        done,
        taken: None,
        thumbnails: Default::default(),
    })
}

#[test]
fn the_empty_state_follows_the_folder() {
    assert_eq!(Empty::of(&Folder::None), Empty::Start);
    let reading = Folder::Opening {
        path: PathBuf::from("/photos/a"),
    };
    assert_eq!(Empty::of(&reading), Empty::Reading(Path::new("/photos/a")));
    let failed = Folder::Failed {
        path: PathBuf::from("/photos/a"),
        reason: Some("gone".to_owned()),
    };
    assert_eq!(
        Empty::of(&failed),
        Empty::Failed(Path::new("/photos/a"), Some("gone"))
    );
    // Listed but for a chunk: still reading; then none, or some.
    assert!(matches!(Empty::of(&listing(0, false)), Empty::Reading(_)));
    assert_eq!(
        Empty::of(&listing(0, true)),
        Empty::NoRaws { subfolders: false }
    );
    let Folder::Open(mut parent) = listing(0, true) else {
        unreachable!()
    };
    parent.subfolders = vec!["Day 1".to_owned()];
    assert_eq!(
        Empty::of(&Folder::Open(parent)),
        Empty::NoRaws { subfolders: true }
    );
    assert_eq!(Empty::of(&listing(3, true)), Empty::NoneChosen);
}

use crate::settings::Settings;
use apertrust_ui::components::{PanelBody, Section};
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// An open folder with subfolders and every photo listed.
fn wedding() -> Folder {
    let Folder::Open(mut listing) = listing(120, true) else {
        unreachable!()
    };
    listing.subfolders = vec!["Edits".to_owned(), "Selects".to_owned()];
    Folder::Open(listing)
}

/// Two recent folders, the second one that could not be opened.
fn recent() -> Vec<Recent<'static>> {
    vec![
        Recent {
            kind: OpenKind::Folder,
            path: Path::new("/photos/Portraits"),
            missing: None,
        },
        Recent {
            kind: OpenKind::Folder,
            path: Path::new("/photos/Gone"),
            missing: Some(Missing::Failed("the folder is missing")),
        },
    ]
}

fn sized(
    size: egui::Vec2,
    draw: impl Fn(&mut egui::Ui, &mut Vec<Action>) + 'static,
) -> Harness<'static, Vec<Action>> {
    themed(Theme::default(), size, draw)
}

fn themed(
    theme: Theme,
    size: egui::Vec2,
    draw: impl Fn(&mut egui::Ui, &mut Vec<Action>) + 'static,
) -> Harness<'static, Vec<Action>> {
    Harness::builder()
        .with_size(size)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, theme.clone());
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        })
        .build_ui_state(
            move |ui, actions: &mut Vec<Action>| draw(ui, actions),
            Vec::new(),
        )
}

/// Collections and its Folders, both open.
const OPEN_ALL: Open = Open {
    collections: true,
    folders: true,
};

/// The keys of the two ways to open, as a Linux keymap writes them.
fn keys() -> Keys {
    Keys {
        folder: Some("Ctrl+Shift+O".to_owned()),
        files: Some("Ctrl+O".to_owned()),
        import: Some("Ctrl+I".to_owned()),
    }
}

/// Collections drawn from `folder` and `recent`, its parts open as `open` says, the
/// open folder's subfolders shown while `tree`.
fn collections_drawn(
    size: egui::Vec2,
    folder: impl Fn() -> Folder + 'static,
    recent: impl Fn() -> Vec<Recent<'static>> + 'static,
    open: Open,
    tree: bool,
) -> Harness<'static, Vec<Action>> {
    sized(size, move |ui, actions| {
        let (folder, recent, keys) = (folder(), recent(), keys());
        // The open folder closed where `tree` is false.
        let mut kept = BTreeMap::new();
        if let Some(path) = shown(&folder).filter(|_| !tree) {
            kept.insert(path.to_owned(), false);
        }
        let mut collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &HashMap::new(),
            recent: &recent,
            open,
            tree: &kept,
            inside: &HashMap::new(),
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    })
}

fn wedding_collections() -> Harness<'static, Vec<Action>> {
    collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, true)
}

/// The tree: the folder opened at its top, chosen, its subfolders a level in, each with
/// its level, the root's open state and its count, for screen readers; a click on a
/// subfolder chooses it.
#[test]
fn the_tree_holds_the_open_folder_and_its_subfolders_a_level_in() {
    let mut harness = wedding_collections();
    harness.run();
    harness.get_by_role_and_label(Role::Tree, "Folders");
    let open = harness.get_by_role_and_label(Role::TreeItem, "Wedding");
    let node = open.accesskit_node();
    assert_eq!(node.data().level(), Some(0));
    assert_eq!(node.data().is_expanded(), Some(true));
    assert_eq!(node.data().is_selected(), Some(true));
    assert_eq!(
        node.data().description(),
        Some("120 photos, /photos/Wedding")
    );
    for sub in ["Edits", "Selects"] {
        let row = harness.get_by_role_and_label(Role::TreeItem, sub);
        assert_eq!(row.accesskit_node().data().level(), Some(1), "{sub}");
        let path = format!("/photos/Wedding/{sub}");
        assert_eq!(row.accesskit_node().data().description(), Some(&*path));
    }
    harness
        .get_by_role_and_label(Role::TreeItem, "Edits")
        .click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [Action::Choose(PathBuf::from("/photos/Wedding/Edits"))]
    );
    // → and ← on the open folder show and hide its subfolders.
    harness
        .get_by_role_and_label(Role::TreeItem, "Wedding")
        .focus();
    harness.run();
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    assert_eq!(
        harness.state().last(),
        Some(&Action::ToggleTree(PathBuf::from("/photos/Wedding")))
    );
}

/// Each folder the tree's walk has counted has its count, for screen readers as on its
/// row; one not reached yet has none.
#[test]
fn a_walked_folder_has_its_count_and_one_not_reached_none() {
    let mut harness = sized(egui::vec2(320.0, 700.0), |ui, actions| {
        let (folder, recent, keys) = (wedding(), recent(), keys());
        let counts = HashMap::from([(PathBuf::from("/photos/Wedding/Edits"), 7)]);
        let mut collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &counts,
            recent: &recent,
            open: OPEN_ALL,
            tree: &BTreeMap::new(),
            inside: &HashMap::new(),
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    });
    harness.run();
    let description = |name: &str| {
        let row = harness.get_by_role_and_label(Role::TreeItem, name);
        row.accesskit_node().data().description().map(str::to_owned)
    };
    assert_eq!(
        description("Edits").as_deref(),
        Some("7 photos, /photos/Wedding/Edits")
    );
    assert_eq!(
        description("Selects").as_deref(),
        Some("/photos/Wedding/Selects")
    );
}

/// A subfolder opens a level of its own: its subfolders once listed, a quiet line
/// while they are read, and no chevron where it has none.
#[test]
fn a_subfolder_opens_a_level_of_its_own() {
    let listed = || {
        let Folder::Open(mut listing) = wedding() else {
            unreachable!()
        };
        listing.subfolders.push("Raw".to_owned());
        Folder::Open(listing)
    };
    let listed_inside = || {
        let inside = [("Edits", vec!["Picks".to_owned()]), ("Raw", Vec::new())];
        let wedding = Path::new("/photos/Wedding");
        HashMap::from(inside.map(|(folder, names)| (wedding.join(folder), Ok(names))))
    };
    let opened = || {
        let tree = [("Edits", true), ("Selects", true)]
            .map(|(folder, open)| (PathBuf::from("/photos/Wedding").join(folder), open));
        BTreeMap::from(tree)
    };
    let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
        let (folder, keys, tree, inside) = (listed(), keys(), opened(), listed_inside());
        let mut collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &HashMap::new(),
            recent: &[],
            open: OPEN_ALL,
            tree: &tree,
            inside: &inside,
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    });
    harness.run();
    let picks = harness.get_by_role_and_label(Role::TreeItem, "Picks");
    assert_eq!(picks.accesskit_node().data().level(), Some(2));
    let edits = harness.get_by_role_and_label(Role::TreeItem, "Edits");
    assert_eq!(edits.accesskit_node().data().is_expanded(), Some(true));
    // Selects is open but not listed yet; Raw was listed with none.
    harness.get_by_label("Reading…");
    let raw = harness.get_by_role_and_label(Role::TreeItem, "Raw");
    assert_eq!(raw.accesskit_node().data().is_expanded(), None);
    // → on a closed subfolder opens it, ← on an open one closes it.
    harness
        .get_by_role_and_label(Role::TreeItem, "Edits")
        .focus();
    harness.run();
    harness.key_press(egui::Key::ArrowLeft);
    harness.run();
    // Selects, open and not listed, asks for its subfolders each frame it is drawn.
    let selects = PathBuf::from("/photos/Wedding/Selects");
    let (asks, rest): (Vec<_>, Vec<_>) = harness
        .state()
        .iter()
        .cloned()
        .partition(|action| matches!(action, Action::Ask(_)));
    assert!(
        asks.iter().all(|ask| *ask == Action::Ask(selects.clone())),
        "{asks:?}"
    );
    assert!(!asks.is_empty());
    assert_eq!(
        rest,
        [Action::ToggleTree(PathBuf::from("/photos/Wedding/Edits"))]
    );
}

/// A folder left open asks for its subfolders while they are not listed, as after the
/// folder is opened again; its own open subfolder asks once it is listed itself.
#[test]
fn an_open_folder_not_listed_asks_and_its_open_subfolder_asks_after_it() {
    let edits = PathBuf::from("/photos/Wedding/Edits");
    let picks = edits.join("Picks");
    let tree = BTreeMap::from([(edits.clone(), true), (picks.clone(), true)]);
    let asked = |inside: HashMap<PathBuf, Result<Vec<String>, String>>| {
        let tree = tree.clone();
        let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
            let (folder, keys) = (wedding(), keys());
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &[],
                open: OPEN_ALL,
                tree: &tree,
                inside: &inside,
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        let mut asks: Vec<Action> = harness.state().clone();
        asks.dedup();
        asks
    };
    // Opened again, nothing is listed: Edits asks, and Picks waits for it.
    assert_eq!(asked(HashMap::new()), [Action::Ask(edits.clone())]);
    let listed = HashMap::from([(edits.clone(), Ok(vec!["Picks".to_owned()]))]);
    assert_eq!(asked(listed), [Action::Ask(picks)]);
}

/// A folder whose subfolders could not be listed keeps its chevron and offers to try
/// again, its reason in the tooltip.
#[test]
fn a_folder_that_could_not_be_listed_offers_to_try_again() {
    let edits = PathBuf::from("/photos/Wedding/Edits");
    let tree = BTreeMap::from([(edits.clone(), true)]);
    let inside = HashMap::from([(edits.clone(), Err("the share is down".to_owned()))]);
    let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
        let (folder, keys) = (wedding(), keys());
        let mut collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &HashMap::new(),
            recent: &[],
            open: OPEN_ALL,
            tree: &tree,
            inside: &inside,
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    });
    harness.run();
    let row = harness.get_by_role_and_label(Role::TreeItem, "Edits");
    assert_eq!(row.accesskit_node().data().is_expanded(), Some(true));
    harness
        .get_by_role_and_label(Role::Button, "Could not be read. Try Again")
        .click();
    harness.run();
    assert_eq!(*harness.state(), [Action::Retry(edits)]);
}

/// Hidden, the subfolders leave the tree, and the open folder says it is closed.
#[test]
fn the_open_folder_s_subfolders_hide() {
    let mut harness = collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, false);
    harness.run();
    let open = harness.get_by_role_and_label(Role::TreeItem, "Wedding");
    assert_eq!(open.accesskit_node().data().is_expanded(), Some(false));
    assert!(harness.query_by_label("Edits").is_none());
}

/// The folder opened is the tree's root, with nothing above it: no way up to its parent.
#[test]
fn nothing_is_above_the_root() {
    let mut harness = wedding_collections();
    harness.run();
    assert!(harness.query_by_label_contains("Up to").is_none());
    assert!(harness.query_by_label("photos").is_none());
    let rows: Vec<String> = harness
        .get_all_by_role(Role::TreeItem)
        .filter_map(|row| row.accesskit_node().label())
        .collect();
    assert_eq!(rows, ["Wedding", "Edits", "Selects"]);
}

/// Collections ends right after a short tree's last row and stops growing at two thirds
/// of the Tools panel's body, its header included, a longer tree scrolling under the
/// top line, which stays where it is; the top line has a tool's margins.
#[test]
fn collections_grows_with_its_tree_up_to_its_cap_and_keeps_its_top_line_as_it_scrolls() {
    let with = |subfolders: usize| {
        move || {
            let Folder::Open(mut listing) = listing(120, true) else {
                unreachable!()
            };
            listing.subfolders = (0..subfolders).map(|i| format!("Day {i}")).collect();
            Folder::Open(listing)
        }
    };
    // Collections, then a line after it, to find where it ends; the panel's height and
    // top, where Collections starts.
    let panel = std::rc::Rc::new(std::cell::Cell::new((0.0, 0.0)));
    let drawn = |subfolders: usize| {
        let folder = with(subfolders);
        let panel = std::rc::Rc::clone(&panel);
        sized(egui::vec2(320.0, 1200.0), move |ui, actions| {
            panel.set((ui.available_height(), ui.cursor().top()));
            let (folder, recent, keys) = (folder(), recent(), keys());
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &recent,
                open: OPEN_ALL,
                tree: &BTreeMap::new(),
                inside: &HashMap::new(),
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| {
                actions.extend(drawn(ui, &mut collections));
                ui.label("After Collections");
            });
        })
    };
    let mut short = drawn(2);
    short.run();
    let mut long = drawn(60);
    long.run();
    let end = |harness: &Harness<'_, Vec<Action>>| harness.get_by_label("After Collections").rect();
    let row = |harness: &Harness<'_, Vec<Action>>, name: &str| {
        harness.get_by_role_and_label(Role::TreeItem, name).rect()
    };
    // A short tree: its last row, then only the body's bottom margin and its hairline.
    let t = theme(&long.ctx);
    let under = end(&short).top() - row(&short, "Day 1").bottom();
    assert!(under < 2.0 * t.spacing.l, "{under}");
    // The top line's box, centred in its one-line row, starts where a tool's first
    // row starts, under its header and in from the panel's start.
    let mut tool = Harness::builder()
        .with_size(egui::vec2(320.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, first: &mut egui::Pos2| {
                PanelBody::new().show(ui, |ui| {
                    Section::new("Exposure", true)
                        .edits()
                        .show(ui, |ui| *first = ui.cursor().min);
                });
            },
            egui::Pos2::ZERO,
        );
    tool.run();
    let first = *tool.state();
    let line = t.sizes.panel_line;
    let top_line = long.get_by_label("What is open").rect();
    assert_eq!(top_line.left(), first.x);
    assert_eq!(top_line.center().y, first.y + line / 2.0);
    // A long tree: Collections, from its header to its hairline, two thirds of the
    // panel's body high, the line after it following by the item spacing.
    let (height, top) = panel.get();
    let (tall, two_thirds) = (end(&long).top() - top, height * 2.0 / 3.0);
    assert!(
        tall >= two_thirds - 0.5 && tall < two_thirds + t.spacing.l,
        "{tall} {two_thirds}"
    );
    // The groups scroll, the last row out of sight below Collections until then; the
    // top line does not.
    let root = row(&long, "Wedding");
    let before = end(&long).top();
    assert!(row(&long, "Day 59").top() > before);
    long.hover_at(root.center());
    long.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -4000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    long.run_steps(60);
    assert!(row(&long, "Day 59").bottom() < end(&long).top());
    assert!(row(&long, "Wedding").top() < root.top());
    assert_eq!(long.get_by_label("What is open").rect(), top_line);
    assert_eq!(end(&long).top(), before);
    // A row that takes the focus out of sight is scrolled back into it.
    assert!(row(&long, "Wedding").bottom() < top_line.bottom());
    long.get_by_role_and_label(Role::TreeItem, "Wedding")
        .focus();
    long.run_steps(60);
    let back = row(&long, "Wedding");
    assert!(back.top() >= top_line.bottom(), "{back:?}");
    assert!(back.bottom() <= end(&long).top(), "{back:?}");
}

/// With a subfolder chosen, the root stays at the tree's top and in the top line, with
/// its count and checked among the recents; the chosen folder is selected, with its own
/// count, and a click on the root or a sibling chooses that one.
#[test]
fn a_chosen_subfolder_leaves_the_root_at_the_top() {
    let portraits = Path::new("/photos/Portraits");
    let edits = portraits.join("Edits");
    let chosen = {
        let edits = edits.clone();
        move || {
            let Folder::Open(mut listing) = listing(7, true) else {
                unreachable!()
            };
            listing.name = "Edits".to_owned();
            listing.path = edits.clone();
            listing.subfolders = vec!["Picks".to_owned()];
            Folder::Open(listing)
        }
    };
    let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
        let (folder, keys, recent) = (chosen(), keys(), recent());
        let names = vec!["Edits".to_owned(), "Selects".to_owned()];
        let inside = HashMap::from([(portraits.to_owned(), Ok(names))]);
        let mut collections = Collections {
            folder: &folder,
            root: Some(portraits),
            counts: &HashMap::from([(portraits.to_owned(), 120)]),
            recent: &recent,
            open: OPEN_ALL,
            tree: &BTreeMap::new(),
            inside: &inside,
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    });
    harness.run();
    let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
    assert_eq!(
        what.accesskit_node().value().as_deref(),
        Some("Folder: Portraits")
    );
    assert_eq!(
        what.accesskit_node().data().description(),
        Some("120 photos")
    );
    let root = harness.get_by_role_and_label(Role::TreeItem, "Portraits");
    let node = root.accesskit_node();
    assert_eq!(node.data().level(), Some(0));
    assert_eq!(node.data().is_selected(), Some(false));
    assert_eq!(node.data().is_expanded(), Some(true));
    assert_eq!(
        node.data().description(),
        Some("120 photos, /photos/Portraits")
    );
    let active = harness.get_by_role_and_label(Role::TreeItem, "Edits");
    let node = active.accesskit_node();
    assert_eq!(node.data().level(), Some(1));
    assert_eq!(node.data().is_selected(), Some(true));
    assert_eq!(
        node.data().description(),
        Some("7 photos, /photos/Portraits/Edits")
    );
    // A sibling has no count, only its path.
    let sibling = harness.get_by_role_and_label(Role::TreeItem, "Selects");
    let said = sibling
        .accesskit_node()
        .data()
        .description()
        .map(str::to_owned);
    assert_eq!(said.as_deref(), Some("/photos/Portraits/Selects"));
    // The root among the recents is the one checked.
    harness
        .get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    harness.run();
    let toggled: Vec<_> = harness
        .get_all_by_label("Folder: Portraits")
        .filter_map(|node| node.accesskit_node().data().toggled())
        .collect();
    assert_eq!(toggled, [egui::accesskit::Toggled::True]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.state_mut().clear();
    harness
        .get_by_role_and_label(Role::TreeItem, "Portraits")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::TreeItem, "Selects")
        .click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [
            Action::Choose(portraits.to_owned()),
            Action::Choose(portraits.join("Selects")),
        ]
    );
    // ⋯'s Show in Finder shows the root, which the top line names.
    harness.state_mut().clear();
    harness
        .get_by_role_and_label(Role::Button, "Collections options")
        .click();
    harness.run();
    let show = translator(&harness.ctx).text(reveal::FILE_MANAGER.show_message());
    harness.get_by_role_and_label(Role::MenuItem, &show).click();
    harness.run();
    assert_eq!(*harness.state(), [Action::Reveal(portraits.to_owned())]);
}

/// The top line says what is open, and its list holds the recents: choosing one opens
/// it.
#[test]
fn the_top_line_says_what_is_open_and_lists_the_recents() {
    let mut harness = wedding_collections();
    harness.run();
    let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
    assert_eq!(
        what.accesskit_node().value().as_deref(),
        Some("Folder: Wedding")
    );
    assert_eq!(
        what.accesskit_node().data().description(),
        Some("120 photos")
    );
    what.click();
    harness.run();
    // A check item, which the open folder would have checked.
    harness.get_by_label("Folder: Portraits").click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [Action::Open(PathBuf::from("/photos/Portraits"))]
    );
}

/// The box's list opens the folder it was built for, though the recents change while
/// it is open.
#[test]
fn a_recent_chosen_after_the_list_changed_is_the_one_shown() {
    let moved = std::rc::Rc::new(std::cell::Cell::new(false));
    let during = moved.clone();
    let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
        let (folder, keys) = (wedding(), keys());
        // A folder opened elsewhere goes to the top while the list is open.
        let mut recent = recent();
        if during.get() {
            recent.insert(
                0,
                Recent {
                    kind: OpenKind::Folder,
                    path: Path::new("/photos/Newer"),
                    missing: None,
                },
            );
        }
        let mut collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &HashMap::new(),
            recent: &recent,
            open: OPEN_ALL,
            tree: &BTreeMap::new(),
            inside: &HashMap::new(),
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
    });
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    harness.run();
    moved.set(true);
    harness.run();
    harness.get_by_label("Folder: Portraits").click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [Action::Open(PathBuf::from("/photos/Portraits"))]
    );
}

/// The open folder is checked in the box's list.
#[test]
fn the_open_folder_is_checked_among_the_recents() {
    let open = || {
        let Folder::Open(mut listing) = listing(3, true) else {
            unreachable!()
        };
        listing.name = "Portraits".to_owned();
        listing.path = PathBuf::from("/photos/Portraits");
        Folder::Open(listing)
    };
    let mut harness = collections_drawn(egui::vec2(320.0, 700.0), open, recent, OPEN_ALL, true);
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    harness.run();
    // The list's item, by its label, never the tree's row, by its name.
    let toggled: Vec<_> = harness
        .get_all_by_label("Folder: Portraits")
        .filter_map(|node| node.accesskit_node().data().toggled())
        .collect();
    assert_eq!(toggled, [egui::accesskit::Toggled::True]);
}

/// The top line while a folder is read, and after one could not be.
#[test]
fn the_top_line_says_a_folder_is_read_or_that_none_is_open() {
    let reading = || Folder::Opening {
        path: PathBuf::from("/photos/Wedding"),
    };
    let failed = || Folder::Failed {
        path: PathBuf::from("/photos/Gone"),
        reason: Some("the folder is missing".to_owned()),
    };
    for (folder, says) in [
        (
            Box::new(reading) as Box<dyn Fn() -> Folder>,
            "Reading Wedding…",
        ),
        (Box::new(failed), "No folder open"),
    ] {
        let mut harness =
            collections_drawn(egui::vec2(320.0, 700.0), folder, Vec::new, OPEN_ALL, true);
        harness.run();
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(what.accesskit_node().value().as_deref(), Some(says));
    }
}

/// A recent whose opening failed this run can be tried again from its submenu.
#[test]
fn a_recent_that_failed_can_be_tried_again() {
    let mut harness = wedding_collections();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Folder: Gone, not found")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Try Again")
        .click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [Action::Open(PathBuf::from("/photos/Gone"))]
    );
}

/// A folder row's menu opens from the keyboard too: the menu key and Shift+F10.
#[test]
fn a_folder_row_s_menu_opens_from_the_keyboard() {
    for (modifiers, key) in [
        (egui::Modifiers::NONE, egui::Key::Menu),
        (egui::Modifiers::SHIFT, egui::Key::F10),
    ] {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::TreeItem, "Edits")
            .focus();
        harness.run();
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Open")
            .click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Choose(PathBuf::from("/photos/Wedding/Edits"))],
            "{key:?}"
        );
    }
}

/// The open folder's chevron, and →, show its subfolders; ← hides them.
#[test]
fn the_open_folder_s_chevron_and_arrows_show_and_hide_its_subfolders() {
    let toggle = Action::ToggleTree(PathBuf::from("/photos/Wedding"));
    let mut hidden = collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, false);
    hidden.run();
    hidden
        .get_by_role_and_label(Role::TreeItem, "Wedding")
        .focus();
    hidden.run();
    // ← on a closed row, and → on an open one, change nothing.
    hidden.key_press(egui::Key::ArrowLeft);
    hidden.run();
    assert!(hidden.state().is_empty());
    hidden.key_press(egui::Key::ArrowRight);
    hidden.run();
    assert_eq!(*hidden.state(), std::slice::from_ref(&toggle));
    // A click on the chevron, at the row's start.
    let mut shown = wedding_collections();
    shown.run();
    let row = shown.get_by_role_and_label(Role::TreeItem, "Wedding");
    let rect = row.rect();
    shown.event(egui::Event::PointerMoved(egui::pos2(
        rect.left() + 4.0,
        rect.center().y,
    )));
    shown.run();
    let at = egui::pos2(rect.left() + 4.0, rect.center().y);
    shown.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    shown.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    shown.run();
    assert_eq!(*shown.state(), [toggle]);
}

/// A missing recent is marked in the list, with why, Locate… and Remove from the List.
#[test]
fn a_missing_recent_offers_locate_and_remove() {
    for (item, action) in [
        ("Locate…", Action::Locate(PathBuf::from("/photos/Gone"))),
        (
            "Remove from the List",
            Action::Remove(PathBuf::from("/photos/Gone")),
        ),
    ] {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Folder: Gone, not found")
            .click();
        harness.run();
        let why = harness.get_by_label("This folder could not be opened. the folder is missing");
        assert!(why.accesskit_node().is_disabled());
        harness.get_by_role_and_label(Role::MenuItem, item).click();
        harness.run();
        assert_eq!(*harness.state(), [action], "{item}");
    }
}

/// The recents' list ends with Open Recent's Clear Menu, after a separator, which asks
/// for the recents to be cleared; with none it is there, disabled, as Open Recent's is.
#[test]
fn the_recents_end_with_clear_menu_disabled_with_none() {
    let mut harness = wedding_collections();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    harness.run();
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let (folder, recent, keys) = (wedding(), recent(), keys());
    let collections = Collections {
        folder: &folder,
        root: shown(&folder),
        counts: &HashMap::new(),
        recent: &recent,
        open: OPEN_ALL,
        tree: &BTreeMap::new(),
        inside: &HashMap::new(),
        keys: &keys,
        home: None,
        import: true,
        card: None,
    };
    let (entries, _) = recents_menu(&ctx, &collections);
    assert!(matches!(
        entries[entries.len() - 2..],
        [Entry::Separator, Entry::Item(_)]
    ));
    let clear = harness.get_by_role_and_label(Role::MenuItem, "Clear menu");
    assert!(!clear.accesskit_node().is_disabled());
    clear.click();
    harness.run();
    assert_eq!(*harness.state(), [Action::ClearRecents]);

    let mut none = collections_drawn(egui::vec2(320.0, 700.0), wedding, Vec::new, OPEN_ALL, true);
    none.run();
    none.get_by_role_and_label(Role::ComboBox, "What is open")
        .click();
    none.run();
    let clear = none.get_by_role_and_label(Role::MenuItem, "Clear menu");
    assert!(clear.accesskit_node().is_disabled());
}

/// ＋ holds the two ways to open with their keys, and New Library… to come, drawn
/// disabled.
#[test]
fn plus_opens_a_folder_or_a_photo_and_offers_what_comes_later_disabled() {
    let mut harness = wedding_collections();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "New or open")
        .click();
    harness.run();
    let later = harness.get_by_role_and_label(Role::MenuItem, "New Library…");
    assert!(later.accesskit_node().is_disabled());
    let folder = harness.get_by_role_and_label(Role::MenuItem, "Open Folder…");
    assert!(!folder.accesskit_node().is_disabled());
    harness.get_by_role_and_label(Role::MenuItem, "Open…");
    folder.click();
    harness.run();
    assert_eq!(*harness.state(), [Action::OpenFolder]);
    // Its Open… is File › Open…'s, with its key.
    harness
        .get_by_role_and_label(Role::Button, "New or open")
        .click();
    harness.run();
    let open = harness.get_by_role_and_label(Role::MenuItem, "Open…");
    let keys = open
        .accesskit_node()
        .data()
        .keyboard_shortcut()
        .map(str::to_owned);
    open.click();
    harness.run();
    assert_eq!(keys.as_deref(), Some("Ctrl+O"));
    assert_eq!(*harness.state(), [Action::OpenFolder, Action::OpenFiles]);
}

/// Decision 90: Import… after ＋, in the focus order too, at the Tools panel's 320
/// points; at 240, where the box would drop below 140 points, ＋'s first item instead,
/// with its key. Either runs the Import action.
#[test]
fn import_follows_plus_and_goes_into_it_where_the_box_would_be_too_narrow() {
    let mut harness = wedding_collections();
    harness.run();
    let plus = harness
        .get_by_role_and_label(Role::Button, "New or open")
        .rect();
    let import = harness.get_by_role_and_label(Role::Button, "Import…");
    assert!(import.rect().left() > plus.right());
    import.click();
    harness.run();
    assert_eq!(*harness.state(), [Action::Import]);

    let mut narrow = collections_drawn(egui::vec2(240.0, 700.0), wedding, recent, OPEN_ALL, true);
    narrow.run();
    assert!(
        narrow
            .query_by_role_and_label(Role::Button, "Import…")
            .is_none()
    );
    narrow
        .get_by_role_and_label(Role::Button, "New or open")
        .click();
    narrow.run();
    let item = narrow.get_by_role_and_label(Role::MenuItem, "Import…");
    let keys = item
        .accesskit_node()
        .data()
        .keyboard_shortcut()
        .map(str::to_owned);
    assert_eq!(keys.as_deref(), Some("Ctrl+I"));
    item.click();
    narrow.run();
    assert_eq!(*narrow.state(), [Action::Import]);
}

/// ⋯ shows the open folder in the platform's file manager.
#[test]
fn collections_s_options_show_the_open_folder_in_the_file_manager() {
    let mut harness = wedding_collections();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Collections options")
        .click();
    harness.run();
    let words = translator(&harness.ctx);
    let show = words.text(reveal::FILE_MANAGER.show_message());
    harness.get_by_role_and_label(Role::MenuItem, &show).click();
    harness.run();
    assert_eq!(
        *harness.state(),
        [Action::Reveal(PathBuf::from("/photos/Wedding"))]
    );
}

/// Photos opened alone, `active` the active one of `paths`.
fn alone_of(paths: &[&str], active: usize) -> Folder {
    let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let cell = |path: &PathBuf| apertrust_engine::session::library::Photo {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        size: 0,
        modified: None,
        edit: apertrust_engine::session::library::EditState::None,
        rating: Default::default(),
        fields: Default::default(),
    };
    let photos = paths.iter().map(cell).collect();
    Folder::Alone {
        paths,
        photos,
        active,
        thumbnails: Default::default(),
    }
}

/// A photo opened alone, as Open With opens one: the wireframe's IMG_2041.ARW.
fn alone() -> Folder {
    alone_of(&["/Users/me/Pictures/2026-10 Lisbon/IMG_2041.ARW"], 0)
}

/// Two photos opened alone together, from two folders, the second active.
fn two_alone() -> Folder {
    alone_of(
        &[
            "/Users/me/Pictures/2026-10 Lisbon/IMG_2041.ARW",
            "/Users/me/Pictures/Mountains/DSCF0001.RAF",
        ],
        1,
    )
}

/// Of photos opened alone together, Collections' top line names the active one, and
/// Open This Folder opens its folder.
#[test]
fn of_several_photos_alone_the_active_one_s_folder_opens() {
    let mut harness =
        collections_drawn(egui::vec2(320.0, 400.0), two_alone, recent, OPEN_ALL, true);
    harness.run();
    let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
    assert_eq!(
        what.accesskit_node().value().as_deref(),
        Some("DSCF0001.RAF")
    );
    harness
        .get_by_role_and_label(Role::Button, "Open This Folder")
        .click();
    harness.run();
    let mountains = PathBuf::from("/Users/me/Pictures/Mountains");
    assert_eq!(*harness.state(), [Action::Open(mountains)]);
}

/// Collections for a photo alone: its top line names the photo, and Folders holds Open
/// This Folder alone, which opens the photo's folder, as ⋯'s Open This Folder does; ⋯'s
/// Show in Finder shows the photo in it.
#[test]
fn a_photo_alone_offers_its_folder_as_open_this_folder() {
    let lisbon = PathBuf::from("/Users/me/Pictures/2026-10 Lisbon");
    let mut harness = collections_drawn(egui::vec2(320.0, 400.0), alone, recent, OPEN_ALL, true);
    harness.run();
    let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
    assert_eq!(
        what.accesskit_node().value().as_deref(),
        Some("IMG_2041.ARW")
    );
    assert!(harness.query_by_role(Role::Tree).is_none());
    assert!(harness.query_by_label_contains("Up to").is_none());
    let this = harness.get_by_role_and_label(Role::Button, "Open This Folder");
    let described = this
        .accesskit_node()
        .data()
        .description()
        .map(str::to_owned);
    assert_eq!(
        described.as_deref(),
        Some("/Users/me/Pictures/2026-10 Lisbon")
    );
    this.click();
    harness.run();
    assert_eq!(*harness.state(), [Action::Open(lisbon.clone())]);
    let words = translator(&harness.ctx);
    let show = words.text(reveal::FILE_MANAGER.show_message());
    for (item, action) in [
        ("Open This Folder", Action::Open(lisbon.clone())),
        (
            show.as_str(),
            Action::ShowInFolder(lisbon.join("IMG_2041.ARW")),
        ),
    ] {
        harness.state_mut().clear();
        harness
            .get_by_role_and_label(Role::Button, "Collections options")
            .click();
        harness.run();
        harness.get_by_role_and_label(Role::MenuItem, item).click();
        harness.run();
        assert_eq!(*harness.state(), [action], "{item}");
    }
}

/// A folder row's right-click holds Show in Folder and Open, which chooses it.
#[test]
fn a_folder_row_s_right_click_shows_it_in_its_folder_or_opens_it() {
    let show = translator(&egui::Context::default()).text(reveal::FILE_MANAGER.show_message());
    for (item, action) in [
        (
            show.as_str(),
            Action::ShowInFolder(PathBuf::from("/photos/Wedding/Selects")),
        ),
        (
            "Open",
            Action::Choose(PathBuf::from("/photos/Wedding/Selects")),
        ),
    ] {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::TreeItem, "Selects")
            .click_secondary();
        harness.run();
        harness.get_by_role_and_label(Role::MenuItem, item).click();
        harness.run();
        assert_eq!(*harness.state(), [action], "{item}");
    }
}

/// Folder mode shows Folders alone in Collections: Albums and Smart albums come with
/// the library. Collections' header and the Folders row each open or close their own.
#[test]
fn collections_holds_folders_alone_and_its_header_and_the_folders_row_toggle() {
    let mut harness = collections_drawn(
        egui::vec2(320.0, 700.0),
        || Folder::None,
        Vec::new,
        OPEN_ALL,
        true,
    );
    harness.run();
    for title in ["Albums", "Smart albums"] {
        assert!(harness.query_by_label(title).is_none(), "{title}");
    }
    // The top line says none is open; the tree shows nothing.
    let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
    assert_eq!(
        what.accesskit_node().value().as_deref(),
        Some("No folder open")
    );
    assert!(harness.query_by_role(Role::Tree).is_none());
    harness
        .get_by_role_and_label(Role::Button, "Collections")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Folders")
        .click();
    harness.run();
    assert_eq!(*harness.state(), [Action::Toggle, Action::ToggleFolders]);
}

/// With Folders closed, Collections keeps its top line and hides the tree.
#[test]
fn a_closed_folders_group_hides_the_tree_but_not_collections_s_top_line() {
    let open = Open {
        collections: true,
        folders: false,
    };
    let mut harness = collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, open, true);
    harness.run();
    harness.get_by_role_and_label(Role::ComboBox, "What is open");
    for hidden in ["Wedding", "Edits"] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }
}

/// A folder whose name is too long for the panel is cut in its middle, in the top line
/// and in the tree, where its count stays whole.
#[test]
fn a_long_name_is_cut_in_its_middle() {
    let long = || {
        let Folder::Open(mut listing) = listing(212, true) else {
            unreachable!()
        };
        listing.name = "2026-10 Lisbon, Sintra and the Atlantic coast, every day".to_owned();
        listing.path = PathBuf::from("/photos").join(&listing.name);
        Folder::Open(listing)
    };
    let mut harness = collections_drawn(egui::vec2(240.0, 400.0), long, Vec::new, OPEN_ALL, true);
    harness.run();
    let texts: Vec<String> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    let top = texts
        .iter()
        .find(|text| text.starts_with("Folder: "))
        .expect("the top line");
    assert!(top.contains('…') && top.ends_with('y'), "{top}");
    assert!(texts.iter().any(|text| text == "212"), "{texts:?}");
    let row = texts
        .iter()
        .find(|text| text.starts_with("2026-10") && text.ends_with("day"))
        .expect("the tree's row");
    assert!(row.contains('…'), "{row}");
}

/// The Viewer's empty state over a slot, with what it asked for.
fn card(what: Folder) -> Harness<'static, Vec<Action>> {
    card_sized(egui::vec2(320.0, 700.0), what)
}

fn card_sized(size: egui::Vec2, what: Folder) -> Harness<'static, Vec<Action>> {
    sized(size, move |ui, actions| {
        let slot = ui.ctx().content_rect();
        let surround = theme(ui.ctx()).colors.photo_surround;
        ui.painter().rect_filled(slot, 0.0, surround);
        let keys = Keys {
            folder: Some("Ctrl+Shift+O".to_owned()),
            files: Some("Ctrl+O".to_owned()),
            import: None,
        };
        actions.extend(empty_state(ui, slot, Empty::of(&what), &keys));
    })
}

/// With nothing open, one quiet line and no card: the ways in are File's, Collections',
/// the keys' and Open Recent's.
#[test]
fn with_nothing_open_one_line_says_so_with_no_card() {
    let mut harness = card(Folder::None);
    harness.run();
    harness.get_by_label("No folder open");
    assert!(harness.query_by_label("Open Folder…").is_none());
    assert!(harness.query_by_label("Open…").is_none());
    assert!(harness.state().is_empty());
}

/// A failed folder's card offers both ways to open, the keys its buttons' shortcuts.
#[test]
fn a_failed_folder_s_card_offers_both_ways_to_open() {
    let failed = Folder::Failed {
        path: PathBuf::from("/photos/gone"),
        reason: Some("the folder is missing".to_owned()),
    };
    let mut harness = card(failed);
    harness.run();
    let folder = harness.get_by_label("Open Folder…");
    // The keys are the button's shortcut, not part of its name.
    assert_eq!(
        folder.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+Shift+O")
    );
    folder.click();
    harness.run();
    harness.get_by_label("Open…").click();
    harness.run();
    assert_eq!(*harness.state(), [Action::OpenFolder, Action::OpenFiles]);
}

#[test]
fn a_folder_with_no_raws_a_failed_one_and_one_with_no_photo_chosen_each_say_so() {
    // With no raws, the line a folder with raws has: the Browser says there are none.
    let mut empty = card(listing(0, true));
    empty.run();
    empty.get_by_label("No photo selected");
    assert!(empty.query_by_label("No photos available").is_none());
    assert!(empty.query_by_label("Open Folder…").is_none());
    assert!(empty.query_by_label("Open…").is_none());

    let failed = Folder::Failed {
        path: PathBuf::from("/photos/gone"),
        reason: Some("the folder is missing".to_owned()),
    };
    let mut failed = card(failed);
    failed.run();
    failed.get_by_label("Could not open /photos/gone: the folder is missing");

    let cancelled = Folder::Failed {
        path: PathBuf::from("/photos/slow"),
        reason: None,
    };
    let mut cancelled = card(cancelled);
    cancelled.run();
    cancelled.get_by_label("Reading /photos/slow was cancelled");

    let mut chosen = card(wedding());
    chosen.run();
    // A line alone: nothing more to read, and no card drawn under it.
    chosen.get_by_label("No photo selected");
    assert!(chosen.query_by_label("Choose one in the Browser").is_none());
    let raised = theme(&chosen.ctx).colors.raised;
    let filled = |shape: &egui::epaint::ClippedShape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == raised);
    assert!(!chosen.output().shapes.iter().any(filled));
    // On the surround, so in the surround's text colour, which reads on every background.
    let colour = chosen
        .output()
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "No photo selected" => {
                text.galley.job.sections.first().map(|s| s.format.color)
            }
            _ => None,
        });
    let on_surround = theme(&chosen.ctx).colors.text_on_surround();
    assert_eq!(colour, Some(on_surround));
    // Nothing open, and a folder with no raws, are a line alone too, as quiet.
    let mut start = card(Folder::None);
    start.run();
    assert!(!start.output().shapes.iter().any(filled));
    assert!(!empty.output().shapes.iter().any(filled));
}

#[test]
fn the_browser_says_a_folder_has_no_raws_and_nothing_in_the_other_states() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    assert_eq!(
        Empty::of(&listing(0, true)).browser_says(&ctx).as_deref(),
        Some("No photos available")
    );
    for folder in [Folder::None, wedding(), listing(0, false)] {
        assert_eq!(Empty::of(&folder).browser_says(&ctx), None);
        assert_eq!(Empty::of(&folder).browser_hint(&ctx), None);
    }
    // The hint only where the folder's listing found subfolders.
    assert_eq!(Empty::of(&listing(0, true)).browser_hint(&ctx), None);
    let Folder::Open(mut parent) = listing(0, true) else {
        unreachable!()
    };
    parent.subfolders = vec!["Day 1".to_owned()];
    assert_eq!(
        Empty::of(&Folder::Open(parent))
            .browser_hint(&ctx)
            .as_deref(),
        Some("Choose a subfolder in Collections.")
    );
}

/// The Photos tab's Collections in the dark and light themes, and the Viewer with
/// nothing open, photographed as the app draws them.
#[test]
fn the_photos_tab_and_the_empty_state_are_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    // The wireframe's folder: a long trip, its days and its panoramas.
    let lisbon = || {
        let Folder::Open(mut listing) = listing(212, true) else {
            unreachable!()
        };
        listing.name = "2026-10 Lisbon".to_owned();
        listing.path = PathBuf::from("/Users/me/Pictures/2026-10 Lisbon");
        listing.subfolders = ["Day 1 Alfama", "Day 2 Sintra", "Panoramas"]
            .map(str::to_owned)
            .to_vec();
        Folder::Open(listing)
    };
    for (which, name) in [
        (Builtin::Dark, "photos-tab"),
        (Builtin::Light, "photos-tab-light"),
    ] {
        let mut tab = themed(
            Theme::builtin(which),
            egui::vec2(320.0, 360.0),
            move |ui, actions| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
                let (folder, recent, keys) = (lisbon(), recent(), keys());
                // Day 1 opened and listed, Panoramas listed with none, Day 2 not yet.
                let trip = Path::new("/Users/me/Pictures/2026-10 Lisbon");
                let day = trip.join("Day 1 Alfama");
                let parts = ["Evening", "Morning"].map(str::to_owned).to_vec();
                let inside = HashMap::from([
                    (day.clone(), Ok(parts)),
                    (trip.join("Panoramas"), Ok(Vec::new())),
                ]);
                let tree = BTreeMap::from([(day, true)]);
                let mut collections = Collections {
                    folder: &folder,
                    root: shown(&folder),
                    counts: &HashMap::new(),
                    recent: &recent,
                    open: OPEN_ALL,
                    tree: &tree,
                    inside: &inside,
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
            },
        );
        tab.run();
        tab.snapshot(name);
        results.extend(tab.take_snapshot_results());
    }
    // Day 1 chosen in the tree: the root stays at its top and in the top line.
    let mut chosen = themed(
        Theme::builtin(Builtin::Dark),
        egui::vec2(320.0, 360.0),
        move |ui, actions| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
            let trip = Path::new("/Users/me/Pictures/2026-10 Lisbon");
            let day = trip.join("Day 1 Alfama");
            let Folder::Open(mut listing) = listing(48, true) else {
                unreachable!()
            };
            listing.name = "Day 1 Alfama".to_owned();
            listing.path = day.clone();
            listing.subfolders = ["Evening", "Morning"].map(str::to_owned).to_vec();
            let (folder, recent, keys) = (Folder::Open(listing), recent(), keys());
            let days = ["Day 1 Alfama", "Day 2 Sintra", "Panoramas"];
            let inside = HashMap::from([
                (trip.to_owned(), Ok(days.map(str::to_owned).to_vec())),
                (trip.join("Panoramas"), Ok(Vec::new())),
            ]);
            let tree = BTreeMap::from([(day, true)]);
            let mut collections = Collections {
                folder: &folder,
                root: Some(trip),
                counts: &HashMap::from([(trip.to_owned(), 212)]),
                recent: &recent,
                open: OPEN_ALL,
                tree: &tree,
                inside: &inside,
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        },
    );
    chosen.run();
    chosen.snapshot("photos-tab-chosen");
    results.extend(chosen.take_snapshot_results());

    // A photo alone, as the wireframe's one-photo column draws it.
    let mut tab = themed(
        Theme::builtin(Builtin::Dark),
        egui::vec2(320.0, 360.0),
        move |ui, actions| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
            let (folder, recent, keys) = (alone(), recent(), keys());
            let mut collections = Collections {
                folder: &folder,
                root: None,
                counts: &HashMap::new(),
                recent: &recent,
                open: OPEN_ALL,
                tree: &BTreeMap::new(),
                inside: &HashMap::new(),
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        },
    );
    tab.run();
    tab.snapshot("photos-tab-alone");
    results.extend(tab.take_snapshot_results());

    let mut card = card_sized(egui::vec2(640.0, 360.0), Folder::None);
    card.run();
    card.snapshot("nothing-open");
    results.extend(card.take_snapshot_results());
}
