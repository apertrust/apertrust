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

//! The menus where the system has none to give: Windows, Linux and Android.

use eframe::egui;

use crate::actions::{ActionId, Bound, Registry, State};
use crate::menus::{Lists, Steps};

/// No native menus: the Toolbar's menu button draws [`MENUS`](crate::menus::bar::MENUS)
/// (decision 39). Uninhabited, so [`NativeMenus::install`] always answers None.
#[allow(
    dead_code,
    reason = "the Mac has its own, so only the other platforms read this one"
)]
pub(crate) enum NativeMenus {}

#[allow(
    dead_code,
    reason = "the Mac has its own, so only the other platforms read this one"
)]
impl NativeMenus {
    pub(crate) fn install(_: &egui::Context, _: &Registry) -> Option<NativeMenus> {
        None
    }

    pub(crate) fn chosen(&self, _: &Registry) -> Vec<ActionId> {
        match *self {}
    }

    pub(crate) fn update(
        &mut self,
        _: &egui::Context,
        _: Bound<'_>,
        _: &State,
        _: Lists<'_>,
        _: &Steps,
    ) {
        match *self {}
    }
}
