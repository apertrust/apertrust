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

use apertrust_ui::Theme;
use apertrust_ui::testing::harness;
use egui_kittest::Harness;

use super::*;
use crate::testing::dropped::File;

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn raws(first: &str, others: &[&str]) -> Dropped {
    let (first, others) = (PathBuf::from(first), paths(others));
    Dropped::Raws { first, others }
}

/// The kinds the disk would answer, by name: a folder where the name has no dot.
fn by_name(path: &Path) -> Kind {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    match name.rsplit_once('.') {
        None => Kind::Folder,
        Some(_) => file_kind(path),
    }
}

#[test]
fn the_first_folder_or_every_raw_from_the_first_on_opens() {
    let opens = |names: &[&str]| opens(&paths(names), by_name);
    assert_eq!(
        opens(&["/a/Wedding", "/a/Portraits"]),
        Some(Dropped::Folder(PathBuf::from("/a/Wedding")))
    );
    // Raws from two folders: all of them, together, in the order dropped.
    assert_eq!(
        opens(&[
            "/a/IMG_2.CR3",
            "/b/DSC_1.NEF",
            "/a/IMG_1.cr3",
            "/a/notes.txt"
        ]),
        Some(raws("/a/IMG_2.CR3", &["/b/DSC_1.NEF", "/a/IMG_1.cr3"]))
    );
    // A raw before a folder opens, and a folder before a raw.
    assert_eq!(
        opens(&["/a/notes.txt", "/a/IMG_1.CR3", "/a/Wedding"]),
        Some(raws("/a/IMG_1.CR3", &[]))
    );
    assert_eq!(
        opens(&["/a/Wedding", "/a/IMG_1.CR3"]),
        Some(Dropped::Folder(PathBuf::from("/a/Wedding")))
    );
    assert_eq!(opens(&[]), None);
}

/// Hand-offs joined while the app started (decision 89): raws join raws, the first
/// active; raws after a folder replace it, never ignored for it, and a folder after
/// raws replaces them, as each would once the window had shown; what opens nothing
/// changes nothing.
#[test]
fn joined_hand_offs_open_as_they_would_one_after_another() {
    let absolute = |path: &str| std::path::absolute(path).expect("absolute");
    let joined = |each: &[&[&str]]| {
        let groups: Vec<Vec<PathBuf>> = each.iter().map(|names| paths(names)).collect();
        joined(&groups, by_name)
    };
    let raws = |first: &str, others: &[&str]| Dropped::Raws {
        first: absolute(first),
        others: others.iter().map(|other| absolute(other)).collect(),
    };
    let folder_then_raws = joined(&[&["/a/Wedding"], &["/a/IMG_1.CR3", "/b/DSC_2.NEF"]]);
    assert_eq!(
        folder_then_raws,
        Some(raws("/a/IMG_1.CR3", &["/b/DSC_2.NEF"]))
    );
    let raws_joined = joined(&[
        &["/a/IMG_1.CR3"],
        &["/a/IMG_2.CR3", "/a/IMG_1.CR3"],
        &["/a/notes.txt"],
    ]);
    assert_eq!(raws_joined, Some(raws("/a/IMG_1.CR3", &["/a/IMG_2.CR3"])));
    let raws_then_folder = joined(&[&["/a/IMG_1.CR3"], &["/a/Wedding"]]);
    let wedding = Dropped::Folder(absolute("/a/Wedding"));
    assert_eq!(raws_then_folder, Some(wedding));
    // One hand-off is a drop of its own: its first folder opens.
    let one = joined(&[&["/a/Wedding", "/a/IMG_1.CR3"]]);
    assert_eq!(one, Some(Dropped::Folder(absolute("/a/Wedding"))));
    let nothing = joined(&[&["/a/notes.txt"], &["/a/Home.aplibrary"]]);
    let path = absolute("/a/notes.txt");
    let why = Refusal::Unknown;
    assert_eq!(nothing, Some(Dropped::Refused { path, why }));
    assert_eq!(joined(&[]), None);
}

