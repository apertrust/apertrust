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

//! The display transform's generation (decision 26; `docs/gui.md`, Display colour): the app
//! converts every image egui uploads to the display's profile as it is uploaded, so a cache
//! of textures folds the generation into its keys and uploads again when it changes. The
//! design system sees only the number, never the transform.

use egui::Id;

/// Sets the generation of the transform `ctx`'s window converts with, one more for each
/// profile swapped in.
pub fn set_display_generation(ctx: &egui::Context, generation: u64) {
    ctx.data_mut(|data| data.insert_temp(id(), generation));
}

/// The generation of the transform `ctx`'s window converts with; 0 until one is set.
pub fn display_generation(ctx: &egui::Context) -> u64 {
    ctx.data(|data| data.get_temp::<u64>(id()))
        .unwrap_or_default()
}

fn id() -> Id {
    Id::unique("apertrust-ui display generation")
}
