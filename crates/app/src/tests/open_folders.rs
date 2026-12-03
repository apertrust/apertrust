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

//! Folders opened: the Browser's cells, the tree, the recents and the photo shown.

use apertrust_ui::testing::harness;

use super::*;
use crate::testing::actions::registry;
use apertrust_engine::session::Rating;

/// The Browser's cells as the app builds them (`cell_thumb`), at 256 pixels, of the
/// folder its state holds, the textures brought in line with it each frame.
fn cells() -> Harness<'static, (folder::FolderState, thumbnails::Textures)> {
    harness()
        .with_size(egui::vec2(700.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, (folder, textures): &mut (folder::FolderState, thumbnails::Textures)| {
                textures.sync(ui.ctx(), folder);
                let (folder, textures) = (&*folder, &*textures);
                let count = folder.order().len();
                let thumb = |i: usize| cell_thumb(folder, textures, i, 256);
                Browser::new(count, None, thumb).show(ui);
            },
            (
                folder::FolderState::default(),
                thumbnails::Textures::default(),
            ),
        )
}

/// The folder `/photos` open, listing `names`.
fn folder_of(names: &[&str]) -> folder::FolderState {
    let mut folder = folder::FolderState::default();
    folder.opening(PathBuf::from("/photos"), 1);
    folder.apply(&folder_opened(1, Path::new("/photos")));
    folder.apply(&listed(1, names, true));
    folder
}

/// The thumbnail of the folder's `photo` at 256 pixels: a picture, or none.
fn came(photo: &str, picture: bool) -> Event {
    Event::Library(LibraryEvent::Thumbnail {
        open: 1,
        photo: photo.to_owned(),
        size: 256,
        image: picture.then(|| apertrust_engine::session::library::Thumbnail {
            width: 3,
            height: 2,
            pixels: vec![128; 24].into(),
        }),
    })
}

/// What the cell of the file `name` says to screen readers.
fn cell_says<T>(harness: &Harness<'_, T>, name: &str) -> String {
    let cell = harness.get_by_role_and_label(Role::ListItem, name);
    cell.accesskit_node().description().unwrap_or_default()
}

/// A photo whose thumbnail came with no picture shows No preview yet, one with a
/// picture shows it, for a folder's photos and photos opened alone alike.
#[test]
fn a_photo_answered_without_a_picture_shows_no_preview() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF", "b.ORF"]);
    folder.apply(&came("a.ORF", true));
    folder.apply(&came("b.ORF", false));
    harness.state_mut().0 = folder;
    harness.run();
    assert!(!cell_says(&harness, "a.ORF").contains("No preview yet"));
    assert!(cell_says(&harness, "b.ORF").starts_with("No preview yet"));

    // Photos opened alone, by path.
    let paths = [PathBuf::from("/a/c.ORF"), PathBuf::from("/b/d.ORF")];
    let mut alone = folder::FolderState::default();
    alone.alone(2, paths.to_vec());
    alone.apply(&Event::Library(LibraryEvent::PhotoThumbnail {
        open: 2,
        path: paths[1].clone(),
        size: 256,
        image: None,
    }));
    harness.state_mut().0 = alone;
    harness.run();
    assert!(!cell_says(&harness, "c.ORF").contains("No preview yet"));
    assert!(cell_says(&harness, "d.ORF").starts_with("No preview yet"));
}

/// Photos opened alone show each one's rating, reject and labels as the session reads
/// their sidecars, before any of them is active: each cell says so to screen readers as
/// its `PhotoRating` comes, in the open's number, and the cell of one not read yet
/// stays unrated.
#[test]
fn photos_opened_alone_show_their_ratings_before_they_are_active() {
    let mut harness = bench(OperatingSystem::Nix);
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    let raws = ["/trips/x.ARW", "/trips/y.ARW", "/trips/z.ARW"].map(absolute);
    harness.state().stand.person().answer = Some(Some(raws.to_vec()));
    harness.state_mut().shell.ask(Ask::Open);
    harness.run();
    assert_eq!(harness.state().mirror.folder.alone_paths(), raws);
    let sent = harness.state().record.sent();
    let alone = |command: &Command| {
        matches!(
            command,
            Command::Library(LibraryCommand::Open(Source::Photos(_)))
        )
    };
    let open = sent.iter().rposition(alone).expect("the photos told") as u64 + 1;
    let told = |path: &PathBuf, stars: u8, rejected: bool, labels: u8| {
        Event::Library(LibraryEvent::PhotoRating {
            open,
            path: path.clone(),
            rating: Rating {
                stars,
                rejected,
                labels,
            },
        })
    };
    harness.state().queue(told(&raws[1], 3, false, 0b1001));
    harness.state().queue(told(&raws[2], 2, true, 0));
    harness.run();
    assert_eq!(cell_says(&harness, "x.ARW"), "No stars");
    assert_eq!(
        cell_says(&harness, "y.ARW"),
        "3 stars. Colour labels: Red, Blue"
    );
    assert_eq!(cell_says(&harness, "z.ARW"), "Rejected");
}

