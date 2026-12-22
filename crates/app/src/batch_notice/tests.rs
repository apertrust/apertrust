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

use std::path::PathBuf;

use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme, Translator, theme};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::testing::metadata::twelve_paths;

/// The notice as a batch ends says what it did, the first photo skipped named with why, and
/// offers Undo while the batch stands.
#[test]
fn a_batch_s_notice_says_what_it_did_and_offers_undo() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, Skip};
    let words = Translator::new(Locale::EnGb);
    let photos: Vec<PathBuf> = (40..52)
        .map(|n| PathBuf::from(format!("/p/IMG_20{n}.ARW")))
        .collect();
    let ended = |action, changed: &[PathBuf], skipped: Vec<(PathBuf, Skip)>| BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action,
        what: Batched::Style("Warm film".to_owned()),
        named: 12,
        changed: changed.to_vec(),
        skipped,
        cancelled: false,
        moved: Vec::new(),
    };
    let all = ended(BatchAction::Applied, &photos, Vec::new());
    assert_eq!(
        batch_notice(&all, &words),
        Some((
            "Warm film applied to 12 photos".to_owned(),
            Some(BatchId(9))
        ))
    );
    let newer = apertrust_engine::sidecar::ViewOnly {
        build: None,
        reason: apertrust_engine::sidecar::Reason::Unreadable(
            apertrust_engine::sidecar::Problem::End {
                copy: "00000000".to_owned(),
                end: "00000000000000ff".to_owned(),
            },
        ),
    };
    let some = ended(
        BatchAction::Applied,
        &photos[..11],
        vec![(photos[11].clone(), Skip::ViewOnly(newer))],
    );
    let (said, undo) = batch_notice(&some, &words).unwrap();
    assert_eq!(
        said,
        "Warm film applied to 11 of 12 photos; IMG_2051.ARW is view-only"
    );
    assert_eq!(undo, Some(BatchId(9)));
    let back = ended(
        BatchAction::TakenBack,
        &photos[..11],
        vec![(photos[11].clone(), Skip::ChangedSince)],
    );
    let (said, undo) = batch_notice(&back, &words).unwrap();
    assert_eq!(
        said,
        "Warm film taken back on 11 of 12 photos; IMG_2051.ARW has changed since"
    );
    assert_eq!(undo, None);
    // Cancelled after 30 of 200: how many of those named, and that it was cancelled.
    let many: Vec<PathBuf> = (0..30)
        .map(|n| PathBuf::from(format!("/p/{n}.ARW")))
        .collect();
    let cancelled = BatchEvent::Ended {
        command: 4,
        batch: BatchId(10),
        action: BatchAction::Applied,
        what: Batched::Style("Warm film".to_owned()),
        named: 200,
        changed: many,
        skipped: Vec::new(),
        cancelled: true,
        moved: Vec::new(),
    };
    let (said, undo) = batch_notice(&cancelled, &words).unwrap();
    assert_eq!(said, "Warm film applied to 30 of 200 photos; cancelled");
    assert_eq!(undo, Some(BatchId(10)));
    // Nothing changed: no Undo.
    let none = BatchEvent::Ended {
        command: 5,
        batch: BatchId(11),
        action: BatchAction::Applied,
        what: Batched::Style("Warm film".to_owned()),
        named: 2,
        changed: Vec::new(),
        skipped: Vec::new(),
        cancelled: true,
        moved: Vec::new(),
    };
    let (said, undo) = batch_notice(&none, &words).unwrap();
    assert_eq!(said, "Warm film applied to 0 of 2 photos; cancelled");
    assert_eq!(undo, None);
}

/// A rating's batch names itself by its action's words (decision 110): "3 stars on 12
/// photos", and taken back as a style's is.
#[test]
fn a_rating_s_batch_notice_names_the_rating() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, RatingChange};
    let words = Translator::new(Locale::EnGb);
    let photos: Vec<PathBuf> = (0..12)
        .map(|n| PathBuf::from(format!("/p/{n}.ARW")))
        .collect();
    let ended = |action, changed: &[PathBuf]| BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action,
        what: Batched::Rating(RatingChange::Stars(3)),
        named: 12,
        changed: changed.to_vec(),
        skipped: Vec::new(),
        cancelled: false,
        moved: Vec::new(),
    };
    let rated = batch_notice(&ended(BatchAction::Applied, &photos), &words);
    let said = "3 stars on 12 photos".to_owned();
    assert_eq!(rated, Some((said, Some(BatchId(9)))));
    // A photo that had three stars already is reached, changed or not.
    let (said, _) = batch_notice(&ended(BatchAction::Applied, &photos[..11]), &words).unwrap();
    assert_eq!(said, "3 stars on 12 photos");
    let back = batch_notice(&ended(BatchAction::TakenBack, &photos), &words);
    assert_eq!(
        back,
        Some(("3 stars taken back on 12 photos".to_owned(), None))
    );
}

