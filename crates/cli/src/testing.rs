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
//! `export` apply them, [`apply`] and [`apply_on`], with what they refuse, [`refusal`].

use anyhow::Result;
use apertrust_engine::edit::Edit;
use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::ProcessingTool;
use apertrust_tools::testing::Sample;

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
    set_controls(edit, &sets, image)?;
    set_params(edit, &flags.params, operations, tools)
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
