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

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use apertrust_base::testing::{links_allowed, mode, set_mode, symlink};
use apertrust_export::Format;
use apertrust_export::png;
use apertrust_export::settings::OnConflict;
use apertrust_export::size::Request;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::Format as Pixels;
use apertrust_tools::testing::{self as tools, Sample};

use super::*;
use crate::gpu::GpuContext;
use crate::session::open::{self, Metadata, Mosaic};
use crate::session::{
    Command, ControlValue, Session, SessionError, TEST_WAIT, TestCommand, ViewOptions,
};
use crate::testing::gpu;
use crate::testing::{Card, Hold, path_in};

const TOOLS: &[&dyn ProcessingTool] = &[&Sample];

/// A folder of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("apertrust-preview-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// The names in `folder`, sorted.
fn listed(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn settings(path: &str, on_conflict: OnConflict) -> ExportSettings {
    ExportSettings {
        path: path.to_owned(),
        on_conflict,
        format: Format::Png(png::Options::default()),
        size: Request::default(),
    }
}

fn photos(folder: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| folder.join(name)).collect()
}

/// A job's run that nobody hears, for `photos` and `settings`.
fn run(photos: Vec<PathBuf>, settings: ExportSettings, active: Option<Active>) -> Run {
    Run {
        operations: OPERATIONS,
        tools: TOOLS.to_vec(),
        limits: Limits::NONE,
        photos,
        settings,
        places: Places::default(),
        now: names::now(),
        build: "0.4.0+12~g1a2b3c4".to_owned(),
        active,
        through: 1,
        outbox: Outbox::unheard(),
        ask: ask(),
        hold: None,
    }
}

fn preview(run: &Run) -> ExportPreview {
    run.preview(|| false).expect("not cancelled")
}

/// The files of a preview's names, relative to `folder`.
fn files(preview: &ExportPreview, folder: &Path) -> Vec<String> {
    let relative = |fate: &Fate| match fate {
        Fate::File { file, .. } => file
            .strip_prefix(folder)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/"),
        Fate::NoName => "(no name)".to_owned(),
    };
    preview.names.iter().map(|n| relative(&n.fate)).collect()
}

fn pattern_of(path: &str) -> PatternError {
    let settings = settings(path, OnConflict::CreateUniqueFilename);
    match preview(&run(Vec::new(), settings, None)).problem {
        Some(PathProblem::Pattern(error)) => error,
        other => panic!("no pattern error: {other:?}"),
    }
}

/// The open photo `photo` as the session holds it: the tools crate's synthetic one.
fn active(photo: &Path, unsaved: bool) -> Active {
    Active {
        sidecar: sidecar::path_for(photo),
        edit: Edit::default(),
        image: tools::image(),
        sensor: ImageDesc::new(96, 72, Pixels::Mosaic16),
        shot: Shot {
            maker: "Maker".to_owned(),
            model: "Model".to_owned(),
            iso: Some(400.0),
            exposure_bias: None,
            ..Shot::default()
        },
        copy: CopyFields::default(),
        unsaved,
    }
}

#[test]
fn a_photo_is_named_by_the_path_and_the_formats_extension() {
    let out = scratch("one");
    let path = path_in(&out, "$(FILE.NAME)");
    let settings = settings(&path, OnConflict::CreateUniqueFilename);
    let run = run(photos(&out, &["IMG_2041.ARW"]), settings, None);
    let preview = preview(&run);
    assert_eq!(preview.problem, None);
    assert!(!preview.sequence_added);
    assert_eq!(files(&preview, &out), ["IMG_2041.png"]);
    let name = &preview.names[0];
    assert_eq!(name.source, out.join("IMG_2041.ARW"));
    assert!(name.exact);
    assert_eq!(
        name.fate,
        Fate::File {
            file: out.join("IMG_2041.png"),
            exists: false,
            action: Action::Write
        }
    );
    assert_eq!(preview.counts(), Counts::default());
}

#[test]
fn several_photos_and_no_variable_add_the_sequence_and_say_so() {
    let out = scratch("sequence");
    let raws = photos(&out, &["a.ARW", "b.ARW", "c.ARW"]);
    let path = path_in(&out, "final");
    let several = run(raws.clone(), settings(&path, OnConflict::Skip), None);
    let said = preview(&several);
    assert!(said.sequence_added);
    assert_eq!(
        files(&said, &out),
        ["final_0001.png", "final_0002.png", "final_0003.png"]
    );
    // One photo needs no number.
    let single = run(raws[..1].to_vec(), settings(&path, OnConflict::Skip), None);
    let alone = preview(&single);
    assert!(!alone.sequence_added);
    assert_eq!(files(&alone, &out), ["final.png"]);
    // A variable in the path is the person's own way to tell the names apart, and
    // `$(SEQUENCE)` is one: nothing is added to it.
    let path = path_in(&out, "$(SEQUENCE)_$(FILE.NAME)");
    let own = run(raws, settings(&path, OnConflict::Skip), None);
    let given = preview(&own);
    assert!(!given.sequence_added);
    assert_eq!(
        files(&given, &out),
        ["0001_a.png", "0002_b.png", "0003_c.png"]
    );
}

