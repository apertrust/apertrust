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

//! The Tools panel: its tab bar, its sections and Exposure's page.

use egui::{Sense, Ui, vec2};

use crate::Icon;
use crate::components::{
    About, FindBar, FindBarAction, Mark, PanelBody, PanelEdge, PanelEdgeAction, PanelTab, Place,
    PlainGroup, Section, SectionAction, SliderRow, TabBar, TabBarAction,
};
use crate::popup::{Entry, Item, Submenu};
use crate::theme::Theme;

use super::{Demo, EV, PERCENT};

/// The Tools panel as Edit's Adjust tab shows it (decision 38): Scopes and Layers pinned,
/// the tools below. Photos, Detail and History, with nothing behind them here, are drawn
/// disabled. Its edge, here at its end as for a panel at the window's start, resizes it.
#[expect(
    clippy::too_many_lines,
    reason = "one gallery demo, a sample of each state"
)]
pub(super) fn tools_panel(page: &mut Ui, t: &Theme, demo: &mut Demo) {
    let ids = [
        (Icon::Folder, "tab-photos", false),
        (Icon::Adjust, "tab-adjust", true),
        (Icon::Detail, "tab-detail", false),
        (Icon::Correct, "tab-geometry", true),
        (Icon::Effect, "tab-effects", true),
        (Icon::Raw, "tab-raw", true),
        (Icon::History, "tab-history", false),
    ];
    let names: Vec<String> = ids
        .iter()
        .map(|(_, id, _)| crate::tr(page.ctx(), id))
        .collect();
    let tabs: Vec<PanelTab> = ids
        .iter()
        .zip(&names)
        .enumerate()
        .map(|(i, ((icon, _, enabled), name))| PanelTab {
            icon: *icon,
            name,
            shortcut: Some(format!("Ctrl+{}", i + 1)),
            enabled: *enabled,
        })
        .collect();
    // The app's widths: down to 240, opening at the theme's 320.
    let widths = 240.0..=page.available_width().clamp(240.0, 600.0);
    let width = demo.panel.width.unwrap_or(t.sizes.tools_panel);
    let name = crate::tr(page.ctx(), "tools-panel-width");
    let edge = PanelEdge::new(&name, width, widths).at_start(true);
    let (rect, _) = page.allocate_exact_size(vec2(edge.width(page.ctx()), 560.0), Sense::hover());
    page.painter().rect_filled(rect, 0.0, t.colors.panel);
    // The sections stop short of the edge's line, as the app's panel keeps room for it.
    let inside = rect.with_max_x(rect.right() - t.shape.hairline);
    let mut child = page.new_child(egui::UiBuilder::new().max_rect(inside));
    let ui = &mut child;
    ui.set_clip_rect(inside);
    // Find Tool…'s field in the tab bar's place, from ⋮, as the app's; Escape closes it.
    if let Some(text) = &mut demo.panel.finding {
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let focus = std::mem::take(&mut demo.panel.find_focus);
        match FindBar::new(text, demo.panel.tab_names)
            .focus(focus)
            .show(ui)
        {
            Some(FindBarAction::Typed(typed))
            | Some(FindBarAction::OpenFirst { typed: Some(typed) }) => *text = typed,
            Some(FindBarAction::Close) => demo.panel.finding = None,
            Some(FindBarAction::OpenFirst { typed: None }) | None if escape => {
                demo.panel.finding = None;
            }
            Some(FindBarAction::OpenFirst { typed: None }) | None => {}
        }
    } else {
        let find = Item::new("find", crate::tr(ui.ctx(), "action-find-tool"));
        match TabBar::new(&tabs, demo.panel.tab, demo.panel.tab_names)
            .items(vec![find.shortcut("Ctrl+Shift+F").into()])
            .show(ui)
        {
            Some(TabBarAction::Select(i)) => demo.panel.tab = i,
            Some(TabBarAction::ShowNames(on)) => demo.panel.tab_names = on,
            Some(TabBarAction::Customise) => demo.last = "Customise tabs".to_owned(),
            Some(TabBarAction::Menu(_)) => demo.last = "Tab bar menu".to_owned(),
            Some(TabBarAction::Chosen(_)) => {
                demo.panel.finding = Some(String::new());
                demo.panel.find_focus = true;
            }
            None => {}
        }
    }
    ui.spacing_mut().item_spacing.y = 0.0;

    // The sections report; the gallery applies what they report after drawing them. It
    // reads H itself, where the app's actions registry would.
    let (open, exposure_tab) = (demo.panel.open, demo.panel.exposure_tab);
    let peek = ui.input(|i| i.key_down(egui::Key::H)) && !ui.ctx().text_edit_focused();
    let mut pinned_out = Vec::new();
    let mut scrolling_out = Vec::new();
    let (view, gradient) = (demo.scopes.pinned, &demo.scopes.gradient);
    let mut scope_action = None;
    PanelBody::new()
        .pinned(|ui| {
            let tr = |id: &str| crate::tr(ui.ctx(), id);
            let scopes = About {
                description: tr("tool-scopes-description"),
                kind: Some(tr("tool-kind-utility")),
                place: Some(Place::Measures(tr("tool-works-display"))),
                facts: None,
            };
            let out = Section::new("Scopes", open[0])
                .about(scopes)
                .peek(peek)
                .show(ui, |ui| scope_action = gradient.scopes(view).show(ui));
            pinned_out.push((0, "Scopes", out));
            let out = Section::new("Layers", open[1]).peek(peek).show(ui, |_| {});
            pinned_out.push((1, "Layers", out));
        })
        .show(ui, |ui| {
            let tools: [&'static str; 5] = [
                "White balance",
                "Exposure",
                "High dynamic range",
                "Colour grading",
                "Vignette",
            ];
            // A utility with a reset and presets of its own, as the Export tool's header: its
            // reset, its presets button, and its options.
            let out = Section::new("Export", open[7])
                .utility_reset("Reset export")
                .reset(false)
                .utility_presets("Export presets")
                .presets(false)
                .options(false)
                .peek(peek)
                .show(ui, |_| {});
            scrolling_out.push((7, "Export", out));
            // A utility with presets and ＋, Rows Shown, as the Metadata tool's header, with
            // no ↺.
            let rows = vec![Entry::Submenu(Submenu::new(
                "exposure",
                "Exposure",
                vec![
                    Entry::Item(Item::new("aperture", "Aperture").checked(true)),
                    Entry::Item(Item::new("exposure_mode", "Exposure mode").checked(false)),
                ],
            ))];
            Section::new("Metadata", false)
                .rows_shown("Rows Shown")
                .rows_menu(rows)
                .utility_presets("Metadata presets")
                .presets(false)
                .options(false)
                .peek(peek)
                .show(ui, |_| {});
            for (k, title) in tools.into_iter().enumerate() {
                let i = k + 2;
                let mut section = Section::new(title, open[i]).edits().peek(peek);
                if title == "Exposure" {
                    // Its header's tooltip, as the app gives every tool's.
                    let tr = |id: &str| crate::tr(ui.ctx(), id);
                    let facts = [
                        "linear-rgb-scene-referred",
                        "linear-rgb",
                        "linear-rgb-scene-referred",
                    ]
                    .map(|fact| tr(&format!("tool-fact-{fact}")));
                    section = section
                        .tabs(&["Basic", "Advanced"], exposure_tab)
                        .about(About {
                            description: tr("tool-exposure-description"),
                            kind: Some(tr("tool-kind-corrective-and-creative")),
                            place: Some(Place::WorksOn(tr("tool-works-scene"))),
                            facts: Some(facts),
                        });
                }
                let out = section.show(ui, |ui| {
                    if title == "Exposure" {
                        exposure_body(ui, exposure_tab);
                    }
                });
                scrolling_out.push((i, title, out));
            }
        });
    if let Some(action) = scope_action {
        demo.scopes.pinned.apply(action);
        demo.last = format!("Scopes: {action:?}");
    }
    demo.panel.peeking = None;
    for (i, title, out) in pinned_out.into_iter().chain(scrolling_out) {
        for action in out.actions {
            match action {
                SectionAction::Toggle => demo.panel.open[i] = !demo.panel.open[i],
                SectionAction::Tab(tab) => demo.panel.exposure_tab = tab,
                other => demo.last = format!("{title}: {other:?}"),
            }
        }
        if out.peeking {
            demo.panel.peeking = Some(title);
        }
    }
    if let Some(action) = edge.show(page, rect) {
        demo.panel.width = match action {
            PanelEdgeAction::Resize(width) => Some(width),
            PanelEdgeAction::Reset => None,
        };
    }
}

