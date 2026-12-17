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

//! The border every text input shows under the pointer (`docs/gui.md`, A field's states):
//! `input_hover_border`, a hairline inside the edge, faded in over `motion.hover_ms`, the
//! same on `ValueField`, `TextField`, `PathField` and `FieldWell`.

use apertrust_ui::components::{FieldWell, PathField, TextField, ValueField};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme, install};
use egui::accesskit::Role;
use egui::epaint::RectShape;
use egui::{Color32, Id, Pos2, Shape, StrokeKind, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Value,
    Text,
    Path,
    Well,
}

const KINDS: [Kind; 4] = [Kind::Value, Kind::Text, Kind::Path, Kind::Well];

/// One input of `kind` alone in a window, `enabled` or not (a value field is always).
fn input(kind: Kind, theme: Theme, enabled: bool) -> Harness<'static, ()> {
    input_in(kind, theme, enabled, true)
}

/// As [`input`], the window's `Ui` itself enabled or not.
fn input_in(kind: Kind, theme: Theme, enabled: bool, parent: bool) -> Harness<'static, ()> {
    let mut harness = harness()
        .with_size(vec2(240.0, 80.0))
        .with_context_setup(move |ctx| install(ctx, theme.clone()))
        .build_ui(move |ui| {
            ui.add_enabled_ui(parent, |ui| draw(ui, kind, enabled));
        });
    harness.run();
    harness
}

fn draw(ui: &mut egui::Ui, kind: Kind, enabled: bool) {
    let id = Id::unique("input");
    match kind {
        Kind::Value => {
            ui.allocate_ui(vec2(100.0, 20.0), |ui| {
                ValueField::new(id, "Width", 12.0, 0.0..=100.0).show(ui);
            });
        }
        Kind::Text => {
            TextField::new(id, "Name", "text").enabled(enabled).show(ui);
        }
        Kind::Path => {
            PathField::new(id, "Path", "text", &[])
                .enabled(enabled)
                .show(ui);
        }
        Kind::Well => {
            FieldWell::new(id, "Title", "text", 60.0)
                .enabled(enabled)
                .show(ui);
        }
    }
}

fn rects(harness: &Harness<'_, ()>) -> Vec<RectShape> {
    fn flat(shape: &Shape, out: &mut Vec<RectShape>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, out)),
            Shape::Rect(rect) => out.push(rect.clone()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flat(&clipped.shape, &mut out);
    }
    out
}

/// The hairlines inside an edge drawn in `colour` (any strength of it, so a fade shows).
fn borders(harness: &Harness<'_, ()>, colour: Color32, at: Pos2) -> Vec<(RectShape, bool)> {
    let hairline = apertrust_ui::theme(&harness.ctx).shape.hairline;
    rects(harness)
        .into_iter()
        .filter(|r| r.stroke.width == hairline && r.stroke_kind == StrokeKind::Inside)
        // Not a tooltip's frame or another input's.
        .filter(|r| r.rect.contains(at))
        .filter(|r| r.stroke.color.a() > 0 && r.stroke.color.to_srgba_unmultiplied()[..3] != [0; 3])
        .filter_map(|r| {
            let full = r.stroke.color == colour;
            // A fade scales the colour toward nothing, so each channel stays at or below it.
            let weaker = r.stroke.color.r() <= colour.r()
                && r.stroke.color.g() <= colour.g()
                && r.stroke.color.b() <= colour.b();
            weaker.then_some((r, full))
        })
        .collect()
}

fn centre(harness: &Harness<'_, ()>) -> Pos2 {
    harness.get_by_role(Role::TextInput).rect().center()
}

fn away() -> Pos2 {
    Pos2::new(230.0, 75.0)
}

fn full_border(harness: &Harness<'_, ()>, theme: &Theme, at: Pos2) -> usize {
    borders(harness, theme.colors.input_hover_border, at)
        .into_iter()
        .filter(|(_, full)| *full)
        .count()
}