#[test]
fn the_files_already_there_and_what_each_on_conflict_does_with_them() {
    let out = scratch("conflict");
    // a and c are exported before; c's twice.
    for name in ["a.png", "c.png", "c_01.png"] {
        fs::write(out.join(name), b"there").unwrap();
    }
    let raws = photos(&out, &["a.ARW", "b.ARW", "c.ARW"]);
    let path = path_in(&out, "$(FILE.NAME)");
    let on = |on_conflict| preview(&run(raws.clone(), settings(&path, on_conflict), None));
    let counts = |exist, numbered, overwritten, skipped| Counts {
        exist,
        numbered,
        overwritten,
        skipped,
        unnamed: 0,
        guessed: 0,
    };

    let unique = on(OnConflict::CreateUniqueFilename);
    assert_eq!(files(&unique, &out), ["a_01.png", "b.png", "c_02.png"]);
    let fates: Vec<_> = unique
        .names
        .iter()
        .map(|n| match n.fate {
            Fate::File { exists, action, .. } => (exists, action),
            Fate::NoName => panic!("named"),
        })
        .collect();
    assert_eq!(
        fates,
        [
            (true, Action::Number),
            (false, Action::Write),
            (true, Action::Number)
        ]
    );
    assert_eq!(unique.counts(), counts(2, 2, 0, 0));

    let overwrite = on(OnConflict::Overwrite);
    assert_eq!(files(&overwrite, &out), ["a.png", "b.png", "c.png"]);
    assert_eq!(overwrite.counts(), counts(2, 0, 2, 0));

    let skip = on(OnConflict::Skip);
    assert_eq!(skip.counts(), counts(2, 0, 0, 2));
    let Fate::File { action, .. } = skip.names[0].fate else {
        panic!("named")
    };
    assert_eq!(action, Action::Skip(Why::Exists));

    // The raws have no edit, so they have never changed: the files are kept.
    let changed = on(OnConflict::OverwriteIfChanged);
    assert_eq!(changed.counts(), counts(2, 0, 0, 2));
    let Fate::File { action, .. } = changed.names[2].fate else {
        panic!("named")
    };
    assert_eq!(action, Action::Skip(Why::NotChanged));

    // Nothing was written or made.
    assert_eq!(listed(&out), ["a.png", "c.png", "c_01.png"]);
}

#[test]
fn two_photos_with_one_name_take_it_in_turn() {
    let out = scratch("twins");
    let raws = vec![
        out.join("card1").join("IMG_0001.ARW"),
        out.join("card2").join("IMG_0001.ARW"),
    ];
    let path = path_in(&out, "all/$(FILE.NAME)");
    let on = |on_conflict| preview(&run(raws.clone(), settings(&path, on_conflict), None));
    assert_eq!(
        files(&on(OnConflict::CreateUniqueFilename), &out),
        ["all/IMG_0001.png", "all/IMG_0001_01.png"]
    );
    let skip = on(OnConflict::Skip);
    assert_eq!((skip.counts().exist, skip.counts().skipped), (1, 1));
    assert_eq!(on(OnConflict::Overwrite).counts().overwritten, 1);
    // The first of the two is not on disk: it is the export that takes the name.
    assert!(!out.join("all").exists());
}

#[test]
fn two_photos_differing_only_in_case_are_one_name_where_the_system_folds_case() {
    let out = scratch("case");
    let raws = photos(&out, &["img.ARW", "IMG.ARW"]);
    let path = path_in(&out, "all/$(FILE.NAME)");
    let preview = preview(&run(
        raws,
        settings(&path, OnConflict::CreateUniqueFilename),
        None,
    ));
    let expected = if apertrust_base::fs::CASE_INSENSITIVE {
        ["all/img.png", "all/IMG_01.png"]
    } else {
        ["all/img.png", "all/IMG.png"]
    };
    assert_eq!(files(&preview, &out), expected);
}

#[test]
fn a_folder_that_cannot_be_made_or_written_is_told_and_not_made() {
    let out = scratch("folders");
    let raws = photos(&out, &["a.ARW"]);
    let on = |path: &str| preview(&run(raws.clone(), settings(path, OnConflict::Skip), None));
    // Missing: made by the export, from the nearest folder there.
    let missing = on(&path_in(&out, "not/yet/$(FILE.NAME)"));
    assert_eq!(
        missing.folders,
        [FolderCheck {
            folder: out.join("not/yet"),
            preflight: Preflight::Creates { from: out.clone() }
        }]
    );
    // A file in the way.
    fs::write(out.join("file"), b"x").unwrap();
    let blocked = on(&path_in(&out, "file/$(FILE.NAME)"));
    assert_eq!(
        blocked.folders[0].preflight,
        Preflight::Blocked {
            at: out.join("file"),
            why: Blocked::NotAFolder
        }
    );
    // A disk that is not connected.
    let gone = on("/run/media/apertrust/NO-DISK-HERE/out/$(FILE.NAME)");
    assert!(matches!(
        gone.folders[0].preflight,
        Preflight::Blocked {
            why: Blocked::NotConnected,
            ..
        }
    ));
    assert_eq!(listed(&out), ["file"]);
}

