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

//! A photo with its metadata, as the Info and Metadata tools read it.

use std::path::PathBuf;

use apertrust_engine::session::library::DateTime;
use apertrust_engine::session::{Exif, Photo};

pub(crate) const FOLDER: &str = "/Users/ana/Pictures/2026-07 Lisbon";

/// A photo from the Lisbon folder whose EXIF records what the tool shows at first, a
/// location among it.
pub(crate) fn photo() -> Photo {
    let mut image = apertrust_tools::testing::image();
    if let Some(camera) = &mut image.camera {
        camera.iso = 200.0;
        camera.make = "Ricoh".to_owned();
        camera.alias = "GR IV".to_owned();
    }
    let exif = Exif {
        make_written: Some("RICOH IMAGING COMPANY, LTD.".to_owned()),
        model_written: Some("RICOH GR IV".to_owned()),
        taken: Some(DateTime {
            year: 2026,
            month: 7,
            day: 4,
            hour: 8,
            minute: 10,
            second: 1,
            millisecond: 120,
            offset_minutes: Some(60),
        }),
        exposure_time: Some(1.0 / 500.0),
        aperture: Some(5.6),
        focal_length: Some(18.3),
        exposure_bias: Some(-1.0 / 3.0),
        exposure_program: Some(3),
        metering_mode: Some(5),
        flash: Some(16),
        lens: Some("GR Lens 18.3mm F2.8".to_owned()),
        focal_length_35mm: Some(28.0),
        latitude: Some(38.71),
        longitude: Some(-9.13),
        elevation: Some(54.0),
        ..Exif::default()
    };
    Photo {
        path: PathBuf::from(format!("{FOLDER}/R0001225.DNG")),
        open: 1,
        camera: "Ricoh GR IV".to_owned(),
        width: 6000,
        height: 4000,
        view_only: None,
        exposure_time: exif.exposure_time,
        aperture: exif.aperture,
        focal_length: exif.focal_length,
        exif: Box::new(exif),
        format: "DNG".to_owned(),
        file_size: 32_400_000,
        sensor: [6064, 4040],
        image: Box::new(image),
    }
}

/// The twelve photos, each by its path.
pub(crate) fn twelve_paths() -> Vec<PathBuf> {
    (0..12)
        .map(|n| PathBuf::from(format!("{FOLDER}/R00012{n:02}.DNG")))
        .collect()
}