/// A copied edit's batch has words of its own, with no name (decisions 106 and 109): "Edit
/// applied to 12 photos", with photos skipped, taken back and put back, in each language.
#[test]
fn an_applied_edit_s_notice_says_edit_applied() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, Skip};
    let words = Translator::new(Locale::EnGb);
    let photos: Vec<PathBuf> = (40..52)
        .map(|n| PathBuf::from(format!("/p/IMG_20{n}.ARW")))
        .collect();
    let ended = |action, changed: &[PathBuf], skipped: Vec<(PathBuf, Skip)>| BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action,
        what: Batched::Edit("IMG_2041.ARW".to_owned()),
        named: 12,
        changed: changed.to_vec(),
        skipped,
        cancelled: false,
        moved: Vec::new(),
    };
    let all = ended(BatchAction::Applied, &photos, Vec::new());
    let said = "Edit applied to 12 photos".to_owned();
    assert_eq!(batch_notice(&all, &words), Some((said, Some(BatchId(9)))));
    let view_only = Skip::ViewOnly(apertrust_engine::sidecar::ViewOnly {
        build: None,
        reason: apertrust_engine::sidecar::Reason::Newer(
            apertrust_engine::sidecar::Newer::Version(3),
        ),
    });
    let skipped = vec![(photos[11].clone(), view_only)];
    let some = ended(BatchAction::Applied, &photos[..11], skipped.clone());
    let (said, undo) = batch_notice(&some, &words).unwrap();
    assert_eq!(
        said,
        "Edit applied to 11 of 12 photos; IMG_2051.ARW is view-only"
    );
    assert_eq!(undo, Some(BatchId(9)));
    let changed = vec![(photos[11].clone(), Skip::ChangedSince)];
    let back = ended(BatchAction::TakenBack, &photos[..11], changed);
    let (said, undo) = batch_notice(&back, &words).unwrap();
    assert_eq!(
        said,
        "Edit taken back on 11 of 12 photos; IMG_2051.ARW has changed since"
    );
    assert_eq!(undo, None);
    let again = ended(BatchAction::PutBack, &photos, Vec::new());
    let said = "Edit put back on 12 photos".to_owned();
    assert_eq!(batch_notice(&again, &words), Some((said, Some(BatchId(9)))));
    // No name in quotes, as a style's has.
    for (locale, expected) in [
        (Locale::Uk, "Обробку застосовано до 12 знімків"),
        (Locale::Pl, "Zastosowano edycję do 12 zdjęć"),
    ] {
        let words = Translator::new(locale);
        assert_eq!(batch_notice(&all, &words).unwrap().0, expected);
    }
    let words = Translator::new(Locale::Uk);
    assert_eq!(
        batch_notice(&some, &words).unwrap().0,
        "Обробку застосовано до 11 із 12 знімків; IMG_2051.ARW: лише для перегляду"
    );
}

