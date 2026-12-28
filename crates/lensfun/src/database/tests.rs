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
use super::{Database, ErrorKind};
use crate::lens::LensType;

fn read(files: &[&str]) -> Result<Database, super::Error> {
    Database::from_files(
        files
            .iter()
            .enumerate()
            .map(|(index, source)| (["a.xml", "b.xml", "c.xml"][index], source.as_bytes())),
    )
}

const CAMERA: &str = "<camera><maker>Canon</maker><model>Canon EOS 40D</model><model lang=\"en\">EOS 40D</model>\
    <mount>Canon EF-S</mount><cropfactor>1.622</cropfactor></camera>";

#[test]
fn version_1_and_version_0_are_read_and_others_refused() {
    for header in [
        "<lensdatabase version=\"1\">",
        "<lensdatabase version=\"0\">",
        "<lensdatabase>",
        "<lensdatabase version=\" 1x\">",
    ] {
        let database = read(&[&format!("{header}{CAMERA}</lensdatabase>")]).unwrap();
        assert_eq!(database.cameras().len(), 1, "{header}");
    }
    for (version, header) in [
        (2, "<lensdatabase version=\"2\">"),
        (-1, "<lensdatabase version=\"-1\">"),
    ] {
        let error = read(&[&format!("{header}{CAMERA}</lensdatabase>")]).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Version(version));
        assert_eq!(error.file, "a.xml");
    }
}

#[test]
fn a_refused_file_refuses_the_whole_database() {
    let good = format!("<lensdatabase version=\"1\">{CAMERA}</lensdatabase>");
    let error = read(&[
        &good,
        "<lensdatabase version=\"1\">\n<lens>\n<foo/></lens></lensdatabase>",
    ])
    .unwrap_err();
    assert_eq!(
        (error.file.as_str(), error.line, error.kind.clone()),
        ("b.xml", 3, ErrorKind::UnknownElement("foo".to_owned()))
    );
    assert_eq!(error.to_string(), "b.xml:3:1: Unknown element <foo>!");
}

#[test]
fn a_camera_is_read_with_its_translations() {
    let database = read(&[&format!(
        "<lensdatabase version=\"1\">{CAMERA}</lensdatabase>"
    )])
    .unwrap();
    let camera = &database.cameras()[0];
    assert_eq!(camera.maker.as_ref().unwrap().as_str(), "Canon");
    let model = camera.model.as_ref().unwrap();
    assert_eq!(
        (model.as_str(), model.translations().collect::<Vec<_>>()),
        ("Canon EOS 40D", vec![("en", "EOS 40D")])
    );
    assert_eq!(
        (
            camera.mount.as_deref(),
            camera.crop_factor,
            camera.variant.as_ref()
        ),
        (Some("Canon EF-S"), 1.622, None)
    );
}

#[test]
fn the_language_lasts_for_one_text() {
    // An empty element's language is forgotten at the next `<`, as lensfun forgets it after
    // every text, so the maker after it is the default.
    let source = "<lensdatabase><camera><maker lang=\"de\"/><maker>Canon</maker><model>A</model>\
        <mount>m</mount><cropfactor>1</cropfactor></camera></lensdatabase>";
    let database = read(&[source]).unwrap();
    let maker = database.cameras()[0].maker.as_ref().unwrap();
    assert_eq!((maker.as_str(), maker.translations().count()), ("Canon", 0));
}

#[test]
fn a_lens_takes_lensfun_s_defaults_and_its_numbers() {
    let source = "<lensdatabase><lens><maker>Z</maker><model>Foo</model><mount>A</mount><mount>A</mount>\
        <cropfactor> 1.5mm</cropfactor><aspect-ratio>4:3</aspect-ratio><type>  FishEye_Thoby </type>\
        <focal min=\"8\" max=\"15\"/><aperture value=\"4\"/><center x=\"0.01\" y=\"-0.02\"/></lens>\
        <lens><model>Bar</model><mount>B</mount><cropfactor>1</cropfactor></lens></lensdatabase>";
    let database = read(&[source]).unwrap();
    let [bar, foo] = database.lenses() else {
        panic!("two lenses")
    };
    assert_eq!(
        (bar.lens_type, bar.aspect_ratio, bar.maker.as_ref()),
        (LensType::Rectilinear, 1.5, None)
    );
    assert_eq!(foo.mounts, ["A", "A"]);
    assert_eq!(
        (foo.crop_factor, foo.aspect_ratio, foo.lens_type),
        (1.5, (4.0_f64 / 3.0) as f32, LensType::FisheyeThoby)
    );
    assert_eq!(
        (
            foo.min_focal,
            foo.max_focal,
            foo.min_aperture,
            foo.max_aperture
        ),
        (8.0, 15.0, 4.0, 4.0)
    );
    assert_eq!((foo.center_x, foo.center_y), (0.01, -0.02));
}