fn refused(path: &str, why: Refusal) -> Option<Dropped> {
    let path = PathBuf::from(path);
    Some(Dropped::Refused { path, why })
}

#[test]
fn nothing_that_opens_is_refused_naming_the_first() {
    let opens = |names: &[&str]| opens(&paths(names), by_name);
    assert_eq!(
        opens(&["/a/notes.txt", "/a/IMG_1.jpg"]),
        refused("/a/notes.txt", Refusal::Unknown)
    );
    // No file is a library (decision 101): one is refused as any file that is no raw.
    assert_eq!(
        opens(&["/a/Home.aplibrary", "/a/notes.txt"]),
        refused("/a/Home.aplibrary", Refusal::Unknown)
    );
}

#[test]
fn an_edit_opens_its_photo_as_the_raw_would() {
    let opens = |names: &[&str]| opens(&paths(names), by_name);
    assert_eq!(
        opens(&["/a/IMG_1.CR3.apxmp"]),
        Some(raws("/a/IMG_1.CR3", &[]))
    );
    // Edits and raws together, from two folders: each edit its photo, which is not
    // given twice.
    assert_eq!(
        opens(&[
            "/a/IMG_2.CR3.apxmp",
            "/a/IMG_1.CR3",
            "/a/IMG_2.CR3",
            "/b/DSC_1.NEF.apxmp",
            "/a/IMG_3.CR3.apxmp"
        ]),
        Some(raws(
            "/a/IMG_2.CR3",
            &["/a/IMG_1.CR3", "/b/DSC_1.NEF", "/a/IMG_3.CR3"]
        ))
    );
    assert_eq!(
        opens(&["/a/IMG_1.CR3", "/a/IMG_2.CR3", "/a/IMG_2.CR3.apxmp"]),
        Some(raws("/a/IMG_1.CR3", &["/a/IMG_2.CR3"]))
    );
    assert_eq!(
        opens(&["/a/notes.txt", "/a/IMG_1.CR3.apxmp", "/a/Wedding"]),
        Some(raws("/a/IMG_1.CR3", &[]))
    );
    // Only `.apxmp` in lower case is an edit, as the listing has it; nor is an edit of
    // a file that is no raw, nor of a folder.
    for name in [
        "/a/IMG_1.CR3.APXMP",
        "/a/notes.txt.apxmp",
        "/a/Wedding.apxmp",
    ] {
        assert_eq!(opens(&[name]), refused(name, Refusal::Unknown));
    }
}

#[test]
fn an_edit_whose_photo_is_not_beside_it_is_refused_naming_the_edit() {
    // IMG_1.CR3 is not there: the disk answers as for anything else that is not. Compared
    // as paths, since Windows joins the photo's name with a backslash.
    let gone = |path: &Path| {
        if path == Path::new("/a/IMG_1.CR3") {
            Kind::Other
        } else {
            by_name(path)
        }
    };
    let opens = |names: &[&str]| opens(&paths(names), gone);
    assert_eq!(
        opens(&["/a/IMG_1.CR3.apxmp"]),
        refused("/a/IMG_1.CR3.apxmp", Refusal::NoPhoto)
    );
    assert_eq!(
        opens(&["/a/notes.txt", "/a/IMG_1.CR3.apxmp", "/a/IMG_1.CR3"]),
        refused("/a/IMG_1.CR3.apxmp", Refusal::NoPhoto)
    );
    // Anything that opens still does; of the refusals that say more, the first. After
    // a raw, an edit whose photo is gone stands for nothing.
    assert_eq!(
        opens(&["/a/IMG_1.CR3.apxmp", "/a/IMG_2.CR3"]),
        Some(raws("/a/IMG_2.CR3", &[]))
    );
    assert_eq!(
        opens(&["/a/IMG_2.CR3", "/a/IMG_1.CR3.apxmp", "/a/IMG_3.CR3"]),
        Some(raws("/a/IMG_2.CR3", &["/a/IMG_3.CR3"]))
    );
    assert_eq!(
        opens(&["/a/Home.aplibrary", "/a/IMG_1.CR3.apxmp"]),
        refused("/a/IMG_1.CR3.apxmp", Refusal::NoPhoto)
    );
}

