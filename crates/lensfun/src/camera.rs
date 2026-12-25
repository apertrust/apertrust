// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/camera.cpp and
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

//! A camera, lensfun's `lfCamera`, with its check and its comparator.

use crate::strings::{MlStr, lf_strcmp, text};

/// A camera: its maker, model and variant, its mount and its crop factor, as `<camera>`
/// gives them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Camera {
    /// `<maker>`, with its translations.
    pub maker: Option<MlStr>,
    /// `<model>`, with its translations.
    pub model: Option<MlStr>,
    /// `<variant>`, with its translations, where the database tells two cameras of one
    /// model apart.
    pub variant: Option<MlStr>,
    /// `<mount>`: the camera's mount, the last one read.
    pub mount: Option<String>,
    /// `<cropfactor>`: the camera's crop factor, against a 36 × 24 mm frame.
    pub crop_factor: f32,
}

impl Camera {
    /// `lfCamera::Check`: a camera needs a maker, a model, a mount and a crop factor that
    /// is not 0 or below (a NaN passes, as in lensfun).
    pub(crate) fn check(&self) -> bool {
        let refused = self.maker.is_none()
            || self.model.is_none()
            || self.mount.is_none()
            || self.crop_factor <= 0.0;
        !refused
    }
}

/// `_lf_camera_compare`: by maker, then model, then variant.
pub(crate) fn compare(a: &Camera, b: &Camera) -> i32 {
    let cmp = lf_strcmp(text(a.maker.as_ref()), text(b.maker.as_ref()));
    if cmp != 0 {
        return cmp;
    }
    let cmp = lf_strcmp(text(a.model.as_ref()), text(b.model.as_ref()));
    if cmp != 0 {
        return cmp;
    }
    lf_strcmp(text(a.variant.as_ref()), text(b.variant.as_ref()))
}