/// A folder in a camera card's `DCIM`, one the export would make included, is `Blocked::Card`
/// once it has answered, the card's name in it (decision 85); one off the card, or on it
/// outside `DCIM`, is as before.
#[test]
fn a_folder_in_a_camera_cards_dcim_is_told_and_not_made() {
    let card = Card::new("card", "EOS_DIGITAL");
    let elsewhere = scratch("card-elsewhere");
    let on_card = card.photos.join("a.ARW");
    let off_card = elsewhere.join("b.ARW");
    // The default settings' way: beside each photo, a folder the export would make.
    let path = "$(FILE.FOLDER)/apertrust_exported/$(FILE.NAME)";
    let both = vec![on_card.clone(), off_card.clone()];
    let preview = preview(&run(both, settings(path, OnConflict::Skip), None));
    let made = card.photos.join("apertrust_exported");
    assert_eq!(
        preview.folders,
        [
            FolderCheck {
                folder: made.clone(),
                preflight: Preflight::Blocked {
                    at: made.clone(),
                    why: Blocked::Card {
                        name: "EOS_DIGITAL".to_owned()
                    }
                }
            },
            FolderCheck {
                folder: elsewhere.join("apertrust_exported"),
                preflight: Preflight::Creates {
                    from: elsewhere.clone()
                }
            },
        ]
    );
    // A folder of the `DCIM` that is there is refused the same way; the card's top, which
    // is there too, is the person's.
    let raws = vec![off_card.clone()];
    let to = path_in(&card.photos, "$(FILE.NAME)");
    let preview = self::preview(&run(raws.clone(), settings(&to, OnConflict::Skip), None));
    let at = card.photos.clone();
    let why = Blocked::Card {
        name: "EOS_DIGITAL".to_owned(),
    };
    assert_eq!(preview.folders[0].preflight, Preflight::Blocked { at, why });
    let to = path_in(&card.mount, "$(FILE.NAME)");
    let preview = self::preview(&run(raws, settings(&to, OnConflict::Skip), None));
    assert_eq!(preview.folders[0].preflight, Preflight::Ready);
    assert!(!made.exists());
    assert_eq!(listed(&card.photos), Vec::<String>::new());
    let _ = fs::remove_dir_all(&elsewhere);
}

#[test]
fn a_folder_nobody_may_write_is_told() {
    let out = scratch("locked");
    let locked = out.join("locked");
    fs::create_dir(&locked).unwrap();
    // The bits are what is read, so root's tests too; Windows keeps none.
    set_mode(&locked, 0o555);
    if mode(&locked).is_none() {
        return;
    }
    let path = path_in(&locked, "new/$(FILE.NAME)");
    let raws = photos(&out, &["a.ARW"]);
    let told = preview(&run(raws, settings(&path, OnConflict::Skip), None));
    let made = locked.join("new").exists();
    set_mode(&locked, 0o755);
    assert_eq!(
        told.folders[0].preflight,
        Preflight::Blocked {
            at: locked.clone(),
            why: Blocked::ReadOnly
        }
    );
    assert!(!made);
}

#[test]
fn each_folder_is_checked_once_in_the_order_they_come() {
    let out = scratch("many");
    let path = "$(FILE.FOLDER)/out/$(FILE.NAME)";
    let raws = vec![
        out.join("x").join("a.ARW"),
        out.join("y").join("b.ARW"),
        out.join("x").join("c.ARW"),
    ];
    let folders = preview(&run(raws, settings(path, OnConflict::Skip), None)).folders;
    let seen: Vec<_> = folders.iter().map(|f| f.folder.as_path()).collect();
    assert_eq!(seen, [out.join("x").join("out"), out.join("y").join("out")]);
}

/// A folder that does not answer, as on a share that hangs, is told so within the bound
/// it is asked in, once for its photos, while its ask still hangs; nothing is looked up in
/// it, so its photos' names are the path's own, guesses, a file already there not counted.
#[test]
fn a_folder_that_does_not_answer_is_told_within_the_bound() {
    // The ask's wait, and how long the folder hangs: an ask with no bound takes all of it.
    // The preview also reads the system's mounts, within 2 s of their own.
    const WAIT: Duration = Duration::from_millis(50);
    const HANG: Duration = Duration::from_secs(10);
    let out = scratch("hung");
    fs::write(out.join("a.png"), b"there").unwrap();
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let path = path_in(&out, "$(FILE.NAME)");
    let mut run = run(
        raws,
        settings(&path, OnConflict::CreateUniqueFilename),
        None,
    );
    // The folder hangs, on no mount known to be local.
    run.ask = Arc::new(move |folder, _| {
        let asked = folder.to_owned();
        apertrust_library::testing::ask_folder_waiting(folder, None, WAIT, move || {
            std::thread::sleep(HANG);
            disk::preflight(&asked)
        })
    });

    let started = Instant::now();
    let told = preview(&run);
    let took = started.elapsed();
    assert!(took < HANG / 2, "told in {took:?}");
    assert_eq!(
        told.folders,
        [FolderCheck {
            folder: out.clone(),
            preflight: Preflight::Blocked {
                at: out.clone(),
                why: Blocked::NotAnswering
            }
        }]
    );
    assert_eq!(files(&told, &out), ["a.png", "b.png"]);
    assert!(told.names.iter().all(|name| !name.exact));
    assert_eq!(told.counts().guessed, 2);
    assert_eq!(listed(&out), ["a.png"]);
}