/// A style applied in Replace mode to 40 photos says how many moved to the Default tone
/// mapper's method, from which where they all came from one and else to the setting's alone,
/// before a skipped photo is named, in each language (decision 142); and says nothing where
/// none moved.
#[test]
fn a_replace_s_notice_says_how_many_photos_moved_to_the_default_tone_mapper() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, MovedMethod, Skip};
    let photos: Vec<PathBuf> = (0..40)
        .map(|n| PathBuf::from(format!("/p/IMG_{n:04}.ARW")))
        .collect();
    let moved = |from: &[&str]| -> Vec<MovedMethod> {
        (from.iter().zip(&photos))
            .map(|(from, photo)| MovedMethod {
                photo: photo.clone(),
                from: (*from).to_owned(),
                to: "sigmoid".to_owned(),
            })
            .collect()
    };
    let ended = |changed: &[PathBuf], skipped: Vec<(PathBuf, Skip)>, moved| BatchEvent::Ended {
        command: 3,
        batch: BatchId(9),
        action: BatchAction::Applied,
        what: Batched::Style("Warm film".to_owned()),
        named: 40,
        changed: changed.to_vec(),
        skipped,
        cancelled: false,
        moved,
    };
    let some = moved(&["agx"; 12]);
    let event = ended(&photos, Vec::new(), some.clone());
    let table = [
        (
            Locale::EnGb,
            "Warm film applied to 40 photos; 12 moved from AgX to Sigmoid, the default tone mapper",
        ),
        (
            Locale::Uk,
            "«Warm film» застосовано до 40 знімків; перенесено 12 знімків з методу AgX на метод Сигмоїда, типове тональне відображення",
        ),
        (
            Locale::Pl,
            "Zastosowano „Warm film” do 40 zdjęć; przeniesiono 12 zdjęć z metody AgX na metodę Sigmoida, domyślne mapowanie tonów",
        ),
    ];
    for (locale, expected) in table {
        let said = batch_notice(&event, &Translator::new(locale)).unwrap();
        assert_eq!(said, (expected.to_owned(), Some(BatchId(9))), "{locale:?}");
    }
    let words = Translator::new(Locale::EnGb);
    // One photo, singular forms in the languages that have them.
    let one = ended(&photos, Vec::new(), moved(&["agx"]));
    let said = batch_notice(&one, &words).unwrap().0;
    assert_eq!(
        said,
        "Warm film applied to 40 photos; 1 moved from AgX to Sigmoid, the default tone mapper"
    );
    let words_pl = Translator::new(Locale::Pl);
    assert!(
        batch_notice(&one, &words_pl)
            .unwrap()
            .0
            .contains("przeniesiono 1 zdjęcie z metody AgX"),
    );
    // From more than one method: the setting's alone.
    let mixed = (["agx"; 3]).into_iter().chain(["sigmoid"; 2]);
    let mixed = ended(&photos, Vec::new(), moved(&mixed.collect::<Vec<_>>()));
    let said = batch_notice(&mixed, &words).unwrap().0;
    assert_eq!(
        said,
        "Warm film applied to 40 photos; 5 moved to Sigmoid, the default tone mapper"
    );
    // Before the photo skipped, and with the batch cancelled.
    let view_only = Skip::ViewOnly(apertrust_engine::sidecar::ViewOnly {
        build: None,
        reason: apertrust_engine::sidecar::Reason::Newer(
            apertrust_engine::sidecar::Newer::Version(3),
        ),
    });
    let skipped = vec![(photos[39].clone(), view_only)];
    let some_skipped = ended(&photos[..39], skipped, some);
    let said = batch_notice(&some_skipped, &words).unwrap().0;
    assert_eq!(
        said,
        "Warm film applied to 39 of 40 photos; 12 moved from AgX to Sigmoid, the default tone \
         mapper; IMG_0039.ARW is view-only"
    );
    // None moved: no line.
    let none = ended(&photos, Vec::new(), Vec::new());
    let said = batch_notice(&none, &words).unwrap().0;
    assert_eq!(said, "Warm film applied to 40 photos");
}

/// The batch's notice over the photo: its words, a polite status to screen readers, and
/// Undo, which says it was pressed.
#[test]
fn a_batch_s_notice_shows_its_words_and_undo() {
    let said = "Warm film applied to 11 of 12 photos; IMG_2051.ARW is view-only";
    let mut harness = harness()
        .with_size(egui::vec2(640.0, 200.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        })
        .build_ui_state(
            move |ui, pressed: &mut bool| {
                let t = theme(ui.ctx());
                let slot = ui.ctx().content_rect();
                ui.painter().rect_filled(slot, 0.0, t.colors.photo_surround);
                let words = Translator::new(Locale::EnGb);
                *pressed |= show_batch_notice(ui, slot, (said, true), &words);
            },
            false,
        );
    harness.run();
    let label = harness.get_by_label(said);
    let polite = egui::accesskit::Live::Polite;
    assert_eq!(label.accesskit_node().data().live(), Some(polite));
    harness.snapshot("batch-notice-dark");
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    assert!(*harness.state());
}

/// The notice of a title written to twelve photos, three skipped, and its take-back.
#[test]
fn a_field_s_batch_notice_names_the_field() {
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, Skip};
    let words = Translator::new(Locale::EnGb);
    let photos = twelve_paths();
    let ended = |action, changed: &[PathBuf], skipped: Vec<(PathBuf, Skip)>| BatchEvent::Ended {
        command: 1,
        batch: BatchId(9),
        action,
        what: Batched::Metadata(vec!["dc:title".to_owned()]),
        named: 12,
        changed: changed.to_vec(),
        skipped,
        cancelled: false,
        moved: Vec::new(),
    };
    let all = ended(BatchAction::Applied, &photos, Vec::new());
    let (said, undo) = batch_notice(&all, &words).unwrap();
    assert_eq!(said, "Title written to 12 photos");
    assert!(undo.is_some());
    let view_only = Skip::Unreadable("not XMP".to_owned());
    let some = ended(
        BatchAction::Applied,
        &photos[..11],
        vec![(photos[11].clone(), view_only)],
    );
    let (said, _) = batch_notice(&some, &words).unwrap();
    assert!(
        said.starts_with("Title written to 11 of 12 photos; "),
        "{said}"
    );
}
