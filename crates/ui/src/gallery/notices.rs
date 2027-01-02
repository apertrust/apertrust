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

//! The Notices section: the bottom lane over two stand-ins for a photo area, its results in
//! one and its problems in the other.

use egui::{Sense, Ui, vec2};

use crate::components::{NoticeKind, NoticeLanes, NoticeOutput, NoticePlate};
use crate::i18n::Args;
use crate::theme::Theme;
use crate::translator;

/// A stand-in photo area's size.
const AREA: egui::Vec2 = vec2(560.0, 120.0);

pub(super) fn notices(ui: &mut Ui, t: &Theme, last: &mut String) {
    let words = translator(ui.ctx());
    let mut args = Args::new();
    args.set("count", 5);
    let copied = words.text_with("edit-copied", Some(&args));
    let mut args = Args::new();
    args.set("style", "Warm film");
    args.set("changed", 12);
    args.set("count", 12);
    let applied = words.text_with("batch-applied", Some(&args));
    let mut args = Args::new();
    args.set("name", "Warm film");
    args.set(
        "error",
        "the folder of styles is on a disk that can only be read",
    );
    let not_deleted = words.text_with("style-not-deleted", Some(&args));
    let mut args = Args::new();
    args.set("error", "the disk is full");
    let not_saved = words.text_with("status-not-saved-reason", Some(&args));
    let undo = words.text("action-undo");
    let again = words.text("alert-save-button");

    let results = [
        NoticePlate {
            id: 0,
            kind: NoticeKind::Result,
            words: &copied,
            action_words: None,
            closable: true,
            more: 0,
        },
        NoticePlate {
            id: 1,
            kind: NoticeKind::Result,
            words: &applied,
            action_words: Some(&undo),
            closable: true,
            more: 0,
        },
    ];
    // The first's words are longer than a plate is wide, so they are cut, and four more
    // problems wait behind it.
    let problems = [
        NoticePlate {
            id: 2,
            kind: NoticeKind::Problem,
            words: &not_deleted,
            action_words: None,
            closable: true,
            more: 4,
        },
        NoticePlate {
            id: 3,
            kind: NoticeKind::Problem,
            words: &not_saved,
            action_words: Some(&again),
            closable: true,
            more: 0,
        },
    ];
    for (salt, plates) in [("results", &results), ("problems", &problems)] {
        ui.push_id(salt, |ui| {
            let (area, _) = ui.allocate_exact_size(AREA, Sense::hover());
            ui.painter().rect_filled(area, 0.0, t.colors.photo_surround);
            ui.painter().rect_stroke(
                area,
                0.0,
                (t.shape.hairline, t.colors.border),
                egui::StrokeKind::Inside,
            );
            for output in NoticeLanes::new(area).bottom(plates).show(ui) {
                if !matches!(output, NoticeOutput::Hovered(_)) {
                    *last = format!("Notices: {output:?}");
                }
            }
        });
        ui.add_space(t.spacing.s);
    }
}