#[test]
fn a_path_that_stops_the_export_is_told_with_its_place_and_the_nearest_name() {
    // D8: an unknown variable, with the nearest name and its place in the text.
    let text = "out/$(FILE_NAM)";
    let PatternError::Unknown {
        name,
        at,
        suggestion,
    } = pattern_of(text)
    else {
        panic!("not an unknown variable");
    };
    assert_eq!((name.as_str(), suggestion), ("FILE_NAM", Some("FILE.NAME")));
    assert_eq!(&text[at], "FILE_NAM");

    // A leading `~` is the home folder to the export, but the place is in the text
    // the person typed.
    let typed = "~/out/$(FILE_NAM)";
    let mut tilde = run(Vec::new(), settings(typed, OnConflict::Skip), None);
    tilde.places.home = Some(PathBuf::from("/home/ana"));
    let Some(PathProblem::Pattern(PatternError::Unknown { at, .. })) = preview(&tilde).problem
    else {
        panic!("no unknown variable");
    };
    assert_eq!(&typed[at], "FILE_NAM");

    // Not closed.
    assert!(matches!(
        pattern_of("out/$(FILE.NAME"),
        PatternError::Unclosed { expected: ')', .. }
    ));
    // A character that is no operation.
    assert!(matches!(
        pattern_of("out/$(FILE.NAME=)"),
        PatternError::NoOperation { found: '=', .. }
    ));
    // Nested too deep.
    let depth = apertrust_export::variables::MAX_DEPTH + 6;
    let deep = format!("{}x{}", "$(FILE.NAME-".repeat(depth), ")".repeat(depth));
    assert!(matches!(pattern_of(&deep), PatternError::TooDeep { .. }));

    // An empty path, and no names with any of them.
    let raws = photos(Path::new("."), &["a.ARW"]);
    let empty = preview(&run(raws.clone(), settings("", OnConflict::Skip), None));
    assert_eq!(empty.problem, Some(PathProblem::Empty));
    let bad = run(raws, settings("out/$(FILE_NAM)", OnConflict::Skip), None);
    assert!(preview(&bad).names.is_empty());
}

#[test]
fn a_path_that_names_no_file_fails_for_that_photo_alone() {
    let out = scratch("noname");
    // A title these photos lack leaves the path empty for every photo.
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let bare = preview(&run(
        raws.clone(),
        settings("$(Xmp.dc.title)", OnConflict::Skip),
        None,
    ));
    assert_eq!(files(&bare, &out), ["(no name)", "(no name)"]);
    assert_eq!(bare.counts().unnamed, 2);
    assert!(bare.folders.is_empty());
    // Ending in a folder, the file name follows it, as darktable's does.
    let path = path_in(&out, "$(Xmp.dc.title)");
    let folder = preview(&run(raws, settings(&path, OnConflict::Skip), None));
    assert_eq!(files(&folder, &out), ["a.png", "b.png"]);
    assert_eq!(listed(&out), Vec::<String>::new());
}

#[test]
fn the_variables_with_no_value_here_are_listed_once() {
    let out = scratch("nothere");
    let path = path_in(&out, "$(STARS)_$(OPENCL.ACTIVATED)_$(STARS)_$(FILE.NAME)");
    let raws = photos(&out, &["a.ARW"]);
    let preview = preview(&run(raws, settings(&path, OnConflict::Skip), None));
    let names: Vec<_> = preview.not_here.iter().map(|u| u.name).collect();
    assert_eq!(names, ["STARS", "OPENCL.ACTIVATED"]);
    // They expand to nothing, and the export goes on.
    assert_eq!(files(&preview, &out), ["___a.png"]);
}

/// With no Pictures folder from the platform, `$(FOLDER.PICTURES)` is the home's
/// `Pictures`, as darktable's `_init_expansion` takes it and Import's patterns do.
#[test]
fn the_pictures_folder_falls_back_to_the_home_s() {
    let home = scratch("pictures");
    let path = "$(FOLDER.PICTURES)/Exports/$(FILE.NAME)";
    let mut run = run(
        photos(&home, &["a.ARW"]),
        settings(path, OnConflict::Skip),
        None,
    );
    run.places = Places {
        home: Some(home.clone()),
        pictures: None,
        ..Places::default()
    };
    assert_eq!(files(&preview(&run), &home), ["Pictures/Exports/a.png"]);
}

/// A title names each photo's file, exactly: the open photo's as the session holds it,
/// whatever its sidecar says; another's from its `.apxmp`, or with none from
/// darktable's `.xmp`; and nothing said of it under the path.
#[test]
fn a_title_is_read_from_the_session_the_sidecar_or_darktable_s_xmp() {
    use apertrust_library::fields::{FieldValue, Fields};
    let out = scratch("titles");
    let raws = photos(&out, &["open.ARW", "saved.ARW", "dt.ARW", "none.ARW"]);
    crate::testing::sidecar_title(&raws[0], "On disk", 1);
    crate::testing::sidecar_title(&raws[1], "Harbour", 1);
    crate::testing::darktable_title(&raws[2], "Lighthouse");
    let mut open = active(&raws[0], false);
    let title = FieldValue::LangAlt(vec![("x-default".to_owned(), "Market".to_owned())]);
    open.copy.fields = Fields {
        values: vec![("dc:title".to_owned(), title)],
        name: String::new(),
        copies: 1,
    };
    let path = path_in(&out, "$(Xmp.dc.title)_$(FILE.NAME)");
    let run = run(raws, settings(&path, OnConflict::Skip), Some(open));
    let preview = preview(&run);
    assert!(preview.not_here.is_empty(), "{:?}", preview.not_here);
    assert_eq!(
        files(&preview, &out),
        [
            "Market_open.png",
            "Harbour_saved.png",
            "Lighthouse_dt.png",
            "_none.png"
        ]
    );
    assert!(preview.names.iter().all(|name| name.exact));
}

#[test]
fn a_name_that_needs_the_decode_is_exact_only_for_the_open_photo() {
    let out = scratch("exact");
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let path = path_in(&out, "$(EXIF.MODEL)_$(FILE.NAME)");
    let open = active(&raws[0], false);
    let model = run(raws.clone(), settings(&path, OnConflict::Skip), Some(open));
    let preview_of_model = preview(&model);
    assert_eq!(files(&preview_of_model, &out), ["Model_a.png", "_b.png"]);
    let exact: Vec<_> = preview_of_model.names.iter().map(|n| n.exact).collect();
    assert_eq!(exact, [true, false]);
    // A path that asks nothing of the decode is exact for all.
    let path = path_in(&out, "$(FILE.NAME)");
    let plain = run(raws, settings(&path, OnConflict::Skip), None);
    assert!(preview(&plain).names.iter().all(|n| n.exact));
}

