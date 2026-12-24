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

//! The intents' URIs, read through `apertrust-display`, and the paths they map to
//! (`android_logic::opened`) opened (decision 122, step 6).

use std::path::PathBuf;
use std::sync::OnceLock;

use eframe::egui;
use egui_winit::winit::platform::android::activity::AndroidApp;

use super::{files, picking};
use crate::platform::android_logic::opened::{self, Viewed};

/// The main window's context, woken to say a URI refused.
static WAKE: OnceLock<egui::Context> = OnceLock::new();

/// Opens what the intent the app started with asks for, then what each new intent asks
/// for as it comes. Once, as the main window's context is made, before the app is: the
/// start's file is then among the files it opens first.
pub(crate) fn receive(app: &AndroidApp, ctx: &egui::Context) {
    let _ = WAKE.set(ctx.clone());
    match apertrust_display::android::intent_viewed(app) {
        Ok(Some(uri)) => open(app, &uri),
        Ok(None) => {}
        Err(e) => tracing::warn!(target: "control", "the start's intent not read: {e}"),
    }
    let running = app.clone();
    apertrust_display::android::on_viewed(move |uri| open(&running, &uri));
}

/// Opens the file at `uri` as a drop of it would, where it maps to a path, or says it
/// refused. Without All files access nothing opens, as the start window says.
fn open(app: &AndroidApp, uri: &str) {
    files::check();
    if !files::allowed() {
        tracing::warn!(target: "control", "{uri}: not opened without All files access");
        return;
    }
    let path = path(app, uri);
    tracing::debug!(target: "control", "viewed {uri}: {path:?}");
    match path {
        Some(path) => apertrust_display::give_opened_files(vec![path]),
        None => {
            picking::refuse();
            if let Some(ctx) = WAKE.get() {
                ctx.request_repaint();
            }
        }
    }
}

/// The path `uri` maps to (`opened::viewed`), a content URI's asked of its provider.
fn path(app: &AndroidApp, uri: &str) -> Option<PathBuf> {
    match opened::viewed(uri, &picking::primary_storage())? {
        Viewed::Path(path) => Some(path),
        Viewed::Asked(asked) => match apertrust_display::android::data_path(app, &asked) {
            Ok(path) => opened::shared(&path?),
            Err(e) => {
                tracing::debug!(target: "control", "{asked}: its provider gives no path: {e}");
                None
            }
        },
    }
}