#[test]
fn open_s_answer_is_told_by_its_names_as_a_drop_of_it_would_be() {
    assert_eq!(
        chosen(&paths(&["/a/IMG_2.CR3", "/a/IMG_1.CR3"])),
        Some(raws("/a/IMG_2.CR3", &["/a/IMG_1.CR3"]))
    );
    // Typed into the dialog: files that are no raw, a library's name among them.
    assert_eq!(
        chosen(&paths(&["/a/Home.aplibrary"])),
        refused("/a/Home.aplibrary", Refusal::Unknown)
    );
    assert_eq!(
        chosen(&paths(&["/a/notes.txt"])),
        refused("/a/notes.txt", Refusal::Unknown)
    );
    assert_eq!(chosen(&[]), None);
}

/// Paths whose names are not UTF-8, as Linux's file systems allow (APFS refuses them,
/// so none is made on disk): a raw's extension still makes a raw, the path kept as it
/// is, and anything else is refused, the alert naming it as best it can.
#[test]
fn a_name_that_is_not_utf_8_is_told_by_its_extension() {
    let path = |before, after| PathBuf::from(apertrust_base::testing::not_text(before, after));
    let (raw, notes) = (path("/a/IMG_", ".CR3"), path("/a/", ".txt"));
    let first = raw.clone();
    let others = Vec::new();
    assert_eq!(chosen(&[raw]), Some(Dropped::Raws { first, others }));
    let why = Refusal::Unknown;
    assert_eq!(
        chosen(std::slice::from_ref(&notes)),
        Some(Dropped::Refused {
            path: notes.clone(),
            why
        })
    );
    assert_eq!(crate::file_name(&notes), "\u{fffd}.txt");
    // Not there: nothing to open.
    assert_eq!(kind(&path("/nowhere/", "")), Kind::Other);
}

#[test]
fn the_disk_says_what_a_path_is_and_a_folder_may_have_a_dot() {
    let folder = crate::testing::settings::Folder::new("drop-kinds");
    let dated = folder.0.join("Wedding 2026.10");
    std::fs::create_dir(&dated).expect("a folder");
    for name in ["IMG_1.CR3", "notes.txt", "Home.aplibrary"] {
        std::fs::write(folder.0.join(name), b"").expect("a file");
    }
    assert_eq!(kind(&dated), Kind::Folder);
    assert_eq!(kind(&folder.0.join("IMG_1.CR3")), Kind::Raw);
    assert_eq!(kind(&folder.0.join("notes.txt")), Kind::Other);
    assert_eq!(kind(&folder.0.join("Home.aplibrary")), Kind::Other);
    // Gone, or never there: nothing to open.
    assert_eq!(kind(&folder.0.join("IMG_2.CR3")), Kind::Other);
    // An edit beside its photo opens the photo; one whose photo is gone is refused.
    let edits = [
        folder.0.join("IMG_1.CR3.apxmp"),
        folder.0.join("IMG_2.CR3.apxmp"),
    ];
    for edit in &edits {
        std::fs::write(edit, b"").expect("an edit");
    }
    let first = folder.0.join("IMG_1.CR3");
    let others = Vec::new();
    assert_eq!(
        opens(&edits[..1], kind),
        Some(Dropped::Raws { first, others })
    );
    let (path, why) = (edits[1].clone(), Refusal::NoPhoto);
    assert_eq!(
        opens(&edits[1..], kind),
        Some(Dropped::Refused { path, why })
    );
    // A folder named like an edit opens as the folder it is, nothing named Album there.
    let album = folder.0.join("Album.apxmp");
    std::fs::create_dir(&album).expect("a folder");
    let dropped = opens(std::slice::from_ref(&album), kind);
    assert_eq!(dropped, Some(Dropped::Folder(album)));
    // Nor is one dropped after a raw taken for a photo beside it, nor a folder named
    // like a raw.
    let album = folder.0.join("Album.CR3.apxmp");
    std::fs::create_dir(&album).expect("a folder");
    let named = folder.0.join("Trip.CR3");
    std::fs::create_dir(&named).expect("a folder");
    let first = folder.0.join("IMG_1.CR3");
    let dropped = opens(&[first.clone(), album.clone(), named], kind);
    let others = Vec::new();
    assert_eq!(dropped, Some(Dropped::Raws { first, others }));
    // Even with a raw named as its photo beside it, which was not dropped.
    std::fs::write(folder.0.join("Album.CR3"), b"").expect("a raw");
    let first = folder.0.join("IMG_1.CR3");
    let dropped = opens(&[first.clone(), album], kind);
    let others = Vec::new();
    assert_eq!(dropped, Some(Dropped::Raws { first, others }));
}