/// Exposure's two tabs, with sample values.
fn exposure_body(ui: &mut Ui, tab: usize) {
    if tab == 0 {
        SliderRow::new("Exposure", 0.42, -4.0..=4.0)
            .decimals(2)
            .unit(EV)
            .show(ui);
        SliderRow::new("Contrast", 12.0, -100.0..=100.0)
            .unit(PERCENT)
            .mark(Mark::Kept)
            .show(ui);
        SliderRow::new("Brightness", 0.0, -100.0..=100.0)
            .unit(PERCENT)
            .show(ui);
    } else {
        // The tab's first row, so no space above it.
        PlainGroup::new("Contrast").first(true).show(ui, |ui| {
            SliderRow::new("Pivot", 18.0, 1.0..=50.0)
                .name("Contrast pivot")
                .decimals(1)
                .unit(PERCENT)
                .no_fill()
                .show(ui);
        });
    }
}

/// The Tools panel's sample state: its width (None for the theme's), its tab, whether tabs
/// show names, which sections are open, Exposure's tab, and which section is peeking.
#[derive(Clone, Debug)]
pub(super) struct PanelDemo {
    pub(super) width: Option<f32>,
    tab: usize,
    tab_names: bool,
    /// Find Tool…'s text while its field shows in the tab bar's place, from ⋮.
    finding: Option<String>,
    /// Whether its field takes the focus this frame, as it opens.
    find_focus: bool,
    open: [bool; 8],
    exposure_tab: usize,
    peeking: Option<&'static str>,
}

impl Default for PanelDemo {
    fn default() -> Self {
        PanelDemo {
            width: None,
            tab: 1,
            tab_names: true,
            finding: None,
            find_focus: false,
            open: [true, false, false, true, false, false, false, false],
            exposure_tab: 0,
            peeking: None,
        }
    }
}