#[test]
fn a_guessed_name_claims_no_file_so_it_makes_no_false_clash() {
    let out = scratch("guessed");
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    // Both photos guess the same name, the model being known only with a decode.
    let path = path_in(&out, "x$(EXIF.MODEL)");
    let unique = settings(&path, OnConflict::CreateUniqueFilename);
    let guessed = preview(&run(raws.clone(), unique.clone(), None));
    assert!(guessed.names.iter().all(|name| !name.exact));
    assert_eq!(files(&guessed, &out), ["x.png", "x.png"]);
    assert_eq!(guessed.counts().numbered, 0);
    assert_eq!(guessed.counts().guessed, 2);
    // With the open photo's own model its name is exact and claims its file.
    let open = active(&raws[0], false);
    let known = preview(&run(raws, unique, Some(open)));
    assert_eq!(files(&known, &out), ["xModel.png", "x.png"]);
    assert_eq!(known.counts().numbered, 0);
}

#[test]
fn a_guessed_name_is_left_out_of_the_counts_whatever_it_clashes_with() {
    let out = scratch("guessed-counts");
    // The second photo's guessed name, "Modela.png", is the first's exact one, and a
    // file of that name is there too: neither makes it a clash in the counts, since
    // its real name, "ModelModela.png", is known only as it is exported.
    let raws = photos(&out, &["a.ARW", "Modela.ARW"]);
    let path = path_in(&out, "$(EXIF.MODEL)$(FILE.NAME)");
    std::fs::write(out.join("Modela.png"), b"").expect("a file there");
    let open = active(&raws[0], false);
    let unique = settings(&path, OnConflict::CreateUniqueFilename);
    let preview = preview(&run(raws, unique, Some(open)));
    let exact: Vec<_> = preview.names.iter().map(|name| name.exact).collect();
    assert_eq!(exact, [true, false]);
    // The exact name clashes with the file there and is counted; the guessed one clashes
    // with both and is not.
    let counts = preview.counts();
    assert_eq!((counts.exist, counts.numbered), (1, 1), "{counts:?}");
    assert_eq!(counts.guessed, 1);
    // A preview of guessed names alone counts none of them.
    let raws = photos(&out, &["a.ARW", "Modela.ARW"]);
    let unique = settings(&path, OnConflict::CreateUniqueFilename);
    let counts = self::preview(&run(raws, unique, None)).counts();
    assert_eq!((counts.exist, counts.numbered, counts.guessed), (0, 0, 2));
}

#[test]
fn the_path_is_probed_for_what_it_asks_of_a_photo() {
    let uses = |path: &str| {
        let disk = Disk::new(path, OnConflict::Skip, 2, None).expect("a pattern");
        let Uses {
            exif,
            fields,
            decoded,
        } = Uses::of(&disk, "png");
        (exif, decoded, fields)
    };
    assert_eq!(uses("/o/$(FILE.NAME)"), (false, false, false));
    assert_eq!(uses("/o/$(FILE.FOLDER)/$(SEQUENCE)"), (false, false, false));
    assert_eq!(uses("/o/$(EXIF.YEAR)/$(FILE.NAME)"), (true, false, false));
    assert_eq!(uses("/o/$(EXIF.EXPOSURE)"), (true, false, false));
    assert_eq!(uses("/o/$(EXIF.MODEL)"), (false, true, false));
    assert_eq!(uses("/o/$(EXIF.ISO)"), (false, true, false));
    assert_eq!(uses("/o/$(WIDTH.SENSOR)x$(EXIF.YEAR)"), (true, true, false));
    // A value the path does not let through does not count.
    assert_eq!(
        uses("/o/$(EXIF.MODEL:0:0)$(FILE.NAME)"),
        (false, false, false)
    );
    // The copy's fields, name and count are its sidecar's; the crop factor is the
    // EXIF's, and the camera's text stands in for the creator; the version is always
    // the first copy's.
    assert_eq!(
        uses("/o/$(Xmp.dc.title)_$(FILE.NAME)"),
        (false, false, true)
    );
    assert_eq!(
        uses("/o/$(VERSION.NAME)$(VERSION.IF.MULTI)"),
        (false, false, true)
    );
    assert_eq!(
        uses("/o/$(Xmp.xmpMM.PreservedFileName)"),
        (false, false, true)
    );
    assert_eq!(uses("/o/$(EXIF.CROP.FACTOR)"), (true, false, false));
    assert_eq!(uses("/o/$(Xmp.dc.creator)"), (true, false, true));
    assert_eq!(uses("/o/$(VERSION)_$(FILE.NAME)"), (false, false, false));
}