/// A photo whose thumbnail has not come keeps the name's box: nothing says No preview
/// yet, nor does a thumbnail come at another size than the cell's.
#[test]
fn a_photo_not_answered_yet_keeps_the_name_box() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF", "b.ORF"]);
    folder.apply(&Event::Library(LibraryEvent::Thumbnail {
        open: 1,
        photo: "b.ORF".to_owned(),
        size: 128,
        image: None,
    }));
    harness.state_mut().0 = folder;
    harness.run();
    for name in ["a.ORF", "b.ORF"] {
        assert!(
            !cell_says(&harness, name).contains("No preview yet"),
            "{name}"
        );
    }
}

/// A picture that comes after No preview yet, as the live photo's render does once it
/// is opened, replaces it.
#[test]
fn a_picture_after_no_preview_replaces_it() {
    let mut harness = cells();
    let mut folder = folder_of(&["a.ORF"]);
    folder.apply(&came("a.ORF", false));
    harness.state_mut().0 = folder;
    harness.run();
    assert!(cell_says(&harness, "a.ORF").starts_with("No preview yet"));
    harness.state_mut().0.apply(&came("a.ORF", true));
    harness.run();
    assert!(!cell_says(&harness, "a.ORF").contains("No preview yet"));
}

/// The browser bar counts the photos selected, as the cells mark them, over the photos
/// the Browser shows: the folder's as its listing comes, then the photos opened alone.
#[test]
fn the_browser_bar_counts_the_selection_over_the_photos_shown() {
    use apertrust_engine::session::Selection;

    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    assert_eq!(browser_count(&m), (0, 0));
    let at = PathBuf::from("/photos/AT");
    open_folder(at.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &at));
    m.apply(listed(1, &["a.ARW", "b.ARW"], false));
    assert_eq!(browser_count(&m), (0, 2));
    m.apply(listed(1, &["c.ARW"], true));
    assert_eq!(browser_count(&m), (0, 3));
    // A photo opening is selected at once, before the session says so.
    open_listed(at.join("a.ARW"), &mut m, &mut sender(&mut sent));
    assert_eq!(browser_count(&m), (1, 3));
    m.apply(Event::Selection(Selection {
        photos: vec![at.join("a.ARW"), at.join("c.ARW")],
        active: Some(at.join("a.ARW")),
        previous: false,
        through: sent.len() as u64,
    }));
    assert_eq!(browser_count(&m), (2, 3));
    // Photos opened alone: just them, the first opening.
    let alone = ["/trips/x.ARW", "/trips/y.ARW"].map(PathBuf::from).to_vec();
    open_alone(alone, &mut any_zoom(), &mut m, &mut sender(&mut sent));
    assert_eq!(browser_count(&m), (1, 2));
}

/// A folder opened joins the recents at the top, once; Collections' rows say why one
/// cannot be opened, its failure this run before the check's finding it gone.
#[test]
fn a_folder_opened_joins_the_recents_and_a_missing_one_says_why() {
    let mut shell = opened_on("photos");
    let (a, b) = (PathBuf::from("/photos/a"), PathBuf::from("/photos/b"));
    for path in [&a, &b, &a] {
        shell.remember_folder(path.clone());
    }
    let shown = |shell: &Shell| -> Vec<(PathBuf, Option<String>)> {
        let rows = shell.recent_folders();
        rows.iter()
            .map(|r| (r.path.to_owned(), r.missing.map(|m| format!("{m:?}"))))
            .collect()
    };
    assert_eq!(shown(&shell), [(a.clone(), None), (b.clone(), None)]);
    shell.recents.mark(recents::OpenKind::Folder, &b, false);
    shell
        .collections
        .missing
        .insert(a.clone(), "refused".to_owned());
    shell.recents.mark(recents::OpenKind::Folder, &a, false);
    let failed = Some(format!("{:?}", collections::Missing::Failed("refused")));
    let gone = Some(format!("{:?}", collections::Missing::Gone));
    assert_eq!(shown(&shell), [(a.clone(), failed), (b, gone)]);
    // Opened again, it is neither.
    shell.remember_folder(a.clone());
    assert_eq!(shown(&shell)[0], (a, None));
}

/// The tree keeps what was opened for the run: the root starts open and the others
/// closed, and each toggle flips it.
#[test]
fn the_tree_keeps_what_was_opened_for_the_run() {
    let mut shell = opened_on("photos");
    let (open, sub) = (
        Path::new("/photos/Wedding"),
        Path::new("/photos/Wedding/Edits"),
    );
    assert!(!shell.toggle_tree(open, true));
    assert!(shell.toggle_tree(sub, false));
    assert!(shell.toggle_tree(open, true));
    assert_eq!(shell.collections.tree.get(sub), Some(&true));
}

