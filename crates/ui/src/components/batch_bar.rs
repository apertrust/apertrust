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

//! The batch bar, Select mode's in Touch mode (decision 94; `docs/gui.md`, Touch mode's
//! layout): a bar as high as the viewer bar, across the Viewer's bottom, holding how many
//! photos are selected at its start, then a button for each entry the caller gives, the
//! actions a thumbnail's menu offers for several photos, a submenu's opening its menu
//! through the popup service, and Done at its end, which leaves Select mode, keeping its room
//! where the entries do not all fit. It knows no photos and runs nothing: it reports the
//! item chosen and Done.

use egui::accesskit::Live;
use egui::{Align, Layout, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, vec2};

use super::{ToolButton, pull_down};
use crate::i18n::Args;
use crate::popup::Entry;
use crate::{theme, tr, translator};

/// What was done on the batch bar this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchBarOutput {
    /// The id of the item chosen, on its button or in a submenu's menu.
    pub chosen: Option<String>,
    /// Done was pressed: Select mode ends, the selection kept.
    pub done: bool,
}

/// The batch bar for `selected` photos, its buttons `entries`: an item a button that
/// chooses it, a submenu a button that opens its menu; lines and headings are left out, and
/// so are the entries that do not fit before Done, the last first.
pub struct BatchBar<'a> {
    selected: usize,
    entries: &'a [Entry],
}

impl<'a> BatchBar<'a> {
    pub fn new(selected: usize, entries: &'a [Entry]) -> Self {
        BatchBar { selected, entries }
    }

    /// Its height: the viewer bar's, `sizes.bar`.
    pub fn height(ctx: &egui::Context) -> f32 {
        theme(ctx).sizes.bar
    }

    /// Draws it across the room `ui` gives, the separator along its top, towards the photo.
    pub fn show(self, ui: &mut Ui) -> BatchBarOutput {
        let t = theme(ui.ctx());
        let ctx = ui.ctx().clone();
        let (bar, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), Self::height(&ctx)),
            Sense::hover(),
        );
        let name = tr(&ctx, "batch-bar");
        response.widget_info(|| WidgetInfo::labeled(Role::Toolbar, true, &name));
        ctx.accesskit_node_builder(response.id, |_| {});
        ui.painter().rect_filled(bar, 0.0, t.colors.surface);
        ui.painter().hline(
            bar.x_range(),
            bar.top() + t.shape.separator_width / 2.0,
            Stroke::new(t.shape.separator_width, t.colors.separator),
        );
        let inner = bar.shrink2(vec2(t.spacing.m, 0.0));
        let build = UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center))
            .accessibility_parent(response.id);
        let ui = &mut ui.new_child(build);
        ui.spacing_mut().item_spacing.x = t.spacing.xxs;
        count(ui, response.id.with("count"), self.selected);
        ui.add_space(t.spacing.m);
        let mut output = BatchBarOutput::default();
        // Done keeps its room at the bar's far end: the entries that do not fit before it
        // are left out, the last first.
        let done = tr(&ctx, "batch-bar-done");
        let done_width = ToolButton::new(&done).width(ui);
        let gap = ui.spacing().item_spacing.x;
        for entry in self.entries {
            let text = match entry {
                Entry::Item(item) => &item.text,
                Entry::Submenu(submenu) => &submenu.text,
                Entry::Separator | Entry::Heading(_) | Entry::Group(_) => continue,
            };
            if ToolButton::new(text).width(ui) + gap + done_width > ui.available_width() {
                break;
            }
            let chosen = match entry {
                Entry::Item(item) => {
                    let mut button = ToolButton::new(&item.text).enabled(item.enabled);
                    if let Some(tip) = &item.tip {
                        button = button.tip(tip);
                    }
                    button.show(ui).clicked().then(|| item.id.clone())
                }
                Entry::Submenu(submenu) => {
                    let enabled = submenu.entries.iter().any(|entry| match entry {
                        Entry::Item(item) => item.enabled,
                        Entry::Submenu(_) => true,
                        Entry::Separator | Entry::Heading(_) | Entry::Group(_) => false,
                    });
                    let button = ToolButton::new(&submenu.text).enabled(enabled).show(ui);
                    pull_down(ui, &button, &submenu.text, || submenu.entries.clone())
                }
                Entry::Separator | Entry::Heading(_) | Entry::Group(_) => None,
            };
            output.chosen = output.chosen.or(chosen);
        }
        // Done at the bar's far end.
        ui.add_space((ui.available_width() - done_width).max(0.0));
        output.done = ToolButton::new(&done).show(ui).clicked();
        output
    }
}

/// How many photos are selected, "3 selected", in the small text in `text_secondary`; to
/// screen readers a label, `id`, polite as it changes, as the browser bar's count is.
fn count(ui: &mut Ui, id: egui::Id, selected: usize) {
    let t = theme(ui.ctx());
    let mut args = Args::new();
    args.set("selected", selected);
    let said = translator(ui.ctx()).text_with("batch-bar-count", Some(&args));
    let galley = ui.painter().layout_no_wrap(
        said.clone(),
        egui::FontId::proportional(t.text.small),
        t.colors.text_secondary,
    );
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter()
        .galley(rect.min, galley, t.colors.text_secondary);
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}