#[test]
fn the_open_photos_size_is_reported_and_a_size_that_leaves_no_image_is_a_problem() {
    let out = scratch("size");
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let path = path_in(&out, "$(FILE.NAME)");
    let size_of = |request: Request, active: Option<Active>| {
        let mut settings = settings(&path, OnConflict::Skip);
        settings.size = request;
        preview(&run(raws.clone(), settings, active)).size
    };
    let open = || Some(active(&raws[0], false));
    let within = |side| Request {
        width: side,
        height: side,
        ..Request::default()
    };
    // Full size.
    let full = size_of(Request::default(), open()).expect("a size");
    assert_eq!(full.source, raws[0]);
    let full = full.size.expect("full size");
    assert_eq!([full.width, full.height], full.extent);
    assert_eq!(full.scale, 1.0);
    // Within 48 pixels.
    let small = size_of(within(48), open()).unwrap().size.unwrap();
    assert_eq!(small.extent, full.extent);
    assert_eq!(small.width.max(small.height), 48);
    assert!(small.scale < 1.0);
    // Not allowed to upscale: 10 000 pixels is more than the photo has.
    let kept = size_of(within(10_000), open()).unwrap().size.unwrap();
    assert_eq!([kept.width, kept.height], full.extent);
    // A side that leaves no pixel.
    let none = size_of(within(1), open()).unwrap().size;
    assert!(matches!(none, Err(SizeProblem::Empty { .. })), "{none:?}");
    // No open photo among them: no size, since another photo's needs a decode.
    assert_eq!(size_of(Request::default(), None), None);
    let elsewhere = Some(active(&out.join("other.ARW"), false));
    assert_eq!(size_of(Request::default(), elsewhere), None);
}

#[test]
fn a_size_larger_than_the_format_holds_is_told_as_such() {
    let error = SizeError::Size(apertrust_export::Error::TooLarge {
        format: "JPEG",
        largest: 65535,
        width: 70_000,
        height: 50_000,
    });
    assert_eq!(
        size_problem(error),
        SizeProblem::TooLarge {
            format: "JPEG",
            largest: 65535,
            width: 70_000,
            height: 50_000
        }
    );
}

#[test]
fn each_way_the_plan_fails_is_one_kind_a_person_can_tell_apart() {
    use apertrust_plugin::{NotPorted, Unavailable};
    let kind = |error: PlanError| match size_problem(SizeError::Plan(error)) {
        SizeProblem::Failed(kind) => kind,
        other => panic!("not a failure: {other:?}"),
    };
    // A setting combination the port does not cover yet.
    let not_ported = NotPorted {
        operation: "exposure",
        what: "a mode",
    };
    assert_eq!(
        kind(PlanError::NotPorted(not_ported)),
        SizeFailure::Unsupported
    );
    // What this install lacks, whatever it is: none of its English is in the kind.
    let unavailable = Unavailable {
        operation: "lens",
        what: "the Lensfun method",
        why: "no database".to_owned(),
    };
    assert_eq!(
        kind(PlanError::Unavailable(unavailable)),
        SizeFailure::Unavailable
    );
    // Any other: a fault of Apertrust's own.
    assert_eq!(
        kind(PlanError::TileInput(Pixels::Mosaic16)),
        SizeFailure::Internal
    );
    assert_eq!(
        kind(PlanError::Readout {
            operation: "exposure",
            readout: "histogram",
        }),
        SizeFailure::Internal
    );
    // And the size's own arithmetic, where it fails in a way the size never does.
    let encoder = SizeError::Size(apertrust_export::Error::Quality(3));
    assert_eq!(
        size_problem(encoder),
        SizeProblem::Failed(SizeFailure::Internal)
    );
}

#[test]
fn a_tool_whose_values_cannot_be_used_is_named_in_the_size_problem() {
    use apertrust_tools::testing::Faulty;
    let out = scratch("size-tool");
    let raws = photos(&out, &["a.ARW"]);
    let path = path_in(&out, "$(FILE.NAME)");
    let mut open = active(&raws[0], false);
    let image = tools::image();
    let base = apertrust_tools::Base::new(OPERATIONS, &image);
    // Its binding sets a parameter it does not own.
    open.edit
        .set_control(&Faulty, "stray", ControlValue::Bool(true), &image, &base)
        .expect("a value the control takes");
    let mut job = run(raws, settings(&path, OnConflict::Skip), Some(open));
    job.tools = vec![&Faulty];
    let size = preview(&job).size.expect("a size").size;
    assert_eq!(
        size,
        Err(SizeProblem::Failed(SizeFailure::Tool { tool: "faulty" }))
    );
}

#[test]
fn a_size_failure_crosses_the_protocol_as_its_kind_with_no_text() {
    for (failure, json) in [
        (
            SizeFailure::Tool { tool: "exposure" },
            r#"{"type":"Failed","data":{"type":"Tool","data":{"tool":"exposure"}}}"#,
        ),
        (
            SizeFailure::Unsupported,
            r#"{"type":"Failed","data":{"type":"Unsupported"}}"#,
        ),
        (
            SizeFailure::Unavailable,
            r#"{"type":"Failed","data":{"type":"Unavailable"}}"#,
        ),
        (
            SizeFailure::Internal,
            r#"{"type":"Failed","data":{"type":"Internal"}}"#,
        ),
    ] {
        let problem = SizeProblem::Failed(failure);
        assert_eq!(serde_json::to_string(&problem).unwrap(), json);
        assert_eq!(serde_json::from_str::<SizeProblem>(json).unwrap(), problem);
    }
}

#[test]
fn overwrite_if_changed_follows_the_open_photos_unsaved_edit() {
    let out = scratch("changed");
    let raws = photos(&out, &["a.ARW"]);
    fs::write(out.join("a.png"), b"there").unwrap();
    let path = path_in(&out, "$(FILE.NAME)");
    let on = |active| {
        let settings = settings(&path, OnConflict::OverwriteIfChanged);
        preview(&run(raws.clone(), settings, active)).counts()
    };
    // Saved, with no edit file: never changed, so the file is kept.
    assert_eq!(on(Some(active(&raws[0], false))).skipped, 1);
    // An edit not written yet changed just now, after the file was written.
    assert_eq!(on(Some(active(&raws[0], true))).overwritten, 1);
}

