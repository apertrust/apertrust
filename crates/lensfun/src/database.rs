// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/database.cpp)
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

//! lensfun's database and its reader: `lfDatabase::Load` and the element handlers of
//! `database.cpp`, `_xml_start_element`, `_xml_end_element` and `_xml_text`, restated one
//! to one over [`crate::markup`].

use std::fmt;

use crate::atof::{atof, atoi};
use crate::camera::{self, Camera};
use crate::lens::{
    self, CalibCrop, CalibDistortion, CalibFov, CalibRealFocal, CalibTca, CalibVignetting,
    CropMode, DistortionModel, Lens, LensType, TcaModel, VignettingModel,
};
use crate::markup::{self, Attribute, Handler};
use crate::mount::{self, Mount};
use crate::sorted::insert_unique;
use crate::strings::{MlStr, lf_strcmp};
use crate::{MAX_DATABASE_VERSION, MIN_DATABASE_VERSION};

/// lensfun's database: its mounts, cameras and lenses, each list in lensfun's order.
#[derive(Clone, Debug, Default)]
pub struct Database {
    mounts: Vec<Mount>,
    cameras: Vec<Camera>,
    lenses: Vec<Lens>,
}

impl Database {
    /// Reads a database from its files, each given by its name and its bytes, in the order
    /// given, as `lfDatabase::Load(filename)` reads one file after another into one
    /// database: an entry equal to one read before replaces it. The name only names a file
    /// in an error.
    ///
    /// # Errors
    ///
    /// The first file lensfun would refuse, with where and why: one that is not UTF-8 or not
    /// well-formed, of a database version other than 0 or 1, with an element, an attribute
    /// or a value lensfun does not know, or an entry its check refuses. lensfun keeps a
    /// refused file's entries before the error and goes on with the next file; this reader
    /// refuses the whole database instead. A file cut off inside an element is not refused,
    /// as lensfun, which never ends its parse, does not refuse it: its entries before the
    /// cut are read. The hashes Apertrust holds (planned) are what refuse such a copy.
    pub fn from_files<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) -> Result<Database, Error> {
        let mut database = Database::default();
        for (name, bytes) in files {
            database.load(name, bytes)?;
        }
        Ok(database)
    }

    /// The mounts, sorted by name.
    pub fn mounts(&self) -> &[Mount] {
        &self.mounts
    }

    /// The cameras, sorted by maker, model and variant.
    pub fn cameras(&self) -> &[Camera] {
        &self.cameras
    }

    /// The lenses, sorted by maker, model and crop factor.
    pub fn lenses(&self) -> &[Lens] {
        &self.lenses
    }

    /// `lfDatabase::Load(errcontext, data, size)`: one file's entries added.
    fn load(&mut self, file: &str, bytes: &[u8]) -> Result<(), Error> {
        let error = |at: usize, kind: ErrorKind| {
            let (line, column) = position(bytes, at);
            Error {
                file: file.to_owned(),
                line,
                column,
                kind,
            }
        };
        let source = std::str::from_utf8(bytes).map_err(|utf8| {
            error(
                utf8.valid_up_to(),
                ErrorKind::Markup("invalid UTF-8".to_owned()),
            )
        })?;
        let mut reader = Reader {
            database: self,
            stack: Vec::new(),
            mount: None,
            camera: None,
            lens: None,
            lang: None,
        };
        markup::parse(source, &mut reader).map_err(|(at, kind)| error(at, kind))
    }

    /// `lfDatabase::AddMount`.
    fn add_mount(&mut self, mount: Mount) {
        insert_unique(&mut self.mounts, mount, mount::compare);
    }

    /// `lfDatabase::AddCamera`.
    fn add_camera(&mut self, camera: Camera) {
        insert_unique(&mut self.cameras, camera, camera::compare);
    }

    /// `lfDatabase::AddLens`.
    fn add_lens(&mut self, lens: Lens) {
        insert_unique(&mut self.lenses, lens, lens::compare);
    }
}

