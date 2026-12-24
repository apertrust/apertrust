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

//! The app's folders on Android (decision 122, step 2): its own, which no flag or variable
//! changes there.

use apertrust_base::folders::Folders;

/// The app's folders: the user data folder its files folder, android-activity's internal
/// data path, and the cache folder `cache` in its no-backup folder, read through JNI
/// ([`Folders::android`]). None, with a warning, where Android gives no files folder: nothing
/// is kept then, as on a desktop with no home folder.
pub(crate) fn folders() -> Option<Folders> {
    let app = super::start::activity()?;
    let Some(files) = app.internal_data_path() else {
        tracing::warn!(target: "settings", "no files folder from Android: nothing kept");
        return None;
    };
    let no_backup = match apertrust_display::android::no_backup_folder(app) {
        Ok(folder) => Some(folder),
        Err(e) => {
            tracing::warn!(target: "settings", "the no-backup folder not read, the cache kept in the files folder: {e}");
            None
        }
    };
    Some(Folders::android(files, no_backup.as_deref()))
}