#[test]
fn a_cancel_asked_between_photos_ends_the_preview_with_no_answer() {
    let out = scratch("cancel");
    let path = path_in(&out, "$(FILE.NAME)");
    let raws = photos(&out, &["a.ARW", "b.ARW", "c.ARW"]);
    let run = run(raws, settings(&path, OnConflict::Skip), None);
    let asked = std::cell::Cell::new(0);
    let cancelled = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    assert_eq!(run.preview(cancelled), None);
}

fn synthetic(_: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    Ok(open::testing::photo(
        tools::image(),
        [96, 72],
        tools::mosaic(),
    ))
}

/// A session with the wake its client waits on.
fn session(gpu: &GpuContext) -> (Session, Receiver<()>) {
    let (woken, wakes) = mpsc::channel();
    let wake = move || {
        let _ = woken.send(());
    };
    let session = Session::spawn(
        gpu.clone(),
        OPERATIONS,
        TOOLS,
        "0.4.0+12~g1a2b3c4",
        ViewOptions::default(),
        None,
        Arc::new(wake),
        open::testing::loading(synthetic),
    );
    (session, wakes)
}

fn previews(events: &[Event]) -> Vec<(u64, &ExportPreview)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::ExportPreview { through, preview } => Some((*through, &**preview)),
            _ => None,
        })
        .collect()
}

fn command(photos: &[PathBuf], path: &str) -> Command {
    Command::PreviewExport {
        photos: photos.to_vec(),
        settings: settings(path, OnConflict::CreateUniqueFilename),
        places: Places::default(),
    }
}

/// Reads events until the session has answered with a preview.
fn until_answered(session: &Session, wakes: &Receiver<()>, events: &mut Vec<Event>) {
    while previews(events).is_empty() {
        wakes.recv_timeout(TEST_WAIT).expect("a preview answers");
        events.extend(session.events());
    }
}

#[test]
fn an_older_preview_is_cancelled_when_a_newer_one_comes() {
    let gpu = gpu();
    let out = scratch("supersede");
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let (session, wakes) = session(&gpu);
    let mut events = Vec::new();

    // The first preview is under way, held.
    let (hold, began, permit) = Hold::new();
    session.send(Command::Test(TestCommand::HoldPreview(hold)));
    let old = path_in(&out, "old/$(FILE.NAME)");
    let first = session.send(command(&raws, &old));
    began
        .recv_timeout(TEST_WAIT)
        .expect("the first preview begins");
    // A newer one cancels it, and is the one answered.
    let new = path_in(&out, "new/$(FILE.NAME)");
    let second = session.send(command(&raws, &new));
    assert!(second > first);
    until_answered(&session, &wakes, &mut events);
    // Let the first go on: it sees the cancel and answers nothing.
    permit.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    events.extend(session.events());
    let answers = previews(&events);
    assert_eq!(answers.len(), 1, "the cancelled preview sent an answer");
    let (through, preview) = answers[0];
    assert_eq!(through, second);
    assert!(files(preview, &out)[0].starts_with("new/"));
    // Nothing was written or made.
    assert_eq!(listed(&out), Vec::<String>::new());
}

#[test]
fn dropping_the_session_while_a_preview_is_held_waits_for_it_and_ends() {
    let gpu = gpu();
    let out = scratch("dropped");
    let raws = photos(&out, &["a.ARW", "b.ARW"]);
    let (session, _wakes) = session(&gpu);
    let (hold, began, permit) = Hold::new();
    session.send(Command::Test(TestCommand::HoldPreview(hold)));
    let path = path_in(&out, "export/$(FILE.NAME)");
    session.send(command(&raws, &path));
    began.recv_timeout(TEST_WAIT).expect("the preview begins");
    // The session ends on a thread of its own, since it waits for the preview (J9).
    let (ended, ends) = mpsc::channel();
    let dropping = std::thread::spawn(move || {
        drop(session);
        let _ = ended.send(());
    });
    assert!(
        ends.recv_timeout(Duration::from_millis(300)).is_err(),
        "the session ended with a preview running"
    );
    // Let the preview go on: the session ends, with no hang.
    permit.send(()).unwrap();
    ends.recv_timeout(TEST_WAIT)
        .expect("the session ends once the preview has");
    dropping.join().expect("the drop does not panic");
    // Nothing was written or made.
    assert_eq!(listed(&out), Vec::<String>::new());
}

#[test]
fn the_session_answers_for_the_open_photo_and_writes_nothing() {
    let gpu = gpu();
    let out = scratch("session");
    let raw = out.join("a.ARW");
    let (session, wakes) = session(&gpu);
    session.send(Command::Resize {
        width: 64,
        height: 48,
    });
    session.send(Command::Open(raw.clone()));
    // The open photo as the session holds it once live (decision 77).
    let mut events = Vec::new();
    while !events
        .iter()
        .any(|e| matches!(e, Event::Values(values) if values.live))
    {
        wakes.recv_timeout(TEST_WAIT).expect("the photo goes live");
        events.extend(session.events());
    }
    let path = path_in(&out, "export/$(FILE.NAME)");
    let sent = session.send(command(&[raw.clone(), out.join("b.ARW")], &path));
    let mut events = Vec::new();
    until_answered(&session, &wakes, &mut events);
    let answers = previews(&events);
    let (through, preview) = answers[0];
    assert_eq!(through, sent);
    assert_eq!(files(preview, &out), ["export/a.png", "export/b.png"]);
    assert_eq!(preview.size.as_ref().map(|s| &s.source), Some(&raw));
    assert!(matches!(
        preview.folders[0].preflight,
        Preflight::Creates { .. }
    ));
    // The folder is not made, and no edit or file is written.
    assert!(!out.join("export").exists());
    assert!(listed(&out).iter().all(|name| !name.ends_with(".png")));
}

