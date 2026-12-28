// apertrust-lensfun, a Rust port of the lensfun library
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
//! The reader over the database Apertrust ships, `data/lensfun/`: darktable 5.8.0's
//! package's version 1 snapshot, 56 XML files (`docs/ports/lens-lensfun.md`, The database).
//! The counts, the entries and their order below are lensfun 0.3.4's own for these files,
//! as `lfDatabase::Load` reads them.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Instant;

use apertrust_lensfun::{Database, Lens, LensType, TcaModel, VignettingModel};

/// Each XML file of `data/lensfun/`, by name, in name order, with its bytes.
fn files() -> Vec<(String, Vec<u8>)> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/lensfun");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".xml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| (name.clone(), std::fs::read(folder.join(&name)).unwrap()))
        .collect()
}

fn read(files: &[(String, Vec<u8>)]) -> Database {
    Database::from_files(
        files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice())),
    )
    .unwrap()
}

static DATABASE: LazyLock<Database> = LazyLock::new(|| read(&files()));

fn lens(model: &str) -> &'static Lens {
    DATABASE
        .lenses()
        .iter()
        .find(|lens| lens.model.as_ref().unwrap().as_str() == model)
        .unwrap()
}

#[test]
fn every_file_reads_and_the_whole_database_counts_as_lensfun_s() {
    let files = files();
    assert_eq!(files.len(), 56);
    for (name, bytes) in &files {
        if let Err(error) = Database::from_files([(name.as_str(), bytes.as_slice())]) {
            panic!("{error}");
        }
    }
    let start = Instant::now();
    let database = read(&files);
    eprintln!(
        "read {} files in {:.1} ms",
        files.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(database.mounts().len(), 52);
    assert_eq!(database.cameras().len(), 1_062);
    assert_eq!(database.lenses().len(), 1_582);
}

#[test]
fn a_mount_reads_as_its_xml() {
    // slr-canon.xml, lines 12 to 20.
    let mount = DATABASE
        .mounts()
        .iter()
        .find(|mount| mount.name.as_ref().unwrap().as_str() == "Canon EF")
        .unwrap();
    assert_eq!(
        mount.compat,
        ["M42", "M39/1", "DKL", "T2", "Tamron Adaptall", "Generic"]
    );
}

#[test]
fn a_camera_reads_as_its_xml() {
    // slr-canon.xml, lines 683 to 689.
    let camera = DATABASE
        .cameras()
        .iter()
        .find(|camera| camera.model.as_ref().unwrap().as_str() == "Canon EOS 40D")
        .unwrap();
    assert_eq!(camera.maker.as_ref().unwrap().as_str(), "Canon");
    assert_eq!(
        camera
            .model
            .as_ref()
            .unwrap()
            .translations()
            .collect::<Vec<_>>(),
        [("en", "EOS 40D")]
    );
    assert_eq!(camera.variant, None);
    assert_eq!(camera.mount.as_deref(), Some("Canon EF-S"));
    assert_eq!(camera.crop_factor, 1.622);
}

#[test]
fn a_lens_reads_as_its_xml() {
    // slr-canon.xml, lines 4007 to 4039: no <focal> or <aperture>, so the name gives
    // 100 mm and f/2.8, and the vignetting's apertures the maximum, f/32.
    let lens = lens("Canon EF 100mm f/2.8 Macro USM");
    assert_eq!(lens.maker.as_ref().unwrap().as_str(), "Canon");
    assert_eq!(lens.mounts, ["Canon EF"]);
    assert_eq!(
        (lens.crop_factor, lens.aspect_ratio, lens.lens_type),
        (1.0, 1.5, LensType::Rectilinear)
    );
    assert_eq!(
        (
            lens.min_focal,
            lens.max_focal,
            lens.min_aperture,
            lens.max_aperture
        ),
        (100.0, 100.0, 2.8, 32.0)
    );
    assert_eq!((lens.center_x, lens.center_y), (0.0, 0.0));

    let [distortion] = lens.calib_distortion.as_slice() else {
        panic!("one distortion")
    };
    assert_eq!(
        (distortion.focal, distortion.terms),
        (100.0, [-0.00126, 0.00429, -0.00887])
    );
    let [tca] = lens.calib_tca.as_slice() else {
        panic!("one TCA")
    };
    assert_eq!(tca.model, TcaModel::Poly3);
    assert_eq!(
        tca.terms,
        [
            1.000_348_2,
            0.999_885_5,
            0.0,
            0.0,
            -0.000_031_6,
            0.000_029_9
        ]
    );
    assert_eq!(lens.calib_vignetting.len(), 20);
    let first = lens.calib_vignetting[0];
    assert_eq!(first.model, VignettingModel::Pa);
    assert_eq!(
        (first.focal, first.aperture, first.distance),
        (100.0, 2.8, 0.31)
    );
    assert_eq!(first.terms, [-0.1368, -0.5887, 0.4243]);
    let last = lens.calib_vignetting[19];
    assert_eq!(
        (last.aperture, last.distance, last.terms),
        (32.0, 1000.0, [-0.0442, -0.1356, 0.1146])
    );
    assert!(
        lens.calib_crop.is_empty() && lens.calib_fov.is_empty() && lens.calib_real_focal.is_empty()
    );
}

#[test]
fn the_lists_are_in_lensfun_s_order() {
    let name =
        |string: &Option<apertrust_lensfun::MlStr>| string.as_ref().unwrap().as_str().to_owned();
    let mounts = DATABASE.mounts();
    assert_eq!(name(&mounts[0].name), "4/3 System");
    assert_eq!(name(&mounts[1].name), "C");
    assert_eq!(name(&mounts[51].name), "Tamron Adaptall");
    let cameras = DATABASE.cameras();
    assert_eq!(
        (name(&cameras[0].maker), name(&cameras[0].model)),
        ("AEE DV".to_owned(), "AEE DV".to_owned())
    );
    assert_eq!(
        (name(&cameras[1_061].maker), name(&cameras[1_061].model)),
        ("YI Technology".to_owned(), "M1".to_owned())
    );
    let lenses = DATABASE.lenses();
    assert_eq!(name(&lenses[0].model), "7Artisans 18mm f/5.6 Full Frame");
    assert_eq!(name(&lenses[1_581].model), "Zenitar MC 16mm f/2.8");
    // One model at two crop factors: the two entries side by side, the smaller first.
    let model = "Canon EF 100-400mm f/4.5-5.6L IS II USM";
    assert_eq!(
        (name(&lenses[20].model), lenses[20].crop_factor),
        (model.to_owned(), 1.0)
    );
    assert_eq!(
        (name(&lenses[21].model), lenses[21].crop_factor),
        (model.to_owned(), 1.613)
    );
}

#[test]
fn the_order_of_the_files_changes_nothing_in_this_snapshot() {
    // lensfun reads a folder in the order the file system lists it. No entry of this
    // snapshot equals another, so no order replaces one, and the lists come out the same.
    let mut files = files();
    files.reverse();
    let reversed = read(&files);
    assert_eq!(reversed.mounts(), DATABASE.mounts());
    assert_eq!(reversed.cameras(), DATABASE.cameras());
    assert_eq!(reversed.lenses(), DATABASE.lenses());
}
