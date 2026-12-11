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

//! The switch that shows a tab as its sliders or as a graph of them (`docs/gui.md`, Show
//! as): two icon buttons at the tab strip's end, the one the tab shows lit, Sliders first.
//! A tab with one view keeps the switch in place, drawn disabled, its tooltip saying so, so
//! the strip never shifts as tabs are chosen.

use egui::{Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};

use super::IconButton;
use crate::{Icon, translator};

/// How a tab shows what it holds: its sliders, or one graph over them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShownAs {
    #[default]
    Sliders,
    Graph,
}

impl ShownAs {
    /// Each of the views, in the order the switch draws them.
    pub const ALL: [ShownAs; 2] = [ShownAs::Sliders, ShownAs::Graph];

    fn icon(self) -> Icon {
        match self {
            ShownAs::Sliders => Icon::Sliders,
            ShownAs::Graph => Icon::Graph,
        }
    }

    /// The message that names the button for the view.
    fn message(self) -> &'static str {
        match self {
            ShownAs::Sliders => "show-as-sliders",
            ShownAs::Graph => "show-as-graph",
        }
    }
}

/// The side of the icon in each button, in points.
const ICON: f32 = 14.0;

/// The switch, drawn where it is put with [`ShowAs::show`], its width [`ShowAs::width`].
pub struct ShowAs {
    shown: ShownAs,
    enabled: bool,
}

impl ShowAs {
    /// A switch showing `shown` lit, enabled.
    pub fn new(shown: ShownAs) -> Self {
        ShowAs {
            shown,
            enabled: true,
        }
    }

    /// Whether the tab has a second view: while it has none the switch is drawn disabled,
    /// its tooltip "This tab has one view".
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The room the switch takes, in points.
    pub fn width(ui: &Ui) -> f32 {
        let button = IconButton::new(Icon::Sliders, "").icon_size(ICON);
        2.0 * button.side(ui)
    }

    /// Draws the switch at the end of `strip`, its top and bottom, and returns the view
    /// the user chose this frame, if it is not the one shown.
    pub fn show(self, ui: &mut Ui, strip: Rect) -> Option<ShownAs> {
        let words = translator(ui.ctx());
        let width = Self::width(ui);
        let rect = Rect::from_min_max(pos2(strip.right() - width, strip.top()), strip.max);
        let mut chosen = None;
        let group = ui.interact(rect, ui.scope_id().with("show-as"), Sense::hover());
        let name = words.text("show-as");
        group.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, self.enabled, &name));
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.horizontal_centered(|ui| {
                for view in ShownAs::ALL {
                    let view_name = words.text(view.message());
                    let tip = words.text("show-as-one-view");
                    let on = view == self.shown;
                    let mut button = IconButton::new(view.icon(), &view_name)
                        .icon_size(ICON)
                        .toggled(on)
                        .enabled(self.enabled);
                    if !self.enabled {
                        button = button.tip(&tip);
                    }
                    let response = button.show(ui);
                    // A radio button of the group, as a segmented choice's options are.
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::RadioButton, self.enabled, on, &view_name)
                    });
                    if !self.enabled {
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_description(tip.clone());
                        });
                    }
                    if response.clicked() && !on {
                        chosen = Some(view);
                    }
                }
            });
        });
        chosen
    }
}