/// A folder in a camera card's `DCIM` is the card's refusal over any other problem its
/// preflight has, so a fixed folder there stops the job before any photo (decision 85).
#[test]
fn a_cards_dcim_is_refused_over_another_problem() {
    let card = Card::new("card-over", "EOS_DIGITAL");
    let read_only = Preflight::Blocked {
        at: card.photos.clone(),
        why: Blocked::ReadOnly,
    };
    let refused = Preflight::Blocked {
        at: card.photos.clone(),
        why: Blocked::Card {
            name: "EOS_DIGITAL".to_owned(),
        },
    };
    assert_eq!(refuse_card(&card.photos, read_only), refused);
    let frame = card.mount.join("Frame");
    let elsewhere = Preflight::Blocked {
        at: frame.clone(),
        why: Blocked::ReadOnly,
    };
    assert_eq!(refuse_card(&frame, elsewhere.clone()), elsewhere);
}

/// Where on a camera card an export is refused (decision 85): in its `DCIM` at any depth,
/// one the export would make included, however the card's file system spells it, and
/// nowhere else; a volume with no `DCIM` is no card.
#[test]
fn only_a_camera_cards_dcim_is_refused_at_any_depth() {
    let card = Card::new("card-where", "EOS_DIGITAL");
    let plain = scratch("card-where-plain");
    apertrust_library::testing::mount(&plain);
    let mount = &card.mount;
    let cases = [
        (mount.clone(), false, "the card's top"),
        (
            mount.join("Frame"),
            false,
            "a folder at the top, not there yet",
        ),
        (
            mount.join("Frame/new"),
            false,
            "a folder in it, not there yet",
        ),
        (mount.join("DCIM"), true, "DCIM"),
        (card.photos.clone(), true, "a folder of DCIM"),
        (
            mount.join("DCIM/100CANON/new/deeper"),
            true,
            "folders to make in DCIM",
        ),
        (mount.join("dcim/100CANON/new"), true, "dcim in lower case"),
        (plain.clone(), false, "a volume with no DCIM"),
        (
            plain.join("DCIM/new"),
            false,
            "DCIM on a volume with no DCIM at its top",
        ),
    ];
    for (folder, refused, what) in cases {
        let found = on_card(&folder);
        assert_eq!(found.is_some(), refused, "{what}: {}", folder.display());
        if let Some(on) = found {
            assert_eq!(on.card, "EOS_DIGITAL", "{what}");
            assert_eq!(on.folder, folder, "{what}");
        }
    }
    apertrust_library::testing::unmount(&plain);
    let _ = fs::remove_dir_all(&plain);
}

/// The card rule judges where a path leads, not how it is written (decision 85): a `..` is
/// followed, below a folder that is there and below one the export would make, and so is a
/// symbolic link; a path as plainly in `DCIM`, or as plainly outside it, is judged as before.
#[test]
fn the_card_is_judged_where_the_path_leads() {
    let card = Card::new("card-leads", "EOS_DIGITAL");
    let mount = &card.mount;
    fs::create_dir_all(mount.join("Frame")).unwrap();
    let mut cases = vec![
        (mount.join("DCIM/100CANON/out"), true, "a plain DCIM path"),
        (mount.join("Frame/out"), false, "a plain path outside DCIM"),
        (
            mount.join("Frame/../DCIM/100CANON/out"),
            true,
            "a .. out of a folder that is there, into DCIM",
        ),
        (
            mount.join("Made/../DCIM/100CANON/out"),
            true,
            "a .. out of a folder to make, into DCIM",
        ),
        (
            mount.join("DCIM/../out"),
            false,
            "a .. out of DCIM, to the card's top",
        ),
        (
            mount.join("DCIM/100CANON/../../out/deeper"),
            false,
            "a .. out of DCIM, to a folder to make",
        ),
        (
            mount.join("Frame/./out"),
            false,
            "a . in a path outside DCIM",
        ),
    ];
    // On Unix the system makes `DCIM/new` before it steps out of it; Windows folds the `..`
    // first and makes nothing in DCIM.
    if !apertrust_base::fs::CANONICAL_IS_VERBATIM {
        cases.push((
            mount.join("DCIM/new/../../out"),
            true,
            "a .. out of a folder to make in DCIM",
        ));
    }
    // Links where this process may make them: Windows asks for Developer Mode or more.
    let elsewhere = scratch("card-leads-links");
    if links_allowed() {
        symlink(mount.join("DCIM"), elsewhere.join("to-dcim")).unwrap();
        symlink(mount.join("Frame"), mount.join("DCIM/to-frame")).unwrap();
        cases.extend([
            (
                elsewhere.join("to-dcim/100CANON/out"),
                true,
                "a link to DCIM, from off the card",
            ),
            (
                elsewhere.join("to-dcim/made/out"),
                true,
                "a link to DCIM, with folders to make",
            ),
            (
                mount.join("DCIM/to-frame/out"),
                false,
                "a link in DCIM to a folder outside it",
            ),
            (
                elsewhere.join("made/../to-dcim/out"),
                true,
                "a link to DCIM after a .. out of a folder to make",
            ),
        ]);
    }
    for (folder, refused, what) in cases {
        let found = on_card(&folder);
        assert_eq!(found.is_some(), refused, "{what}: {}", folder.display());
        if let Some(on) = found {
            assert_eq!(on.card, "EOS_DIGITAL", "{what}");
            assert_eq!(on.folder, folder, "{what}");
        }
    }
    let _ = fs::remove_dir_all(&elsewhere);
}