/// The command line's paths open as a drop of them would, each resolved first: made
/// absolute, `.` and `..` resolved, to the folder they lead to and a photo in it; on
/// Windows only made absolute, which resolves them too. A photo that is a link keeps
/// its name and the folder where it lies.
#[test]
fn the_command_line_s_paths_are_resolved_and_open_as_a_drop_s() {
    let scratch = crate::testing::settings::Folder::new("given-paths");
    let days = scratch.0.join("Days");
    std::fs::create_dir(&days).expect("a folder");
    let raw = scratch.0.join("IMG_1.CR3");
    std::fs::write(&raw, b"").expect("a raw");
    let folder = if apertrust_base::fs::CANONICAL_IS_VERBATIM {
        scratch.0.clone()
    } else {
        std::fs::canonicalize(&scratch.0).expect("there")
    };
    for dots in [scratch.0.join("."), days.join("..")] {
        let opened = given_opens(std::slice::from_ref(&dots), kind);
        let given = Some(Dropped::Folder(folder.clone()));
        assert_eq!(opened, given, "{}", dots.display());
    }
    let edit = days.join("..").join("IMG_1.CR3.apxmp");
    std::fs::write(&edit, b"").expect("an edit");
    for given in [days.join("..").join("IMG_1.CR3"), edit] {
        let (first, others) = (folder.join("IMG_1.CR3"), Vec::new());
        let opened = given_opens(&[given], kind);
        assert_eq!(opened, Some(Dropped::Raws { first, others }));
    }
    if apertrust_base::testing::links_allowed() {
        let link = days.join("Best.CR3");
        apertrust_base::testing::symlink(&raw, &link).expect("a link");
        let (first, others) = (folder.join("Days").join("Best.CR3"), Vec::new());
        let opened = given_opens(&[link], kind);
        assert_eq!(opened, Some(Dropped::Raws { first, others }));
    }
    // A relative path, from the folder the app starts in.
    let relative = given_opens(&[PathBuf::from("nowhere.txt")], kind);
    let path = std::path::absolute("nowhere.txt").expect("absolute");
    let why = Refusal::Unknown;
    assert_eq!(relative, Some(Dropped::Refused { path, why }));
}

/// Of the command line's paths, those a drop leaves out that would open nothing on
/// their own, which stderr names: a photo not there, an edit without its photo, a file
/// that is no raw; never a raw or a folder that is there.
#[test]
fn what_opens_nothing_among_what_opens_is_named() {
    let gone = |path: &Path| {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name == "IMG_1.CR3" || name == "IMG_9.CR3" {
            Kind::Other
        } else {
            by_name(path)
        }
    };
    let given = paths(&[
        "/a/IMG_2.CR3",
        "/a/IMG_1.CR3.apxmp",
        "/b/IMG_9.CR3",
        "/a/notes.txt",
        "/a/Wedding",
        "/b/IMG_3.CR3",
    ]);
    assert_eq!(
        opens(&given, gone),
        Some(raws("/a/IMG_2.CR3", &["/b/IMG_3.CR3"]))
    );
    let named = |path: &str, why| (PathBuf::from(path), why);
    assert_eq!(
        left_out(&given, gone),
        [
            named("/a/IMG_1.CR3.apxmp", Refusal::NoPhoto),
            named("/b/IMG_9.CR3", Refusal::Unknown),
            named("/a/notes.txt", Refusal::Unknown),
        ]
    );
}

