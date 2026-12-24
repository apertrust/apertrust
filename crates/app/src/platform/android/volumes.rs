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

//! Import's sources on Android (decision 122, step 3): the storage volumes Android reports,
//! `StorageManager.getStorageVolumes()`, in place of the mounts the library lists on the
//! desktop, which on Android are the system's own. Each is a place of Import's Source as a
//! desktop's volume is: a removable one holding `DCIM` at its top a card, whose `DCIM` is
//! chosen, as the desktop's card rule has it; another removable one a drive; the tablet's
//! own shared storage a drive that is not removable, never a card, though it holds the
//! camera's `DCIM`.

use std::sync::mpsc::{Receiver, sync_channel};

use apertrust_engine::session::library::Volume;
use apertrust_library::import::source::card_at;

/// The volumes Android reports, read on a thread of their own, since a card's `DCIM` is
/// looked for on it: sent once on the receiver, none where they cannot be read, with a
/// warning.
pub(crate) fn listed() -> Receiver<Vec<Volume>> {
    let (sent, listed) = sync_channel(1);
    let reading = std::thread::Builder::new()
        .name("android volumes".to_owned())
        .spawn(move || {
            let _ = sent.send(volumes());
        });
    if let Err(e) = reading {
        tracing::warn!("the volumes Android reports not listed: {e}");
    }
    listed
}

/// The volumes Android reports, as Import's Source takes them.
fn volumes() -> Vec<Volume> {
    let Some(app) = super::start::activity() else {
        return Vec::new();
    };
    let reported = match apertrust_display::android::storage_volumes(app) {
        Ok(reported) => reported,
        Err(e) => {
            tracing::warn!("the volumes Android reports not read: {e}");
            return Vec::new();
        }
    };
    let volumes: Vec<Volume> = reported
        .into_iter()
        .map(|volume| {
            let card = !volume.primary
                && volume.removable
                && card_at(&volume.directory, &volume.directory).is_some();
            Volume {
                name: volume.description,
                mount_point: volume.directory,
                card,
                removable: volume.removable,
                available: 0,
                total: 0,
                id: None,
            }
        })
        .collect();
    tracing::debug!(target: "control", "the volumes Android reports: {volumes:?}");
    volumes
}