/// Remove from the List takes a recent out, and Locate…'s answer points it elsewhere in
/// its place, no longer failed.
#[test]
fn a_missing_recent_is_removed_or_located() {
    let mut shell = opened_on("photos");
    let (a, b, c) = (
        PathBuf::from("/photos/a"),
        PathBuf::from("/photos/b"),
        PathBuf::from("/photos/c"),
    );
    for path in [&a, &b] {
        shell.remember_folder(path.clone());
    }
    shell
        .collections
        .missing
        .insert(b.clone(), "refused".to_owned());
    shell.forget_recent(&b);
    let paths = |shell: &Shell| -> Vec<PathBuf> {
        shell
            .recent_folders()
            .iter()
            .map(|r| r.path.to_owned())
            .collect()
    };
    assert_eq!(paths(&shell), std::slice::from_ref(&a));
    assert!(!shell.collections.missing.contains_key(&b));
    shell
        .collections
        .missing
        .insert(a.clone(), "refused".to_owned());
    shell.located(&a, c.clone());
    assert_eq!(paths(&shell), [c]);
    assert!(shell.collections.missing.is_empty());
}

/// Locate…'s answer, the platform's folder dialog's, points the missing recent to the
/// folder chosen, which opens.
#[test]
fn locate_s_answer_points_the_recent_elsewhere_and_opens_it() {
    let mut harness = bench(OperatingSystem::Nix);
    let (gone, found) = (
        PathBuf::from("/photos/Gone"),
        PathBuf::from("/photos/Found"),
    );
    harness.state_mut().shell.remember_folder(gone.clone());
    harness.state_mut().shell.ask(Ask::Locate(gone.clone()));
    harness.run();
    let asked = harness.state().stand.person().picks.last().cloned();
    assert_eq!(asked, Some(dialogs::Pick::Locate(gone.clone())));
    // It starts in the folder's parent, unchecked.
    assert_eq!(
        harness.state().stand.person().asked.last(),
        Some(&Some(PathBuf::from("/photos")))
    );
    harness.state().stand.person().answer = Some(Some(vec![found.clone()]));
    harness.run();
    // The photo open closes as the folder opens.
    assert_eq!(
        harness.state().commands(),
        vec![
            Command::Close,
            Command::Library(LibraryCommand::Open(Source::Folder(found.clone()))),
            fitted()
        ]
    );
    let recents: Vec<PathBuf> = harness
        .state()
        .shell
        .recent_folders()
        .iter()
        .map(|r| r.path.to_owned())
        .collect();
    assert_eq!(recents, [found]);
}

/// Collections' Folders starts open, unlike a tool's groups. A click on its row closes
/// it, hiding its rows, and it is kept closed as `collections.folders` in `edit.groups`; a
/// click on Collections' header closes Collections, kept as `collections` in
/// `edit.sections`.
#[test]
fn a_click_on_folders_closes_it_and_keeps_it_closed() {
    let shell = opened_on("photos");
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, shell: &mut Shell| {
                let keys = collections::Keys::default();
                let mut collections = collections::Collections {
                    folder: &folder::Folder::None,
                    root: None,
                    counts: &HashMap::new(),
                    recent: &[],
                    open: shell.collections_open(),
                    tree: &BTreeMap::new(),
                    inside: &std::collections::HashMap::new(),
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                // As the Tools panel draws it ([`utility_section`]).
                let (mirror, settings) = (crate::testing::mirror::mirror(), Settings::default());
                let (words, mut commands) = (translator(ui.ctx()), Vec::new());
                let mut cx = tool_panel::utility::Context {
                    mirror: Some(&mirror),
                    registry: Some(registry()),
                    settings: &settings,
                    words: &words,
                    commands: &mut commands,
                };
                let mut actions = Vec::new();
                PanelBody::new().show(ui, |ui| {
                    let head = tool_panel::header::Head {
                        open: collections.open.collections,
                        enabled: true,
                        ..tool_panel::header::Head::default()
                    };
                    let (layout, mut asked) = (
                        tool_panel::header::Head::default(),
                        tool_panel::utility::Asked::default(),
                    );
                    let tool: &mut dyn tool_panel::utility::PanelTool = &mut collections;
                    tool.draw(ui, &mut cx, head, layout, false, &mut asked);
                    actions.extend(crate::testing::collections(asked.requests));
                });
                for action in actions {
                    match action {
                        collections::Asked::Toggle => shell.toggle_collections(false),
                        collections::Asked::ToggleFolders => shell.toggle_collections(true),
                        other => panic!("{other:?}"),
                    }
                }
            },
            shell,
        );
    harness.run();
    assert!(harness.state().collections_open().folders);
    harness
        .get_by_role_and_label(Role::Button, "Folders")
        .click();
    harness.run();
    assert!(!harness.state().collections_open().folders);
    let ctx = egui::Context::default();
    let kept = harness.state().to_settings(&ctx).edit;
    let folders = kept
        .groups
        .get("collections")
        .and_then(|g| g.get("folders"));
    assert_eq!(folders, Some(&false));
    harness
        .get_by_role_and_label(Role::Button, "Collections")
        .click();
    harness.run();
    let kept = harness.state().to_settings(&ctx).edit;
    assert_eq!(kept.sections.get("collections"), Some(&false));
}
