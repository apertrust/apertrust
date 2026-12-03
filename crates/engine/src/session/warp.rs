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

//! The warp interpolator setting, `processing.warp_interpolator` (decision 123): the
//! session holds the client's choice, from its start ([`super::ViewOptions`]) and each
//! [`Command::WarpInterpolator`] after it, and puts it in every plan's image context: the
//! open photo's as its metadata and its decode arrive, which its viewport, its exports,
//! its rendered thumbnail and its stills plan with, and an export's for the photos it
//! decodes itself.
//!
//! [`Command::WarpInterpolator`]: super::Command::WarpInterpolator

use apertrust_base::settings::Choice;
use apertrust_plugin::WarpInterpolator;

use super::Engine;
use crate::settings::registry::PROCESSING_WARP_INTERPOLATOR;

impl Engine {
    /// [`Command::WarpInterpolator`]: `choice` for every plan from now on, the open
    /// photo's image context taking it at once. Returns whether it changed with a photo
    /// open, whose frame then renders again, re-planned.
    ///
    /// [`Command::WarpInterpolator`]: super::Command::WarpInterpolator
    pub(super) fn set_warp_interpolator(&mut self, choice: WarpInterpolator) -> bool {
        if self.warp_interpolator == choice {
            return false;
        }
        let (id, name) = (PROCESSING_WARP_INTERPOLATOR.id, choice.id());
        tracing::debug!(target: "settings", "{id}: {name}, from the client");
        self.warp_interpolator = choice;
        let Some(open) = &mut self.open else {
            return false;
        };
        open.image.warp_interpolator = choice;
        open.photo.image.warp_interpolator = choice;
        true
    }
}
