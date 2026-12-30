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

//! What the CLI's tests share across its modules (decision 119): Sample's tools,
//! [`WITH_SAMPLE`], and the `--set` and `--param` flags, [`flags`], applied as `edit` and
//! `export` apply them, [`apply`] and [`apply_on`], with what they refuse, [`refusal`]; and
//! a camera card standing in for a mounted one, [`Card`].

use std::path::{Path, PathBuf};

use anyhow::Result;
use apertrust_engine::edit::Edit;
use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::testing::Sample;
use apertrust_tools::{Base, ProcessingTool};

use crate::set_flags::{SetFlags, read_sets, set_controls, set_params};

pub(crate) const WITH_SAMPLE: &[&dyn ProcessingTool] = &[&Sample];

pub(crate) fn flags(sets: &[&str], params: &[&str]) -> SetFlags {
    SetFlags {
        sets: sets.iter().map(|s| (*s).to_owned()).collect(),
        params: params.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// The edit error under the CLI's context, if that is what failed.
pub(crate) fn refusal(result: Result<()>) -> String {
    format!("{:#}", result.unwrap_err())
}

/// Applies the flags as `edit` and `export` do, on `image`.
pub(crate) fn apply_on(
    edit: &mut Edit,
    flags: &SetFlags,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
) -> Result<()> {
    let sets = read_sets(&flags.sets, tools)?;
    let base = Base::new(operations, image);
    set_controls(edit, &sets, operations, tools, (image, &base))?;
    set_params(edit, &flags.params, operations, tools)
}

/// A camera card of a test's own, `EOS_DIGITAL`, its folder taken for a volume's mount
/// point (`apertrust_library::testing::mount`), with `DCIM/100CANON/IMG.ARW`, which is no
/// raw; removed, and taken for one no more, as it is dropped.
pub(crate) struct Card {
    folder: PathBuf,
    root: PathBuf,
}

impl Card {
    pub(crate) fn new(name: &str) -> Card {
        let folder =
            std::env::temp_dir().join(format!("apertrust-cli-card-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let root = folder.join("EOS_DIGITAL");
        let dcim = root.join("DCIM").join("100CANON");
        std::fs::create_dir_all(&dcim).unwrap();
        std::fs::write(dcim.join("IMG.ARW"), b"not read").unwrap();
        apertrust_library::testing::mount(&root);
        Card { folder, root }
    }

    /// The card's top, its mount point.
    pub(crate) fn top(&self) -> PathBuf {
        self.root.clone()
    }

    /// The card's folder of photos, `DCIM/100CANON`.
    pub(crate) fn photos(&self) -> PathBuf {
        self.root.join("DCIM").join("100CANON")
    }

    /// Its photo, `IMG.ARW`.
    pub(crate) fn photo(&self) -> PathBuf {
        self.photos().join("IMG.ARW")
    }

    /// The names of the files in the folder of photos, in order.
    pub(crate) fn files(&self) -> Vec<String> {
        listed(&self.photos())
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        apertrust_library::testing::unmount(&self.root);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The names of the files in `folder`, in order.
fn listed(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Applies the flags on Sample's photo, `testing::image`, which records no exposure
/// bias.
pub(crate) fn apply(
    edit: &mut Edit,
    flags: &SetFlags,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<()> {
    let image = apertrust_tools::testing::image();
    apply_on(edit, flags, operations, tools, &image)
}
