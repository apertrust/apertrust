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

//! The Lensfun method's searches of lensfun's database, kept across setups (decision
//! 171): the first camera a maker and a model find, and the lenses a name finds on a
//! camera, as darktable searches them with lensfun's default flags. A values report, a
//! plan, each question the planner asks of the geometry and each resolve of the
//! defaults search the same names again, and each search scans the whole database, 0.2
//! to 0.6 ms on the M4. A repeat takes what the first found: the same entries of the
//! same database, so a setup is bit for bit what it is with every search run anew.
//!
//! Each search is kept by every argument it reads. A database is one that lives for the
//! run (`&'static`), named by its address, as is a camera of it: such a database is
//! never freed, so its address names it, and its entries never change.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use apertrust_lensfun::{Camera, Database, Found, Lens, Search};

/// How many of each search are kept: the open photo's camera and lens by its EXIF's
/// names and by the stored ones, another photo's in an export beside it, with room.
const KEPT: usize = 8;

/// An entry that lives for the run, compared by its address.
#[derive(Debug)]
struct At<T: 'static>(&'static T);

impl<T> Clone for At<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for At<T> {}

impl<T> PartialEq for At<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

/// What one search found, by its arguments, the latest used last, and how many it keeps.
pub(super) struct Kept<K, V>(Mutex<Vec<(K, V)>>, usize);

impl<K: PartialEq, V: Clone> Kept<K, V> {
    /// None kept, keeping [`KEPT`].
    pub(super) const fn new() -> Self {
        Self::holding(KEPT)
    }

    /// None kept, keeping `most`.
    pub(super) const fn holding(most: usize) -> Self {
        Self(Mutex::new(Vec::new()), most)
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(K, V)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `search` finds for `key`, kept or searched now, outside the lock, and kept,
    /// now the latest used, the oldest of more than it keeps dropped.
    pub(super) fn get(&self, key: K, search: impl FnOnce(&K) -> V) -> V {
        if let Some(value) = self.take(&key) {
            return value;
        }
        let value = search(&key);
        // Another thread may have kept the same search meanwhile: its result stays.
        if let Some(value) = self.take(&key) {
            return value;
        }
        let mut kept = self.lock();
        if kept.len() == self.1 {
            kept.remove(0);
        }
        kept.push((key, value.clone()));
        value
    }

    /// What is kept for `key`, now the latest used, searching nothing.
    pub(super) fn take(&self, key: &K) -> Option<V> {
        let mut kept = self.lock();
        let at = kept.iter().position(|(kept, _)| kept == key)?;
        let entry = kept.remove(at);
        let value = entry.1.clone();
        kept.push(entry);
        Some(value)
    }
}

/// The arguments of a camera's search: the database, the maker and the model.
type CameraKey = (At<Database>, Option<String>, Option<String>);

/// The arguments of a lens's search: the database, the camera and the lens's name.
type LensKey = (At<Database>, Option<At<Camera>>, Option<String>);

/// The cameras' searches kept for every caller.
static CAMERAS: Kept<CameraKey, Option<&'static Camera>> = Kept::new();

/// The lenses' searches kept for every caller.
static LENSES: Kept<LensKey, Arc<[Found<'static, Lens>]>> = Kept::new();

/// The first camera `FindCamerasExt(maker, model, 0)` finds in `database`, kept.
pub fn camera(
    database: &'static Database,
    maker: Option<&str>,
    model: Option<&str>,
) -> Option<&'static Camera> {
    camera_in(&CAMERAS, database, maker, model)
}

/// Every lens `FindLenses(camera, NULL, lens, 0)` finds in `database`, best first, kept.
pub fn lenses(
    database: &'static Database,
    camera: Option<&'static Camera>,
    lens: Option<&str>,
) -> Arc<[Found<'static, Lens>]> {
    lenses_in(&LENSES, database, camera, lens)
}

/// [`camera`], kept in `kept`.
fn camera_in(
    kept: &Kept<CameraKey, Option<&'static Camera>>,
    database: &'static Database,
    maker: Option<&str>,
    model: Option<&str>,
) -> Option<&'static Camera> {
    let key = (
        At(database),
        maker.map(str::to_owned),
        model.map(str::to_owned),
    );
    kept.get(key, |(database, maker, model)| {
        let found =
            (database.0).find_cameras_ext(maker.as_deref(), model.as_deref(), Search::DEFAULT);
        found.first().map(|found| found.entry)
    })
}

/// [`lenses`], kept in `kept`.
fn lenses_in(
    kept: &Kept<LensKey, Arc<[Found<'static, Lens>]>>,
    database: &'static Database,
    camera: Option<&'static Camera>,
    lens: Option<&str>,
) -> Arc<[Found<'static, Lens>]> {
    let key = (At(database), camera.map(At), lens.map(str::to_owned));
    kept.get(key, |(database, camera, lens)| {
        let camera = camera.map(|camera| camera.0);
        (database.0)
            .find_lenses(camera, None, lens.as_deref(), Search::DEFAULT)
            .into()
    })
}

#[cfg(test)]
mod tests;
