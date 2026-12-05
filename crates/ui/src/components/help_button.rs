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

//! Help at a footer's start, Settings' and the Import sheet's (decision 97; `docs/gui.md`,
//! Help and the Apertrust Guide): an [`IconButton`], the round ?, Help its name and its
//! tooltip. The caller opens the Apertrust Guide's page of the place it is in. Where Help
//! cannot run it is drawn disabled, saying why in its tooltip and, to screen readers, in its
//! description.

use egui::Ui;

use super::IconButton;
use crate::{Icon, theme, tr};

pub struct HelpButton<'a> {
    why_not: Option<&'a str>,
}

impl<'a> HelpButton<'a> {
    /// Help, drawn disabled where `why_not` says why it cannot run, translated.
    pub fn new(why_not: Option<&'a str>) -> Self {
        HelpButton { why_not }
    }

    /// Draws it; whether it was pressed.
    pub fn show(self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let name = tr(&ctx, "help");
        let button = IconButton::new(Icon::Help, &name).enabled(self.why_not.is_none());
        // A target in Touch mode, as a dialog's buttons beside it (decision 94).
        let side = theme(&ctx).sizes.target_of(button.side(ui));
        let mut button = button.size(side);
        if let Some(why) = self.why_not {
            button = button.tip(why);
        }
        let pressed = button.show(ui);
        if let Some(why) = self.why_not {
            ctx.accesskit_node_builder(pressed.id, |node| node.set_description(why));
        }
        pressed.clicked()
    }
}
