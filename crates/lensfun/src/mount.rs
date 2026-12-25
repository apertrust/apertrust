// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/mount.cpp and
// include/lensfun/lensfun.h.in)
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! A lens mount, lensfun's `lfMount`, with its check and its comparator.

use crate::strings::{MlStr, lf_strcmp, text};

/// A lens mount: its name and the mounts whose lenses fit it, as `<mount>` gives them at a
/// database's top level.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mount {
    /// `<name>`: the mount's name, with its translations.
    pub name: Option<MlStr>,
    /// `<compat>`: the mounts whose lenses fit this one, in the order read, repeats kept.
    pub compat: Vec<String>,
}

impl Mount {
    /// `lfMount::Check`: a mount needs a name.
    pub(crate) fn check(&self) -> bool {
        self.name.is_some()
    }
}

/// `_lf_mount_compare`: by name.
pub(crate) fn compare(a: &Mount, b: &Mount) -> i32 {
    lf_strcmp(text(a.name.as_ref()), text(b.name.as_ref()))
}