#[test]
fn a_calibration_s_terms_are_read_by_their_names() {
    let source = "<lensdatabase><lens><model>Foo 50mm f/2</model><mount>A</mount><cropfactor>1</cropfactor><calibration>\
        <distortion model=\"ptlens\" focal=\"50\" a=\"0.1\" b=\"0.2\" c=\"0.3\"/>\
        <distortion model=\"poly5\" focal=\"35\" k1=\"0.4\" k2=\"0.5\"/>\
        <tca model=\"poly3\" focal=\"50\" br=\"1\" vr=\"2\" cr=\"3\" bb=\"4\" vb=\"5\" cb=\"6\"/>\
        <tca model=\"linear\" focal=\"35\" kr=\"1.001\"/>\
        <vignetting model=\"pa\" focal=\"50\" aperture=\"2\" distance=\"10\" k1=\"-0.1\" k2=\"-0.2\" k3=\"-0.3\"/>\
        <crop focal=\"50\" mode=\"crop_circle\" left=\"0.1\" right=\"0.9\" top=\"0.2\" bottom=\"0.8\"/>\
        <field_of_view focal=\"50\" fov=\"40\"/><real-focal-length focal=\"50\" real-focal=\"49.5\"/>\
        </calibration></lens></lensdatabase>";
    let database = read(&[source]).unwrap();
    let lens = &database.lenses()[0];
    let [ptlens, poly5] = lens.calib_distortion.as_slice() else {
        panic!("two distortions")
    };
    assert_eq!((ptlens.focal, ptlens.terms), (50.0, [0.1, 0.2, 0.3]));
    assert_eq!((poly5.focal, poly5.terms), (35.0, [0.4, 0.5, 0.0]));
    let [poly3, linear] = lens.calib_tca.as_slice() else {
        panic!("two TCAs")
    };
    assert_eq!(poly3.terms, [2.0, 5.0, 3.0, 6.0, 1.0, 4.0]);
    // kb is missing: 1, as lensfun starts it.
    assert_eq!(linear.terms, [1.001, 1.0, 0.0, 0.0, 0.0, 0.0]);
    let vignetting = lens.calib_vignetting[0];
    assert_eq!(
        (vignetting.aperture, vignetting.distance, vignetting.terms),
        (2.0, 10.0, [-0.1, -0.2, -0.3])
    );
    assert_eq!(lens.calib_crop[0].crop, [0.1, 0.9, 0.2, 0.8]);
    assert_eq!(lens.calib_fov[0].field_of_view, 40.0);
    assert_eq!(lens.calib_real_focal[0].real_focal, 49.5);
}

#[test]
fn a_later_entry_equal_to_an_earlier_one_replaces_it() {
    let first = format!("<lensdatabase>{CAMERA}</lensdatabase>");
    let second = "<lensdatabase><camera><maker>canon</maker><model>CANON  EOS 40D </model>\
        <mount>Other</mount><cropfactor>2</cropfactor></camera></lensdatabase>";
    let database = read(&[&first, second]).unwrap();
    let [camera] = database.cameras() else {
        panic!("one camera")
    };
    assert_eq!(
        (camera.mount.as_deref(), camera.crop_factor),
        (Some("Other"), 2.0)
    );
}

#[test]
fn what_lensfun_refuses_is_refused() {
    let cases = [
        (
            "<lensdatabase foo=\"1\"/>",
            "Bad attribute value `foo=1' for element <lensdatabase>!",
        ),
        (
            "<lensdatabase><calibration/></lensdatabase>",
            "Inappropriate context for <calibration>!",
        ),
        (
            "<lensdatabase><maker>a</maker></lensdatabase>",
            "Wrong context for element <a>",
        ),
        (
            "<lensdatabase><camera x=\"1\"/></lensdatabase>",
            "The <camera> element cannot have any attributes!",
        ),
        (
            "<lensdatabase><lens><maker x=\"1\">a</maker></lens></lensdatabase>",
            "Unknown attribute `x' for element <maker>!",
        ),
        (
            "<lensdatabase><lens><type>weird</type></lens></lensdatabase>",
            "Invalid lens type `weird'",
        ),
        (
            "<lensdatabase><lens><calibration><tca model=\"poly5\"/></calibration></lens></lensdatabase>",
            "Bad attribute value `model=poly5' for element <tca>!",
        ),
        (
            "<lensdatabase><lens><model>a</model><cropfactor>1</cropfactor></lens></lensdatabase>",
            "Invalid lens definition (???/a)",
        ),
        (
            "<lensdatabase><camera><maker>a</maker><model>b</model><mount>c</mount></camera></lensdatabase>",
            "Invalid camera definition (a/b)",
        ),
        (
            "<lensdatabase><mount><compat>a</compat></mount></lensdatabase>",
            "Invalid mount definition",
        ),
        (
            "<lensdatabase><field-of-view/></lensdatabase>",
            "Unknown element <field-of-view>!",
        ),
    ];
    for (source, message) in cases {
        let error = read(&[source]).unwrap_err();
        assert_eq!(error.kind.to_string(), message, "{source}");
    }
    let deep = format!("<lensdatabase>{}", "<maker>".repeat(16));
    assert_eq!(
        read(&[&deep]).unwrap_err().kind,
        ErrorKind::TooDeep("maker".to_owned())
    );
    let latin1 = b"<lensdatabase><mount><name>\xe9</name></mount></lensdatabase>";
    let error = Database::from_files([("a.xml", latin1.as_slice())]).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Markup("invalid UTF-8".to_owned()));
}