/// What stderr says of a path the command line gave that opens nothing: what the disk
/// said where nothing is there, else the refusal's reason.
#[test]
fn a_refusal_s_reason_on_stderr_names_the_path() {
    let edit = Path::new("/a/IMG_1.CR3.apxmp");
    let named = |path: &Path, said: &str| format!("{}: {said}", path.display());
    assert_eq!(
        refused_line(edit, Refusal::NoPhoto, None),
        named(edit, "its photo, IMG_1.CR3, is not in the same folder")
    );
    assert_eq!(
        refused_line(edit, Refusal::Unknown, None),
        named(edit, "only folders and raw photos open")
    );
    let gone = std::io::Error::from(std::io::ErrorKind::NotFound);
    let said = refused_line(edit, Refusal::Unknown, Some(&gone));
    assert_eq!(said, named(edit, &gone.to_string()));
}

/// A window in the default theme, the photo's surround over its left part and the
/// panel's colour in a strip at its right, with a folder dragged over it where
/// `hovered`, and the target drawn while something is.
fn window(hovered: bool) -> Harness<'static> {
    let mut harness = harness()
        .with_size(egui::vec2(360.0, 200.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            let ctx = ui.ctx().clone();
            let t = theme(&ctx);
            let all = ctx.content_rect();
            let side = egui::Rect::from_min_max(egui::pos2(all.max.x - 100.0, 0.0), all.max);
            let photo = egui::Rect::from_min_max(all.min, egui::pos2(side.min.x, all.max.y));
            ui.painter()
                .rect_filled(photo, 0.0, t.colors.photo_surround);
            ui.painter().rect_filled(side, 0.0, t.colors.panel);
            if hovering(&ctx, false) {
                show_target(&ctx, photo);
            }
        });
    if hovered {
        harness.input_mut().hovered_files.push(egui::HoveredFile {
            path: Some(PathBuf::from("/a/Wedding")),
            ..Default::default()
        });
    }
    // egui asks for frame after frame while something is dragged over the window.
    harness.run_steps(2);
    harness
}

#[test]
fn something_dragged_over_the_window_outlines_where_it_opens() {
    let mut harness = window(true);
    assert!(hovering(&harness.ctx, false));
    // A modal dialog up: no outline.
    assert!(!hovering(&harness.ctx, true));
    harness.snapshot("drop-target");
    assert!(!hovering(&window(false).ctx, false));
}

#[test]
fn a_drop_is_taken_unless_a_modal_dialog_is_up_and_opens_once_looked_at() {
    let folder = crate::testing::settings::Folder::new("drop-take");
    let raw = folder.0.join("IMG_1.CR3");
    std::fs::write(&raw, b"").expect("a raw");
    let mut harness = harness().build_ui_state(
        |ui, drops: &mut (Drops, bool)| drops.0.take(ui.ctx(), drops.1),
        (Drops::default(), true),
    );
    let drop = |harness: &mut Harness<'_, (Drops, bool)>, path: &Path| {
        let file: egui::DroppedFileHandle = std::sync::Arc::new(File(path.to_owned()));
        harness.input_mut().dropped_files.push(file);
        harness.step();
    };
    drop(&mut harness, &raw);
    assert!(!harness.state().0.looking());
    harness.state_mut().1 = false;
    drop(&mut harness, &raw);
    let drops = &mut harness.state_mut().0;
    drops.wait();
    let first = raw;
    assert_eq!(
        drops.looked(),
        Some(Dropped::Raws {
            first,
            others: Vec::new()
        })
    );
    assert_eq!(drops.looked(), None);
}