/// The line and column of byte `at`, each from 1.
fn position(bytes: &[u8], at: usize) -> (usize, usize) {
    let before = &bytes[..at.min(bytes.len())];
    let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
    let column = before
        .iter()
        .rev()
        .take_while(|&&byte| byte != b'\n')
        .count()
        + 1;
    (line, column)
}

/// A file lensfun refuses, where and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    /// The file's name, as given to [`Database::from_files`].
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    /// The column, in bytes from 1.
    pub column: usize,
    /// Why.
    pub kind: ErrorKind,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.kind
        )
    }
}

impl std::error::Error for Error {}

/// Why lensfun refuses a file, its messages close to lensfun's: the spelling of
/// "inappropriate" corrected, and the lens type's and the mount's without lensfun's
/// trailing names in brackets.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// Not UTF-8 or not well-formed, as `GMarkup` refuses it.
    Markup(String),
    /// A database version lensfun 0.3.4 does not read.
    Version(i32),
    /// An element nested more than 16 deep.
    TooDeep(String),
    /// An element lensfun does not know.
    UnknownElement(String),
    /// An element where lensfun does not take it.
    Context(String),
    /// Text in an element whose entry is not open, as a `<maker>` outside a camera or a
    /// lens.
    TextContext(String),
    /// An attribute on an element that takes none.
    Attributes(String),
    /// An attribute an element does not know.
    UnknownAttribute {
        /// The element.
        element: String,
        /// The attribute.
        attribute: String,
    },
    /// An attribute whose value lensfun does not know, or one lensfun reports so.
    AttributeValue {
        /// The element.
        element: String,
        /// The attribute.
        attribute: String,
        /// Its value.
        value: String,
    },
    /// A `<type>` lensfun does not know.
    LensType(String),
    /// A mount with no name.
    Mount,
    /// A camera `lfCamera::Check` refuses, by maker and model.
    Camera(String, String),
    /// A lens `lfLens::Check` refuses, by maker and model.
    Lens(String, String),
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Markup(message) => write!(f, "{message}"),
            ErrorKind::Version(version) if *version < MIN_DATABASE_VERSION => write!(
                f,
                "Database version is {version}, but oldest supported is only {MIN_DATABASE_VERSION}!"
            ),
            ErrorKind::Version(version) => write!(
                f,
                "Database version is {version}, but newest supported is only {MAX_DATABASE_VERSION}!"
            ),
            ErrorKind::TooDeep(element) => write!(f, "<{element}>: very deeply nested element!"),
            ErrorKind::UnknownElement(element) => write!(f, "Unknown element <{element}>!"),
            ErrorKind::Context(element) => write!(f, "Inappropriate context for <{element}>!"),
            ErrorKind::TextContext(text) => write!(f, "Wrong context for element <{text}>"),
            ErrorKind::Attributes(element) => {
                write!(f, "The <{element}> element cannot have any attributes!")
            }
            ErrorKind::UnknownAttribute { element, attribute } => {
                write!(
                    f,
                    "Unknown attribute `{attribute}' for element <{element}>!"
                )
            }
            ErrorKind::AttributeValue {
                element,
                attribute,
                value,
            } => {
                write!(
                    f,
                    "Bad attribute value `{attribute}={value}' for element <{element}>!"
                )
            }
            ErrorKind::LensType(text) => write!(f, "Invalid lens type `{text}'"),
            ErrorKind::Mount => write!(f, "Invalid mount definition"),
            ErrorKind::Camera(maker, model) => {
                write!(f, "Invalid camera definition ({maker}/{model})")
            }
            ErrorKind::Lens(maker, model) => write!(f, "Invalid lens definition ({maker}/{model})"),
        }
    }
}

/// lensfun's `lfParserData`: the entry being read, the language of the string being read,
/// and lensfun's own stack of the open elements.
struct Reader<'a> {
    database: &'a mut Database,
    stack: Vec<String>,
    mount: Option<Mount>,
    camera: Option<Camera>,
    lens: Option<Lens>,
    lang: Option<String>,
}