/// Under the pointer, once it has faded in, each input draws one more hairline in the token
/// inside the edge of the well the pointer is over, in every theme, and none once the
/// pointer leaves. Where a theme edges its wells (high contrast, in the token's own colour)
/// that edge is drawn at rest too, and the count starts from it.
#[test]
fn an_input_under_the_pointer_draws_the_border_and_one_away_from_it_does_not() {
    for which in Builtin::ALL {
        let theme = Theme::builtin(which);
        for kind in KINDS {
            let mut harness = input(kind, theme.clone(), true);
            let at = centre(&harness);
            harness.hover_at(away());
            harness.run();
            let rest = full_border(&harness, &theme, at);
            let edged = usize::from(matches!(kind, Kind::Well) && theme.colors.button_edge.a() > 0);
            assert_eq!(rest, edged, "{which:?} {kind:?} rest");

            harness.hover_at(at);
            harness.run();
            let found = borders(&harness, theme.colors.input_hover_border, at);
            let full: Vec<_> = found.iter().filter(|(_, full)| *full).collect();
            assert_eq!(full.len(), rest + 1, "{which:?} {kind:?} under the pointer");

            harness.hover_at(away());
            harness.run();
            assert_eq!(
                full_border(&harness, &theme, at),
                rest,
                "{which:?} {kind:?} left"
            );
        }
    }
}

/// A disabled input shows no border under the pointer, nor a fade towards one, whether it
/// is disabled itself or sits in a disabled `Ui`, as every kind does, a value field too.
#[test]
fn a_disabled_input_shows_nothing_under_the_pointer() {
    let theme = Theme::default();
    for kind in KINDS {
        for (enabled, parent) in [(false, true), (true, false)] {
            // A value field has no `enabled` of its own, only its parent's.
            if matches!(kind, Kind::Value) && !enabled {
                continue;
            }
            let mut harness = input_in(kind, theme.clone(), enabled, parent);
            let at = centre(&harness);
            harness.hover_at(at);
            harness.run();
            assert!(
                borders(&harness, theme.colors.input_hover_border, at).is_empty(),
                "{kind:?} enabled {enabled}, parent {parent}"
            );
        }
    }
}

/// With the theme's motion at zero, reduced motion, the border is there in the first frame
/// the pointer is over the input, and gone in the first it leaves; with a hover duration it
/// has not reached its colour in that frame.
#[test]
fn the_border_fades_and_with_reduced_motion_comes_at_once() {
    for kind in KINDS {
        let mut still = Theme::default();
        still.motion.hover_ms = 0.0;
        still.motion.open_ms = 0.0;
        let mut harness = input(kind, still.clone(), true);
        let at = centre(&harness);
        harness.hover_at(at);
        harness.step();
        assert_eq!(full_border(&harness, &still, at), 1, "{kind:?} reduced, in");
        harness.hover_at(away());
        harness.step();
        assert_eq!(
            full_border(&harness, &still, at),
            0,
            "{kind:?} reduced, out"
        );

        let mut slow = Theme::default();
        slow.motion.hover_ms = 10_000.0;
        let mut harness = input(kind, slow.clone(), true);
        let at = centre(&harness);
        harness.hover_at(at);
        harness.run_steps(2);
        assert_eq!(full_border(&harness, &slow, at), 0, "{kind:?} fading");
        // A border that never came would pass that, so one has begun to show.
        let faint = borders(&harness, slow.colors.input_hover_border, at);
        assert_eq!(faint.len(), 1, "{kind:?} fading in");
    }
}

/// An input edited with the pointer over it keeps the border; edited with the pointer
/// elsewhere it draws none, only the focus ring.
#[test]
fn the_border_stays_while_the_input_is_edited_under_the_pointer_only() {
    let theme = Theme::default();
    for kind in KINDS {
        let mut harness = input(kind, theme.clone(), true);
        let at = centre(&harness);
        harness.hover_at(at);
        harness.run();
        harness.get_by_role(Role::TextInput).click();
        harness.run();
        assert_eq!(
            full_border(&harness, &theme, at),
            1,
            "{kind:?} edited, over"
        );

        harness.hover_at(away());
        harness.run();
        assert_eq!(
            full_border(&harness, &theme, at),
            0,
            "{kind:?} edited, away"
        );
    }
}
