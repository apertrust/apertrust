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

//! The Lensfun method's database (decision 165; `docs/ports/lens-lensfun.md`, The
//! database): lensfun's database read once from the `lensfun/` folder of the package's
//! resources (`apertrust_base::folders::resources`), the repository's `data/lensfun/` for a
//! build run from it, each file checked against the SHA-256 the build holds ([`FILES`]),
//! then read by `apertrust_lensfun::Database::from_files`.
//!
//! Only the files the table lists are read, in its order; no system database, lensfun
//! update folder or person's lensfun folder is. A file missing or changed makes the whole
//! database [`Unavailable`], naming the file, so one build renders an edit the same on
//! every computer. [`defaults`] searches it as darktable's `reload_defaults` does, and
//! [`commit`] as `_commit_params_lf` does, for the render in either mode, [`prepare`],
//! which gives its notes with it (`notes`, decision 171). Its tool's lists of cameras and
//! lenses, and what a choice of one writes, are [`text_choices_with`] and
//! [`text_chosen_with`] (`choices`, decision 171).

mod choices;
pub mod defaults;
mod kept;
mod notes;
pub mod rim;
mod setup;

pub use choices::{text_choices_with, text_chosen_with};
pub use notes::NOTES;
pub use setup::{
    Committed, MODIFIER_FLOATS, Table, commit, corrections_done_with, geometry, pipe_size, prepare,
    prepare_with, run_setup, shading_overcorrected_with,
};

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use apertrust_lensfun::{Camera, Database, Lens};
use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/lensfun_files.rs"));

/// The database's folder in the resources folder.
pub const FOLDER: &str = "lensfun";

/// Why lensfun's database is unavailable, as the tool, the CLI and the MCP server say it,
/// in the Lensfun method's note `database_unavailable` (decision 171).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unavailable {
    /// No resources folder was found.
    #[error("lensfun's database is unavailable: {0}")]
    Resources(String),
    /// A file the build lists cannot be read, as where it is missing.
    #[error("lensfun's database is unavailable: cannot read its file {file} in {}: {reason}", folder.display())]
    Missing {
        file: &'static str,
        folder: PathBuf,
        reason: String,
    },
    /// A file the build lists is not the one it was built with.
    #[error(
        "lensfun's database is unavailable: its file {file} in {} has changed: its SHA-256 is {found}, this build's {expected}",
        folder.display()
    )]
    Changed {
        file: &'static str,
        folder: PathBuf,
        found: String,
        expected: &'static str,
    },
    /// The reader refused the files, naming the file, its line and its column.
    #[error("lensfun's database is unavailable: {0}")]
    Refused(String),
}

impl Unavailable {
    /// The file of the database that is missing or changed, if one is.
    pub fn file(&self) -> Option<&'static str> {
        match self {
            Unavailable::Missing { file, .. } | Unavailable::Changed { file, .. } => Some(file),
            Unavailable::Resources(_) | Unavailable::Refused(_) => None,
        }
    }
}

/// lensfun's database, read on first use and shared from then on, or why it is
/// unavailable, which stays so for the run.
///
/// # Errors
///
/// No resources folder, or a file of [`FILES`] missing, changed or refused.
pub fn database() -> Result<&'static Database, &'static Unavailable> {
    static DATABASE: OnceLock<Result<Database, Unavailable>> = OnceLock::new();
    DATABASE
        .get_or_init(|| {
            let resources = apertrust_base::folders::resources()
                .map_err(|error| Unavailable::Resources(error.to_string()))?;
            read(&resources.join(FOLDER), FILES)
        })
        .as_ref()
}

/// The database of the `files` listed, each by name with its SHA-256 in lower-case hex,
/// read from `folder` in their order and checked before any is parsed.
fn read(folder: &Path, files: &[(&'static str, &'static str)]) -> Result<Database, Unavailable> {
    let mut read = Vec::with_capacity(files.len());
    for &(file, expected) in files {
        let bytes = std::fs::read(folder.join(file)).map_err(|error| Unavailable::Missing {
            file,
            folder: folder.to_owned(),
            reason: error.to_string(),
        })?;
        let found = sha256(&bytes);
        if found != expected {
            return Err(Unavailable::Changed {
                file,
                folder: folder.to_owned(),
                found,
                expected,
            });
        }
        read.push((file, bytes));
    }
    let files = read.iter().map(|(file, bytes)| (*file, bytes.as_slice()));
    Database::from_files(files).map_err(|error| Unavailable::Refused(error.to_string()))
}

/// The camera darktable takes for the stored name `camera`, the first that
/// `FindCamerasExt(NULL, camera, 0)` finds by the model alone, as `_commit_params_lf` and
/// the GUI's `gui_update` search it, the search kept (`kept`); none for an empty name.
pub fn stored_camera(database: &'static Database, camera: &str) -> Option<&'static Camera> {
    if camera.is_empty() {
        return None;
    }
    kept::camera(database, None, Some(camera))
}

/// The lens darktable takes for the stored names: the first `FindLenses(camera, NULL, lens,
/// 0)` finds on the camera [`stored_camera`] finds, or on every mount without one, as
/// `_get_autoscale_lf` searches it, the search kept (`kept`); none for an empty name or
/// where nothing matches.
pub fn stored_lens(
    database: &'static Database,
    camera: Option<&'static Camera>,
    lens: &str,
) -> Option<&'static Lens> {
    if lens.is_empty() {
        return None;
    }
    kept::lenses(database, camera, Some(lens))
        .first()
        .map(|found| found.entry)
}

/// The SHA-256 of `bytes` in lower-case hex, as the build writes it.
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests;
