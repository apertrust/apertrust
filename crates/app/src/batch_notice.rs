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

//! The notice over the photo as a batch on several photos ends (decision 109): a style, a
//! copied edit, a rating or Metadata's fields applied, taken back or put back, in words,
//! and its Undo while the batch stands.

use std::path::Path;

use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched, Skip};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, theme};
use eframe::egui;

/// What the notice over the photo says as a batch on several photos ends (decision 109),
/// in `words`: the style or the copied edit applied to, taken back on or put back on how
/// many of the photos it named, the first one skipped named with why, and that it was
/// cancelled where it was; and the batch its Undo takes back, while the batch stands on a
/// photo, applied or put back. None for an event that is no batch's end.
pub fn batch_notice(event: &BatchEvent, words: &Translator) -> Option<(String, Option<BatchId>)> {
    let BatchEvent::Ended {
        batch,
        action,
        what,
        named,
        changed,
        skipped,
        cancelled,
        ..
    } = event
    else {
        return None;
    };
    // A style by its name, a rating by its action's (decision 110): "3 stars on 12 photos";
    // fields by the one's label, several as Metadata: "Title written to 12 photos". A copied
    // edit has no name, and words of its own: "Edit applied to 12 photos".
    const BACK: [&str; 2] = ["batch-taken-back", "batch-put-back"];
    let (style, [applied, taken_back, put_back]) = match what {
        Batched::Style(name) => (name.clone(), ["batch-applied", BACK[0], BACK[1]]),
        Batched::Edit(_) => (
            String::new(),
            [
                "batch-edit-applied",
                "batch-edit-taken-back",
                "batch-edit-put-back",
            ],
        ),
        Batched::Rating(change) => (
            crate::rating::undo_words(*change, words),
            ["batch-rated", BACK[0], BACK[1]],
        ),
        Batched::Metadata(fields) => {
            let label = match &fields[..] {
                [field] => crate::metadata::fields::label(field, words),
                _ => words.text("history-metadata"),
            };
            (label, ["batch-written", BACK[0], BACK[1]])
        }
    };
    let (message, undo) = match action {
        BatchAction::Applied => (applied, Some(*batch)),
        BatchAction::TakenBack => (taken_back, None),
        BatchAction::PutBack => (put_back, Some(*batch)),
    };
    // Nothing to take back where it changed no photo.
    let undo = undo.filter(|_| !changed.is_empty());
    // The photos it reached: those it named but those it skipped, a photo that already held
    // what it sets among them; those it changed where a cancel left the rest.
    let reached = match *cancelled {
        true => changed.len(),
        false => named.saturating_sub(skipped.len()),
    };
    // "Warm film applied to 12 photos", or "to 11 of 12 photos" where fewer were reached.
    let message = match reached < *named {
        true => format!("{message}-some"),
        false => message.to_owned(),
    };
    let mut args = Args::new();
    args.set("style", style.as_str());
    args.set("changed", reached as f64);
    args.set("count", *named as f64);
    let mut said = words.text_with(&message, Some(&args));
    if let Some((photo, skip)) = skipped.first() {
        said = skipped_said(&said, (photo, skip), skipped.len() - 1, words);
    }
    // "…; cancelled", where a cancel left the rest.
    if *cancelled {
        let mut args = Args::new();
        args.set("said", said.as_str());
        said = words.text_with("batch-cancelled", Some(&args));
    }
    Some((said, undo))
}

/// `said` with the first photo a batch skipped, `photo`, named with why, `skip`, and how many
/// `more` it skipped, in `words`.
fn skipped_said(
    said: &str,
    (photo, skip): (&Path, &Skip),
    more: usize,
    words: &Translator,
) -> String {
    let why = match skip {
        Skip::NotOnDisk => "not-on-disk",
        Skip::Unreadable(_) => "unreadable",
        Skip::ViewOnly(_) => "view-only",
        Skip::Refused(_) => "refused",
        Skip::KeptChanging => "changing",
        Skip::Failed(_) => "failed",
        Skip::ChangedSince => "changed",
    };
    let mut args = Args::new();
    args.set("said", said);
    let name = apertrust_base::fs::file_name(photo).into_owned();
    args.set("photo", name.as_str());
    args.set("why", why);
    args.set("more", more as f64);
    words.text_with("batch-skipped", Some(&args))
}

/// The batch notice's layer over the photo, which Tab reaches as the window's own
/// (`actions::dispatch::window_layer`).
pub fn layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("batch notice"))
}

/// A batch's notice over the photo, near the foot of `slot` (decision 109): what it did,
/// `said`, a polite status to screen readers, and Undo where `undo`, in `words`; whether
/// Undo was pressed.
pub fn show_batch_notice(
    ui: &mut egui::Ui,
    slot: egui::Rect,
    (said, undo): (&str, bool),
    words: &Translator,
) -> bool {
    let t = theme(ui.ctx());
    let width = (slot.width() - 2.0 * t.spacing.xl).max(t.spacing.xl);
    let at = egui::pos2(slot.center().x, slot.bottom() - t.spacing.xl);
    let mut pressed = false;
    egui::Area::new(layer().id)
        .fixed_pos(at)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .order(layer().order)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(t.colors.raised)
                .corner_radius(t.shape.radius)
                .inner_margin(t.spacing.m)
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.horizontal(|ui| {
                        let label = ui.label(said);
                        label.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, said)
                        });
                        (ui.ctx()).accesskit_node_builder(label.id, |node| {
                            node.set_live(egui::accesskit::Live::Polite);
                        });
                        if undo {
                            pressed = ui.button(words.text("action-undo")).clicked();
                        }
                    });
                });
        });
    pressed
}

#[cfg(test)]
mod tests;