/// The depth of lensfun's stack, `lfParserData::stack`.
const STACK_DEPTH: usize = 16;

/// The error for an attribute lensfun reports as a bad value: `goto bad_attr`.
fn bad_value(element: &str, (attribute, value): &Attribute) -> ErrorKind {
    ErrorKind::AttributeValue {
        element: element.to_owned(),
        attribute: attribute.clone(),
        value: value.clone(),
    }
}

/// The error for an attribute lensfun does not know: `goto unk_attr`.
fn unknown_attribute(element: &str, (attribute, _): &Attribute) -> ErrorKind {
    ErrorKind::UnknownAttribute {
        element: element.to_owned(),
        attribute: attribute.clone(),
    }
}

/// `__chk_no_attrs`.
fn no_attributes(element: &str, attributes: &[Attribute]) -> Result<(), ErrorKind> {
    if attributes.is_empty() {
        Ok(())
    } else {
        Err(ErrorKind::Attributes(element.to_owned()))
    }
}

/// A number lensfun reads as a float: `atof`, rounded to f32.
fn number(value: &str) -> f32 {
    atof(value) as f32
}

impl Reader<'_> {
    /// The open lens, for an element whose context lensfun has checked to be `<lens>`.
    fn lens_in(&mut self, element: &str) -> Result<&mut Lens, ErrorKind> {
        self.lens
            .as_mut()
            .ok_or_else(|| ErrorKind::Context(element.to_owned()))
    }

    fn lensdatabase(
        &self,
        context: Option<&str>,
        attributes: &[Attribute],
    ) -> Result<(), ErrorKind> {
        if context.is_some() {
            return Err(ErrorKind::Context("lensdatabase".to_owned()));
        }
        let mut version = 0;
        for attribute in attributes {
            if attribute.0 == "version" {
                version = atoi(&attribute.1);
            } else {
                return Err(bad_value("lensdatabase", attribute));
            }
        }
        if !(MIN_DATABASE_VERSION..=MAX_DATABASE_VERSION).contains(&version) {
            return Err(ErrorKind::Version(version));
        }
        Ok(())
    }

    /// `<focal>`, `<aperture>` and `<center>`: a lens's numbers, each attribute in turn.
    fn lens_numbers(
        &mut self,
        element: &str,
        context: Option<&str>,
        attributes: &[Attribute],
    ) -> Result<(), ErrorKind> {
        if context != Some("lens") {
            return Err(ErrorKind::Context(element.to_owned()));
        }
        let lens = self.lens_in(element)?;
        for attribute in attributes {
            let value = number(&attribute.1);
            match (element, attribute.0.as_str()) {
                ("focal", "min") => lens.min_focal = value,
                ("focal", "max") => lens.max_focal = value,
                ("focal", "value") => (lens.min_focal, lens.max_focal) = (value, value),
                ("aperture", "min") => lens.min_aperture = value,
                ("aperture", "max") => lens.max_aperture = value,
                ("aperture", "value") => (lens.min_aperture, lens.max_aperture) = (value, value),
                ("center", "x") => lens.center_x = value,
                ("center", "y") => lens.center_y = value,
                _ => return Err(bad_value(element, attribute)),
            }
        }
        Ok(())
    }

    fn distortion(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibDistortion::default();
        for attribute in attributes {
            let (key, value) = (attribute.0.as_str(), attribute.1.as_str());
            match key {
                "model" => {
                    calibration.model = match value {
                        "none" => DistortionModel::None,
                        "poly3" => DistortionModel::Poly3,
                        "poly5" => DistortionModel::Poly5,
                        "ptlens" => DistortionModel::PtLens,
                        _ => return Err(bad_value("distortion", attribute)),
                    };
                }
                "focal" => calibration.focal = number(value),
                "a" | "k1" => calibration.terms[0] = number(value),
                "b" | "k2" => calibration.terms[1] = number(value),
                "c" => calibration.terms[2] = number(value),
                _ => return Err(unknown_attribute("distortion", attribute)),
            }
        }
        self.lens_in("distortion")?
            .add_calib_distortion(calibration);
        Ok(())
    }

    fn tca(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibTca::default();
        calibration.terms[0] = 1.0;
        calibration.terms[1] = 1.0;
        for attribute in attributes {
            let (key, value) = (attribute.0.as_str(), attribute.1.as_str());
            match key {
                "model" => {
                    calibration.model = match value {
                        "none" => TcaModel::None,
                        "linear" => TcaModel::Linear,
                        "poly3" => TcaModel::Poly3,
                        _ => return Err(bad_value("tca", attribute)),
                    };
                }
                "focal" => calibration.focal = number(value),
                "kr" | "vr" => calibration.terms[0] = number(value),
                "kb" | "vb" => calibration.terms[1] = number(value),
                "cr" => calibration.terms[2] = number(value),
                "cb" => calibration.terms[3] = number(value),
                "br" => calibration.terms[4] = number(value),
                "bb" => calibration.terms[5] = number(value),
                _ => return Err(unknown_attribute("tca", attribute)),
            }
        }
        self.lens_in("tca")?.add_calib_tca(calibration);
        Ok(())
    }

    fn vignetting(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibVignetting::default();
        for attribute in attributes {
            let (key, value) = (attribute.0.as_str(), attribute.1.as_str());
            match key {
                "model" => {
                    calibration.model = match value {
                        "none" => VignettingModel::None,
                        "pa" => VignettingModel::Pa,
                        _ => return Err(bad_value("vignetting", attribute)),
                    };
                }
                "focal" => calibration.focal = number(value),
                "aperture" => calibration.aperture = number(value),
                "distance" => calibration.distance = number(value),
                "k1" => calibration.terms[0] = number(value),
                "k2" => calibration.terms[1] = number(value),
                "k3" => calibration.terms[2] = number(value),
                _ => return Err(unknown_attribute("vignetting", attribute)),
            }
        }
        self.lens_in("vignetting")?
            .add_calib_vignetting(calibration);
        Ok(())
    }

    fn crop(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibCrop::default();
        for attribute in attributes {
            let (key, value) = (attribute.0.as_str(), attribute.1.as_str());
            match key {
                "focal" => calibration.focal = number(value),
                "mode" => {
                    calibration.crop_mode = match value {
                        "no_crop" => CropMode::NoCrop,
                        "crop_rectangle" => CropMode::Rectangle,
                        "crop_circle" => CropMode::Circle,
                        _ => return Err(bad_value("crop", attribute)),
                    };
                }
                "left" => calibration.crop[0] = number(value),
                "right" => calibration.crop[1] = number(value),
                "top" => calibration.crop[2] = number(value),
                "bottom" => calibration.crop[3] = number(value),
                _ => return Err(unknown_attribute("crop", attribute)),
            }
        }
        self.lens_in("crop")?.add_calib_crop(calibration);
        Ok(())
    }

    fn field_of_view(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibFov::default();
        for attribute in attributes {
            match attribute.0.as_str() {
                "focal" => calibration.focal = number(&attribute.1),
                "fov" => calibration.field_of_view = number(&attribute.1),
                _ => return Err(unknown_attribute("field_of_view", attribute)),
            }
        }
        self.lens_in("field_of_view")?.add_calib_fov(calibration);
        Ok(())
    }

    fn real_focal_length(&mut self, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        let mut calibration = CalibRealFocal::default();
        for attribute in attributes {
            match attribute.0.as_str() {
                "focal" => calibration.focal = number(&attribute.1),
                "real-focal" => calibration.real_focal = number(&attribute.1),
                _ => return Err(unknown_attribute("real-focal-length", attribute)),
            }
        }
        self.lens_in("real-focal-length")?
            .add_calib_real_focal(calibration);
        Ok(())
    }

    /// `<maker>`, `<model>`, `<variant>` and `<name>`: the language of the string that
    /// follows, from `lang`.
    fn multi_language(&mut self, element: &str, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        for attribute in attributes {
            if attribute.0 == "lang" {
                self.lang = Some(attribute.1.clone());
            } else {
                return Err(unknown_attribute(element, attribute));
            }
        }
        Ok(())
    }

    /// `_xml_text`'s work once white space at the start is skipped: the text set on the open
    /// entry, by the element it is in.
    fn set_text(&mut self, element: &str, text: &str) -> Result<(), ErrorKind> {
        let lang = self.lang.as_deref();
        let wrong = || ErrorKind::TextContext(text.to_owned());
        let add =
            |string: &mut Option<MlStr>| *string = Some(MlStr::add(string.take(), lang, text));
        match element {
            "name" => add(&mut self.mount.as_mut().ok_or_else(wrong)?.name),
            "maker" => match (&mut self.camera, &mut self.lens) {
                (Some(camera), _) => add(&mut camera.maker),
                (None, Some(lens)) => add(&mut lens.maker),
                (None, None) => return Err(wrong()),
            },
            "model" => match (&mut self.camera, &mut self.lens) {
                (Some(camera), _) => add(&mut camera.model),
                (None, Some(lens)) => add(&mut lens.model),
                (None, None) => return Err(wrong()),
            },
            "variant" => add(&mut self.camera.as_mut().ok_or_else(wrong)?.variant),
            "mount" => match (&mut self.camera, &mut self.lens) {
                (Some(camera), _) => camera.mount = Some(text.to_owned()),
                (None, Some(lens)) => lens.mounts.push(text.to_owned()),
                (None, None) => return Err(wrong()),
            },
            "compat" => self
                .mount
                .as_mut()
                .ok_or_else(wrong)?
                .compat
                .push(text.to_owned()),
            "cropfactor" => match (&mut self.camera, &mut self.lens) {
                (Some(camera), _) => camera.crop_factor = number(text),
                (None, Some(lens)) => lens.crop_factor = number(text),
                (None, None) => return Err(wrong()),
            },
            "aspect-ratio" => {
                let lens = self.lens.as_mut().ok_or_else(wrong)?;
                // Divided in double, as lensfun divides its two `atof`s.
                lens.aspect_ratio = match text.find(':') {
                    Some(colon) => (atof(text) / atof(&text[colon + 1..])) as f32,
                    None => number(text),
                };
            }
            "type" => {
                let lens = self.lens.as_mut().ok_or_else(wrong)?;
                lens.lens_type =
                    lens_type(text).ok_or_else(|| ErrorKind::LensType(text.to_owned()))?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// `<type>`'s text, compared as `_lf_strcmp` compares, so case and white space at either
/// end do not count.
fn lens_type(text: &str) -> Option<LensType> {
    [
        ("rectilinear", LensType::Rectilinear),
        ("fisheye", LensType::Fisheye),
        ("panoramic", LensType::Panoramic),
        ("equirectangular", LensType::Equirectangular),
        ("orthographic", LensType::FisheyeOrthographic),
        ("stereographic", LensType::FisheyeStereographic),
        ("equisolid", LensType::FisheyeEquisolid),
        ("fisheye_thoby", LensType::FisheyeThoby),
    ]
    .into_iter()
    .find(|(name, _)| lf_strcmp(Some(text), Some(name)) == 0)
    .map(|(_, lens_type)| lens_type)
}

/// A string's default text, or lensfun's "???" where it has none, for an error.
fn or_unknown(string: Option<&MlStr>) -> String {
    string.map_or_else(|| "???".to_owned(), |string| string.as_str().to_owned())
}

impl Handler for Reader<'_> {
    type Error = ErrorKind;

    /// `_xml_start_element`.
    fn start_element(&mut self, name: &str, attributes: &[Attribute]) -> Result<(), ErrorKind> {
        if self.stack.len() >= STACK_DEPTH {
            return Err(ErrorKind::TooDeep(name.to_owned()));
        }
        let context = self.stack.last().cloned();
        let context = context.as_deref();
        self.stack.push(name.to_owned());
        let in_calibration = || {
            if context == Some("calibration") {
                Ok(())
            } else {
                Err(ErrorKind::Context(name.to_owned()))
            }
        };
        match name {
            "lensdatabase" => self.lensdatabase(context, attributes),
            "mount" => match context {
                Some("lensdatabase") => {
                    self.mount = Some(Mount::default());
                    no_attributes(name, attributes)
                }
                Some("camera" | "lens") => no_attributes(name, attributes),
                _ => Err(ErrorKind::Context(name.to_owned())),
            },
            "camera" | "lens" => {
                if context != Some("lensdatabase") {
                    return Err(ErrorKind::Context(name.to_owned()));
                }
                if name == "camera" {
                    self.camera = Some(Camera::default());
                } else {
                    // A database entry's defaults; a lens made for a search stays unknown.
                    self.lens = Some(Lens {
                        lens_type: LensType::Rectilinear,
                        aspect_ratio: 1.5,
                        ..Lens::default()
                    });
                }
                no_attributes(name, attributes)
            }
            "focal" | "aperture" | "center" => self.lens_numbers(name, context, attributes),
            "type" => {
                if context != Some("lens") || self.lens.is_none() {
                    return Err(ErrorKind::Context(name.to_owned()));
                }
                no_attributes(name, attributes)
            }
            "calibration" => {
                if context != Some("lens") {
                    return Err(ErrorKind::Context(name.to_owned()));
                }
                no_attributes(name, attributes)
            }
            "distortion" => in_calibration().and_then(|()| self.distortion(attributes)),
            "tca" => in_calibration().and_then(|()| self.tca(attributes)),
            "vignetting" => in_calibration().and_then(|()| self.vignetting(attributes)),
            "crop" => in_calibration().and_then(|()| self.crop(attributes)),
            "field_of_view" => in_calibration().and_then(|()| self.field_of_view(attributes)),
            "real-focal-length" => {
                in_calibration().and_then(|()| self.real_focal_length(attributes))
            }
            "maker" | "model" | "variant" | "name" => self.multi_language(name, attributes),
            "compat" | "cropfactor" | "aspect-ratio" => no_attributes(name, attributes),
            _ => Err(ErrorKind::UnknownElement(name.to_owned())),
        }
    }

    /// `_xml_end_element`: a mount, a camera or a lens checked and added. A camera's or a
    /// lens's end always follows its start, which opened its entry; one missing would fail
    /// its check, as lensfun's missing entry does.
    fn end_element(&mut self, name: &str) -> Result<(), ErrorKind> {
        self.stack.pop();
        match name {
            "mount" => {
                if let Some(mount) = self.mount.take() {
                    if !mount.check() {
                        return Err(ErrorKind::Mount);
                    }
                    self.database.add_mount(mount);
                }
            }
            "camera" => {
                let camera = self.camera.take().unwrap_or_default();
                if !camera.check() {
                    let (maker, model) = (
                        or_unknown(camera.maker.as_ref()),
                        or_unknown(camera.model.as_ref()),
                    );
                    return Err(ErrorKind::Camera(maker, model));
                }
                self.database.add_camera(camera);
            }
            "lens" => {
                let mut lens = self.lens.take().unwrap_or_default();
                if !lens.check() {
                    let (maker, model) = (
                        or_unknown(lens.maker.as_ref()),
                        or_unknown(lens.model.as_ref()),
                    );
                    return Err(ErrorKind::Lens(maker, model));
                }
                self.database.add_lens(lens);
            }
            _ => {}
        }
        Ok(())
    }

    /// `_xml_text`: white space at the start skipped, then the text set where it belongs.
    /// The language read for it is forgotten after every text, even an empty one.
    fn text(&mut self, element: &str, text: &str) -> Result<(), ErrorKind> {
        let text = text.trim_start_matches([' ', '\t', '\n', '\r']);
        let result = if text.is_empty() {
            Ok(())
        } else {
            self.set_text(element, text)
        };
        self.lang = None;
        result
    }

    fn markup_error(&self, message: String) -> ErrorKind {
        ErrorKind::Markup(message)
    }
}

#[cfg(test)]
mod tests;
