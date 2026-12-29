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

//! Raw decoding through rawler, a raw decoder in Rust (architecture decision 23).
//!
//! [`decode_file`] returns the sensor data as the camera recorded it: uncropped, before
//! black subtraction and scaling, with the areas, levels, white balance and colour
//! matrices that raw preparation applies later. The types here are Apertrust's own, so
//! changes in rawler's API stay inside this crate.
//!
//! A photo that opens in stages (decision 77) maps its file once, as a [`RawFile`], and
//! reads from it its metadata without the pixels ([`RawFile::metadata`], in milliseconds),
//! its EXIF, its embedded picture, then the decode. A corpus test holds the metadata read
//! equal to the decode's but for the pixels.

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rawler::cfa::CFAColor;
use rawler::decoders::{
    FormatHint, Orientation as RawlerOrientation, RawDecodeParams, RawMetadata, WellKnownIFD,
};
use rawler::formats::tiff::Entry;
use rawler::imgop::xyz::Illuminant as RawlerIlluminant;
use rawler::rawimage::{RawImageData, RawPhotometricInterpretation};
use rawler::rawsource::RawSource;
use rawler::tags::{DngTag, ExifTag};
use serde::{Deserialize, Serialize};

mod cropfactors;
mod exif;
mod highlight;
mod identity;
mod lens;
mod masked;
mod preview;
mod tags;
mod white_balance_presets;

pub use exif::{DateTime, Direction, Exif, ExifLens, Resolution, Speed};
pub use lens::{
    DngCorrection, FujifilmCorrection, LensCorrection, OlympusCorrection, PanasonicCorrection,
    SonyCorrection,
};
pub use preview::{
    Embedded, PREVIEW_VERSION, Preview, read_embedded_file, read_jpeg, read_preview,
    read_preview_file, read_preview_from,
};
pub use white_balance_presets::WhiteBalancePreset;

#[derive(Debug, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Error {
    #[error("reading {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[serde(with = "apertrust_base::wire::io_error")]
        source: std::io::Error,
    },
    #[error("rawler: {0}")]
    Decode(String),
}

/// A decoded raw.
#[derive(Debug, Clone, PartialEq)]
pub struct RawImage {
    /// The camera's names, as rawler's camera definitions spell them.
    pub camera: Camera,
    /// The file's format as its decoder names it, rawler's `FormatHint` in upper case:
    /// "DNG", "ARW", "CR3", "3FR"; "UNKNOWN" where the decoder names none.
    pub format: &'static str,
    /// Size of `pixels` in pixels: the whole readout, masked borders included.
    pub width: u32,
    pub height: u32,
    /// Values per pixel: 1 for a mosaic, 3 for a linear DNG or a demosaiced format.
    pub components: u32,
    /// Rows top to bottom, `width × components` values each.
    pub pixels: Pixels,
    /// The part of the readout holding image data; the whole readout if the decoder
    /// does not know it.
    pub active_area: Rect,
    /// The image the camera itself outputs, a few pixels inside the active area, as
    /// in a DNG's default crop; `None` if unknown.
    pub default_crop: Option<Rect>,
    /// Covered borders of the sensor, from which black can be measured.
    pub masked_areas: Vec<Rect>,
    /// The colour filter array, or `None` if the data is not a mosaic.
    pub cfa: Option<Cfa>,
    pub black_level: BlackLevel,
    /// White level per component.
    pub white_levels: Vec<u32>,
    /// The camera's as-shot white balance multipliers, one per CFA colour, green 1;
    /// `None` if the file records none.
    pub white_balance: Option<Vec<f32>>,
    /// XYZ to camera RGB matrices for the illuminants they were calibrated under.
    pub color_matrices: Vec<ColorMatrix>,
    /// A DNG's colour calibration tags, from which darktable derives the camera's D65
    /// matrix; `None` for a raw that is not a DNG.
    pub dng_color: Option<DngColor>,
    /// A DNG's LinearResponseLimit: the fraction of the white level up to which the
    /// sensor responds linearly; `None` if the file records none or is not a DNG.
    pub linear_response_limit: Option<f32>,
    /// A DNG's DefaultUserCrop, top, left, bottom and right as fractions of the image,
    /// where darktable's checks (`_check_usercrop`) keep it; `None` where they do not, or for
    /// a raw that is not a DNG.
    pub user_crop: Option<[f32; 4]>,
    /// How the photo is to be shown, from its EXIF Orientation tag as darktable reads
    /// it; `Normal` where it records none.
    pub orientation: Orientation,
    /// The exposure compensation set on the camera, in EV, from the EXIF data; `None`
    /// if the file records none.
    pub exposure_bias: Option<f32>,
    /// The ISO the photo was taken at, from the EXIF data by darktable's rule (decision
    /// 24); `None` if the file records none.
    pub iso: Option<f32>,
    /// The corrections the file records for its lens, as darktable reads them (decision
    /// 25); `None` where darktable finds none: a DNG's, Sony's, Fujifilm's, Olympus's or
    /// Panasonic's.
    pub lens_correction: Option<LensCorrection>,
    /// The exposure the camera held back from the raw in a highlight-preserving mode, in
    /// EV, as darktable estimates it from the maker notes (its
    /// `exif_highlight_preservation`): Canon's Auto Lighting Optimizer and Highlight Tone
    /// Priority, Fujifilm's dynamic range, Nikon's HLG tone mode or Active D-Lighting,
    /// Olympus's gradation, Canon's and Nikon's as darktable 5.8.0 reads them; 0 where they
    /// record none darktable reads.
    pub highlight_preservation: f32,
    /// How far a DNG says its raw data is to be brightened, in EV, as darktable 5.8.0 reads
    /// it (its `dng_baseline_exposure`, `_check_baseline_exposure`): BaselineExposure plus
    /// BaselineExposureOffset from the first IFD, each where it holds one value, clamped
    /// to ±10; 0 where neither is recorded, and for a raw that is not a DNG.
    pub baseline_exposure: f32,
    /// The focal length the photo was taken at, in mm, as darktable reads it (its
    /// `exif_focal_length`, [`Exif::focal_length`]); 0 where the file records none.
    pub focal_length: f32,
    /// The crop factor of the camera's sensor, as darktable works it out (its
    /// `exif_crop`, [`Exif::crop_factor`]); 0 where it finds none.
    pub crop_factor: f32,
    /// What darktable's lens correction reads from the EXIF for the camera and the lens
    /// (`docs/ports/lens-lensfun.md`, The lens's identity); empty where the metadata cannot
    /// be read.
    pub exif_lens: ExifLens,
    /// Whether the camera applied its own shading compensation, brightening the corners in
    /// the raw data, darktable's `exif_shading_compensation`: Panasonic's maker note tag
    /// 0x008a or Olympus's CameraSettings tag 0x050c, one value, 1.
    pub shading_compensation: bool,
    /// darktable's white balance presets for the camera, found by its names (decision 24),
    /// in the order of darktable's `data/wb_presets.json`; empty for a camera the file does
    /// not list.
    pub white_balance_presets: &'static [WhiteBalancePreset],
}

/// The camera's names, meaning what darktable's do (decision 24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    /// The camera's maker, as darktable's `camera_maker`.
    pub make: String,
    /// The camera's model: for an alias, the camera it is another name for, as
    /// darktable's `camera_model`.
    pub model: String,
    /// The name the file's camera has, as darktable's `camera_alias`: `model`, unless
    /// the camera is an alias of another.
    pub alias: String,
}

impl RawImage {
    /// The part of the readout a photo develops to, and so its size: the active area cut
    /// by the default crop where the two overlap, else the active area.
    pub fn developed_size(&self) -> Rect {
        let active = self.active_area;
        self.default_crop
            .map_or(active, |declared| intersect(declared, active))
    }
}

/// The part of `a` inside `b`; `b` itself when they do not overlap.
fn intersect(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    if x1 <= x0 || y1 <= y0 {
        return b;
    }
    Rect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pixels {
    U16(Vec<u16>),
    /// Floating-point DNGs, e.g. merged HDRs.
    F32(Vec<f32>),
}

/// A colour filter array, repeating from the top-left of the readout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cfa {
    pub width: u32,
    pub height: u32,
    /// Row by row.
    pub colors: Vec<CfaColor>,
}

impl Cfa {
    /// The filter colour at a position of the readout.
    pub fn color_at(&self, x: u32, y: u32) -> CfaColor {
        self.colors[((y % self.height) * self.width + x % self.width) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CfaColor {
    Red,
    Green,
    Blue,
    Cyan,
    Magenta,
    Yellow,
    White,
    FujiGreen,
    Unknown,
}

/// Black levels repeating over the readout from its top-left, in a pattern of
/// `width × height` positions, usually 1×1, 2×2 or the CFA's size.
#[derive(Debug, Clone, PartialEq)]
pub struct BlackLevel {
    pub width: u32,
    pub height: u32,
    /// Row by row, one value per component at each position.
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorMatrix {
    pub illuminant: Illuminant,
    /// Row by row, one row per camera colour.
    pub xyz_to_camera: Vec<[f32; 3]>,
}

/// A DNG's colour calibration tags as its first IFD records them, each `None` where the
/// file has no such tag. The three calibrations are numbered as their tags are, 1 to 3;
/// rawler's camera data keeps ColorMatrix1 and 2 by light source, without their order,
/// and none of the others.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DngColor {
    /// CalibrationIlluminant1 to 3: EXIF light source codes.
    pub calibration_illuminants: [Option<u16>; 3],
    /// ColorMatrix1 to 3: XYZ to camera colour under each light source, row by row.
    pub color_matrices: [Option<Vec<f32>>; 3],
    /// CameraCalibration1 to 3: this camera's deviation from its model's matrices, a
    /// square matrix on camera colour, row by row.
    pub camera_calibrations: [Option<Vec<f32>>; 3],
    /// AnalogBalance: the gain of each camera colour before the values were stored.
    pub analog_balance: Option<Vec<f32>>,
}

/// An EXIF light source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Illuminant {
    A,
    D50,
    D55,
    D65,
    D75,
    /// Another EXIF light source code.
    Other(u16),
}

/// How the image is to be displayed, as in EXIF: the transform that brings the
/// readout upright.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Normal,
    MirrorHorizontal,
    Rotate180,
    MirrorVertical,
    Transpose,
    Rotate90,
    Transverse,
    Rotate270,
    Unknown,
}

/// The extensions of the files rawler decodes, upper case and without the dot, as it lists
/// them: what an open dialog offers.
pub fn extensions() -> &'static [&'static str] {
    rawler::decoders::supported_extensions()
}

/// Decodes a raw file.
pub fn decode_file(path: impl AsRef<Path>) -> Result<RawImage, Error> {
    let path = path.as_ref();
    let start = Instant::now();
    let source = RawSource::new(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into());
    decode_source(&source).inspect(|raw| log_decoded(&name, raw, start))
}

/// Decodes a raw file's contents.
pub fn decode(file: &[u8]) -> Result<RawImage, Error> {
    let start = Instant::now();
    decode_source(&RawSource::new_from_slice(file)).inspect(|raw| log_decoded("a raw", raw, start))
}

/// A raw file mapped once, for every reading a photo's open makes of it (decision 77):
/// its metadata, its EXIF, its embedded picture and its decode.
pub struct RawFile {
    source: RawSource,
    name: String,
}

impl RawFile {
    /// Maps the raw file at `path`; an error where it cannot be opened.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let source = RawSource::new(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into());
        Ok(Self { source, name })
    }

    /// Its size on disk, in bytes, as it was mapped.
    pub fn size(&self) -> u64 {
        self.source.buf().len() as u64
    }

    /// What [`RawFile::decode`] gives but the pixels, which are empty, of the kind the
    /// decode's are: rawler's decode with its pixels skipped, so in milliseconds. The
    /// shooting data comes from the same parse of the metadata, `None` where it fails.
    pub fn metadata(&self) -> Result<(RawImage, Option<Exif>), Error> {
        let start = Instant::now();
        let raw = decode_raw(&self.source, true)?;
        let ms = start.elapsed().as_secs_f64() * 1e3;
        tracing::debug!(target: "perf", "read the metadata of {} in {ms:.1} ms", self.name);
        Ok(raw)
    }

    /// Its embedded picture, as [`read_preview_file`] reads it.
    pub fn preview(&self, longest: u32) -> Result<Option<Preview>, Error> {
        preview::read_preview_source(&self.source, longest)
    }

    /// Its embedded picture with the stored size of the largest, as [`read_embedded_file`]
    /// reads it.
    pub fn embedded(&self, longest: u32) -> Result<Embedded, Error> {
        preview::read_source(&self.source, longest, true)
    }

    /// Decodes it, as [`decode_file`] does, with its shooting data, as [`RawFile::metadata`].
    pub fn decode(&self) -> Result<(RawImage, Option<Exif>), Error> {
        let start = Instant::now();
        decode_raw(&self.source, false).inspect(|(raw, _)| log_decoded(&self.name, raw, start))
    }
}

/// Reads a raw file's shooting data from its EXIF, as darktable reads it for its
/// variables, without decoding its image.
pub fn read_exif_file(path: impl AsRef<Path>) -> Result<Exif, Error> {
    let path = path.as_ref();
    let source = RawSource::new(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    read_exif_source(&source)
}

/// How much of a raw [`read_capture_exif_file`] and [`read_preview_file`] read first, from
/// its start: 2 MiB, sized from the raw corpus, where an ORF's maker note needs most,
/// 1.8 MiB. For their EXIF, a CR3 and a Phase One IIQ, whose metadata reaches the file's
/// end, and an older Pentax PEF, the K100D's, whose metadata follows its pixels, need the
/// whole file; a 3FR, a GPR and an X3F, whose EXIF rawler cannot read, are read whole and
/// fail either way.
pub const EXIF_PREFIX: usize = 2 << 20;

/// Reads a raw file's EXIF for its capture time, a folder's many at once: from its first
/// [`EXIF_PREFIX`] bytes, as [`read_capture_exif_from`]. The bound may drop maker-note
/// fields a raw keeps past them, which a capture time never needs; every other reader
/// takes [`read_exif_file`].
pub fn read_capture_exif_file(path: impl AsRef<Path>) -> Result<Exif, Error> {
    let path = path.as_ref();
    let file = std::fs::File::open(path).map_err(read_error(path))?;
    let len = file.metadata().map_err(read_error(path))?.len();
    read_capture_exif_from(file, len, path)
}

/// [`read_capture_exif_file`]'s read of the raw `reader` gives from its start, `len` bytes
/// long, the file at `path`: its first [`EXIF_PREFIX`] bytes, then, once, the rest where
/// rawler cannot read the EXIF or the capture time from those, so a raw on a network share is not read whole
/// for a few hundred bytes. It reads into memory and never maps the file, whose map rawler
/// asks to be read whole at once. A RAF whose header places its metadata past those bytes
/// is read on to the metadata's end first (`raf_metadata_end`), since rawler logs the
/// failure of every read of it that stops short.
pub fn read_capture_exif_from(reader: impl Read, len: u64, path: &Path) -> Result<Exif, Error> {
    capture_exif(reader, len, path, &mut Vec::new())
}

/// [`read_capture_exif_from`], adding to `given` how many bytes rawler is given each time.
fn capture_exif(
    mut reader: impl Read,
    len: u64,
    path: &Path,
    given: &mut Vec<usize>,
) -> Result<Exif, Error> {
    let mut contents = read_start(&mut reader, path)?;
    let whole = contents.len() < EXIF_PREFIX;
    if let Some(end) = raf_metadata_end(&contents, len).filter(|_| !whole) {
        let more = end.saturating_sub(contents.len() as u64);
        (&mut reader)
            .take(more)
            .read_to_end(&mut contents)
            .map_err(read_error(path))?;
    }
    let source = |contents| RawSource::new_from_shared_vec(contents).with_path(path);
    let contents = Arc::new(contents);
    given.push(contents.len());
    let exif = read_exif_source(&source(Arc::clone(&contents)));
    // rawler skips an entry whose value lies past the bytes it is given, so the start may
    // parse and still miss the time. An offset skipped beside a time read is not told
    // apart, which would take a parse of the Exif directory of its own: the time keeps no
    // offset then.
    if whole || exif.as_ref().is_ok_and(|exif| exif.taken.is_some()) {
        return exif;
    }
    let contents = Arc::try_unwrap(contents).unwrap_or_else(|shared| (*shared).clone());
    let contents = read_rest(&mut reader, contents, len, path, "EXIF")?;
    given.push(contents.len());
    read_exif_source(&source(Arc::new(contents)))
}

/// Where the metadata block of a Fujifilm RAF (`FUJIFILMCCD-RAW`) ends, which its header
/// places at offset 92 with its length after, in big-endian, where it ends past `start`,
/// the raw's first bytes, at most the file's `len`, as a corrupt header may place it past
/// the file. rawler's RAF parser reads that block and fails with an I/O error it logs,
/// with a backtrace, where it lies past the bytes it is given; most RAFs place it past
/// 2 MiB, and few past 6 MB.
fn raf_metadata_end(start: &[u8], len: u64) -> Option<u64> {
    let word = |at: usize| {
        let bytes = start.get(at..at + 4)?;
        Some(u64::from(u32::from_be_bytes(bytes.try_into().ok()?)))
    };
    let end = (word(92)? + word(96)?).min(len);
    (start.starts_with(b"FUJIFILMCCD-RAW") && end > start.len() as u64).then_some(end)
}

/// The first [`EXIF_PREFIX`] bytes of the raw `reader` gives from its start, the file at
/// `path`; fewer where the file is shorter, then the whole file.
pub(crate) fn read_start(reader: &mut impl Read, path: &Path) -> Result<Vec<u8>, Error> {
    let mut contents = Vec::with_capacity(EXIF_PREFIX);
    reader
        .take(EXIF_PREFIX as u64)
        .read_to_end(&mut contents)
        .map_err(read_error(path))?;
    Ok(contents)
}

/// The whole raw at `path`, `len` bytes long: `contents`, its start, then the rest, which
/// `reader` gives from there, read once into memory where `what` of it, its EXIF or its
/// embedded picture, could not be read from its start alone, which `-d raw` says.
pub(crate) fn read_rest(
    reader: &mut impl Read,
    mut contents: Vec<u8>,
    len: u64,
    path: &Path,
    what: &str,
) -> Result<Vec<u8>, Error> {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    tracing::debug!(target: "raw", "{what} of {name} needed the whole file");
    // Its size up front, so a reader's buffer is not doubled on the way.
    let rest = usize::try_from(len)
        .unwrap_or(0)
        .saturating_sub(contents.len());
    contents.reserve_exact(rest);
    reader
        .read_to_end(&mut contents)
        .map_err(read_error(path))?;
    Ok(contents)
}

/// An error reading the raw at `path`, from the system's.
pub(crate) fn read_error(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    |source| Error::Read {
        path: path.to_owned(),
        source,
    }
}

/// Reads a raw file's shooting data from its contents.
pub fn read_exif(file: &[u8]) -> Result<Exif, Error> {
    read_exif_source(&RawSource::new_from_slice(file))
}

fn read_exif_source(source: &RawSource) -> Result<Exif, Error> {
    let (_, metadata) = rawler_metadata(source);
    Ok(shooting(source, &metadata.map_err(Error::Decode)?).0)
}

/// The format rawler's decoder names `source`, where one takes it, and rawler's metadata of
/// it, or why it has none. A parser bug on an odd file must not take the application down.
fn rawler_metadata(source: &RawSource) -> (Option<FormatHint>, Result<RawMetadata, String>) {
    let read = catch_unwind(AssertUnwindSafe(|| {
        let params = RawDecodeParams::default();
        rawler::get_decoder(source).map(|decoder| {
            let metadata = decoder.raw_metadata(source, &params);
            (decoder.format_hint(), metadata.map_err(|e| e.to_string()))
        })
    }));
    match read {
        Ok(Ok((format, metadata))) => (Some(format), metadata),
        Ok(Err(error)) => (None, Err(error.to_string())),
        Err(_) => (
            None,
            Err("rawler panicked reading the EXIF data".to_owned()),
        ),
    }
}

/// The shooting data of `source` from rawler's `metadata` and the tags rawler lacks
/// ([`tags`]), which a parser bug on an odd file leaves unread, with those tags.
fn shooting(source: &RawSource, metadata: &RawMetadata) -> (Exif, Option<tags::Tags>) {
    let tags = catch_unwind(AssertUnwindSafe(|| tags::read(source))).unwrap_or_else(|_| {
        tracing::warn!(target: "raw", "EXIF tags: rawler panicked reading them, ignored");
        None
    });
    (exif::read(metadata, tags.as_ref()), tags)
}

/// rawler's name for a format, in upper case: its `FormatHint`'s, but Hasselblad's 3FR,
/// which it calls TFR.
fn format_name(format: FormatHint) -> &'static str {
    match format {
        FormatHint::Unknown => "UNKNOWN",
        FormatHint::CR2 => "CR2",
        FormatHint::CR3 => "CR3",
        FormatHint::CRW => "CRW",
        FormatHint::NEF => "NEF",
        FormatHint::ARW => "ARW",
        FormatHint::RAF => "RAF",
        FormatHint::RW2 => "RW2",
        FormatHint::ARI => "ARI",
        FormatHint::DNG => "DNG",
        FormatHint::DCR => "DCR",
        FormatHint::DCS => "DCS",
        FormatHint::ERF => "ERF",
        FormatHint::IIQ => "IIQ",
        FormatHint::KDC => "KDC",
        FormatHint::MEF => "MEF",
        FormatHint::MOS => "MOS",
        FormatHint::MRW => "MRW",
        FormatHint::NRW => "NRW",
        FormatHint::ORF => "ORF",
        FormatHint::PEF => "PEF",
        FormatHint::QTK => "QTK",
        FormatHint::SRW => "SRW",
        FormatHint::TFR => "3FR",
        FormatHint::X3F => "X3F",
    }
}

/// The perf and raw domains' lines for a decoded raw.
fn log_decoded(name: &str, raw: &RawImage, start: Instant) {
    tracing::debug!(
        target: "perf",
        "decoded {name} in {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    let cfa = match &raw.cfa {
        Some(cfa) if cfa.width == 6 && cfa.height == 6 => "X-Trans".to_owned(),
        Some(cfa) => cfa.colors.iter().map(|color| color.letter()).collect(),
        None => "no mosaic".to_owned(),
    };
    // Values as a list, or one when they are all the same.
    fn values<T: PartialEq + std::fmt::Display>(values: &[T]) -> String {
        match values {
            [] => "none".to_owned(),
            [first, rest @ ..] if rest.iter().all(|v| v == first) => first.to_string(),
            _ => values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
    let area = raw.active_area;
    tracing::debug!(
        target: "raw",
        "{} {}: {}×{} {cfa}, active: {}×{} at {},{}",
        raw.camera.make,
        raw.camera.alias,
        raw.width,
        raw.height,
        area.width,
        area.height,
        area.x,
        area.y,
    );
    tracing::debug!(
        target: "raw",
        "levels: black {}, white {}",
        values(&raw.black_level.values),
        values(&raw.white_levels),
    );
    tracing::debug!(
        target: "raw",
        "as shot: white balance {}, bias {}, highlight preservation {:+.2} EV, ISO {}",
        raw.white_balance.as_ref().map_or_else(
            || "none".to_owned(),
            |wb| wb.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(" ")
        ),
        raw.exposure_bias
            .map_or_else(|| "unrecorded".to_owned(), |ev| format!("{ev:+.2} EV")),
        raw.highlight_preservation,
        raw.iso
            .map_or_else(|| "unrecorded".to_owned(), |iso| iso.to_string()),
    );
    tracing::debug!(
        target: "raw",
        "lens corrections: {}",
        raw.lens_correction.as_ref().map_or("none", LensCorrection::name),
    );
}

fn decode_source(source: &RawSource) -> Result<RawImage, Error> {
    decode_raw(source, false).map(|(raw, _)| raw)
}

/// The decode, or with `dummy` its metadata alone, the pixels left empty: rawler's decode
/// with its decompression skipped; and the shooting data, from the same parse of the
/// metadata, `None` where it fails.
fn decode_raw(source: &RawSource, dummy: bool) -> Result<(RawImage, Option<Exif>), Error> {
    // A decoder bug on an odd file must not take the application down.
    let raw = catch_unwind(AssertUnwindSafe(|| {
        rawler::global_loader().decode(source, &RawDecodeParams::default(), dummy)
    }))
    .map_err(|panic| {
        let message = panic
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        Error::Decode(format!("decoder panicked: {message}"))
    })?
    .map_err(|e| Error::Decode(e.to_string()))?;
    // The EXIF data is secondary: a file whose metadata fails to parse still decodes.
    let (format, metadata) = rawler_metadata(source);
    let metadata = metadata
        .inspect_err(|error| tracing::debug!(target: "raw", "no EXIF: {error}"))
        .ok();
    let exif = metadata.as_ref().map(|metadata| &metadata.exif);
    let (shooting, tags) = metadata.as_ref().map_or((None, None), |metadata| {
        let (exif, tags) = shooting(source, metadata);
        (Some(exif), tags)
    });
    let exposure_bias = exif
        .as_ref()
        .and_then(|exif| exif.exposure_bias)
        .filter(|bias| bias.d != 0)
        .map(|bias| bias.n as f32 / bias.d as f32);
    // darktable reads the orientation from the EXIF Orientation tag, IFD0's or a
    // Panasonic raw's, which rawler's metadata reads from the same IFD
    // (`src/common/exif.cc`); rawler's decoders set it only for a DNG.
    let orientation = exif
        .as_ref()
        .and_then(|exif| exif.orientation)
        .map_or(raw.orientation, RawlerOrientation::from_u16);
    // So are a DNG's colour calibration, linear response limit, ISO, user crop and
    // baseline exposure tags.
    let (dng_color, linear_response_limit, second_iso_rating, user_crop, baseline_exposure) =
        catch_unwind(AssertUnwindSafe(|| dng_tags(source)))
            .unwrap_or_else(|_| {
                tracing::warn!(target: "raw", "DNG tags: rawler panicked reading them, ignored");
                None
            })
            .map_or(
                (None, None, None, None, 0.0),
                |(color, limit, rating, crop, baseline)| {
                    (Some(color), limit, rating, crop, baseline)
                },
            );
    // So are the lens's corrections.
    let lens_correction = catch_unwind(AssertUnwindSafe(|| lens::read(source))).unwrap_or_else(|_| {
        tracing::warn!(target: "raw", "lens corrections: rawler panicked reading them, ignored");
        None
    });
    // So is a highlight-preserving mode's held-back exposure.
    let highlight_preservation = catch_unwind(AssertUnwindSafe(|| {
        highlight::read(source, &raw.camera.make)
    }))
    .unwrap_or_else(|_| {
        tracing::warn!(target: "raw", "highlight preservation: rawler panicked reading it, ignored");
        0.0
    });
    // The make as the file spells it, which rawler matched it by.
    let iso = exif
        .as_ref()
        .map(|exif| identity::iso(exif, second_iso_rating, raw.camera.make.trim_end()))
        .filter(|&iso| iso > 0.0);
    // rawler names an alias by its own clean name; darktable's model is the camera's. The
    // names are darktable's spellings where rawler's differ (`identity::MODELS`).
    let clean_make = raw.clean_make.as_str();
    let alias = identity::darktable_model(clean_make, &raw.clean_model).to_owned();
    let model = identity::main_model(&raw.camera.make, &raw.camera.model).map_or_else(
        || alias.clone(),
        |model| identity::darktable_model(clean_make, model).to_owned(),
    );
    let make = identity::darktable_make(clean_make).to_owned();
    let presets = white_balance_presets::of(&make, &alias, &model);

    let rect = |r: rawler::imgop::Rect| Rect {
        x: r.p.x as u32,
        y: r.p.y as u32,
        width: r.d.w as u32,
        height: r.d.h as u32,
    };
    let (width, height) = (raw.width as u32, raw.height as u32);
    let cfa = match &raw.photometric {
        RawPhotometricInterpretation::Cfa(config) => {
            let pattern = &config.cfa;
            let colors = (0..pattern.height)
                .flat_map(|row| (0..pattern.width).map(move |col| (row, col)))
                .map(|(row, col)| cfa_color(pattern.cfa_color_at(row, col)))
                .collect();
            Some(Cfa {
                width: pattern.width as u32,
                height: pattern.height as u32,
                colors,
            })
        }
        RawPhotometricInterpretation::BlackIsZero | RawPhotometricInterpretation::LinearRaw => None,
    };
    // Multipliers the camera does not have are NaN.
    let colors = raw.wb_coeffs.iter().take_while(|v| !v.is_nan()).count();
    let white_balance = (colors >= 3 && raw.wb_coeffs[..colors].iter().all(|v| *v > 0.0))
        .then(|| raw.wb_coeffs[..colors].to_vec());
    let mut color_matrices: Vec<ColorMatrix> = raw
        .camera
        .color_matrix
        .iter()
        .map(|(illuminant, matrix)| ColorMatrix {
            illuminant: illuminant_from(*illuminant),
            xyz_to_camera: matrix.as_chunks::<3>().0.to_vec(),
        })
        .collect();
    color_matrices.sort_by_key(|m| m.illuminant);

    // The camera's names as the file spells them, which rawler matched it by.
    let (file_make, file_model) = (raw.camera.make.clone(), raw.camera.model.clone());
    let raw = RawImage {
        format: format.map_or("UNKNOWN", format_name),
        camera: Camera { make, model, alias },
        width,
        height,
        components: raw.cpp as u32,
        active_area: raw.active_area.map(rect).unwrap_or(Rect {
            x: 0,
            y: 0,
            width,
            height,
        }),
        default_crop: raw.crop_area.map(rect),
        masked_areas: raw.blackareas.iter().copied().map(rect).collect(),
        cfa,
        black_level: BlackLevel {
            width: raw.blacklevel.width as u32,
            height: raw.blacklevel.height as u32,
            values: raw.blacklevel.levels.iter().map(|v| v.as_f32()).collect(),
        },
        white_levels: raw.whitelevel.0.clone(),
        white_balance,
        color_matrices,
        dng_color,
        linear_response_limit,
        user_crop,
        orientation: orientation_from(orientation),
        exposure_bias,
        iso,
        lens_correction,
        highlight_preservation,
        baseline_exposure,
        focal_length: (shooting.as_ref()).map_or(0.0, |exif| exif.focal_length.unwrap_or(0.0)),
        crop_factor: (shooting.as_ref()).map_or(0.0, |exif| exif.crop_factor.unwrap_or(0.0)),
        exif_lens: (shooting.as_ref()).map_or_else(ExifLens::default, |exif| {
            ExifLens::of(exif, &file_make, &file_model)
        }),
        shading_compensation: tags.is_some_and(|tags| tags.shading_compensation),
        white_balance_presets: presets,
        // A dummy decode's buffer holds no values, only its room, which is let go.
        pixels: match raw.data {
            RawImageData::Integer(_) if dummy => Pixels::U16(Vec::new()),
            RawImageData::Float(_) if dummy => Pixels::F32(Vec::new()),
            RawImageData::Integer(values) => Pixels::U16(values),
            RawImageData::Float(values) => Pixels::F32(values),
        },
    };
    Ok((raw, shooting))
}

/// What [`dng_tags`] reads: the colour calibration, the LinearResponseLimit, the second
/// ISO rating, the user crop and the baseline exposure.
type DngTags = (DngColor, Option<f32>, Option<u16>, Option<[f32; 4]>, f32);

/// A DNG's colour calibration tags, its LinearResponseLimit and its baseline exposure,
/// from its first IFD, where darktable reads them (as exiv2's `Exif.Image` keys),
/// ISOSpeedRatings' second value where its EXIF IFD holds two, which rawler's EXIF leaves
/// out, and its DefaultUserCrop after darktable's checks; `None` for a raw that is not a
/// DNG, the only one whose IFDs rawler shows.
fn dng_tags(source: &RawSource) -> Option<DngTags> {
    // Only rawler's DNG decoder exposes its IFDs; it takes every TIFF with a DNGVersion.
    let decoder = rawler::get_decoder(source).ok()?;
    let root = decoder.ifd(WellKnownIFD::Root).ok()??;
    root.get_entry(DngTag::DNGVersion)?;
    let values = |tag: DngTag| root.get_entry(tag).map(floats);
    let illuminant = |tag: DngTag| {
        root.get_entry(tag)
            .map(|entry| u16::try_from(entry.force_u32(0)).unwrap_or(u16::MAX))
    };
    // darktable takes the limit only when the tag holds one value.
    let linear_response_limit = values(DngTag::LinearResponseLimit)
        .filter(|limit: &Vec<f32>| limit.len() == 1)
        .map(|limit| limit[0]);
    let color = DngColor {
        calibration_illuminants: [
            DngTag::CalibrationIlluminant1,
            DngTag::CalibrationIlluminant2,
            DngTag::CalibrationIlluminant3,
        ]
        .map(illuminant),
        color_matrices: [
            DngTag::ColorMatrix1,
            DngTag::ColorMatrix2,
            DngTag::ColorMatrix3,
        ]
        .map(values),
        camera_calibrations: [
            DngTag::CameraCalibration1,
            DngTag::CameraCalibration2,
            DngTag::CameraCalibration3,
        ]
        .map(values),
        analog_balance: values(DngTag::AnalogBalance),
    };
    let second_iso_rating = decoder
        .ifd(WellKnownIFD::Exif)
        .ok()
        .flatten()
        .and_then(|exif| {
            exif.get_entry(ExifTag::ISOSpeedRatings)
                .filter(|entry| entry.count() > 1)
                .map(|entry| entry.force_u16(1))
        });
    // darktable reads the user crop from `Exif.SubImage1`, the raw's IFD, else from
    // `Exif.Image`, where a DNG with no preview keeps its raw's tags.
    let raw_ifd = decoder.ifd(WellKnownIFD::Raw).ok().flatten();
    let user_crop = [raw_ifd.as_deref(), Some(&*root)]
        .into_iter()
        .flatten()
        .find_map(|ifd| ifd.get_entry(DngTag::DefaultUserCrop))
        .and_then(|entry| user_crop(&floats(entry)));
    let baseline_exposure = baseline_exposure(
        values(DngTag::BaselineExposure).as_deref(),
        values(DngTag::BaselineExposureOffset).as_deref(),
    );
    Some((
        color,
        linear_response_limit,
        second_iso_rating,
        user_crop,
        baseline_exposure,
    ))
}

/// darktable 5.8.0's `_check_baseline_exposure` (`src/common/exif.cc`): BaselineExposure
/// plus BaselineExposureOffset, each counted only where it holds one value, the sum clamped
/// to ±10 EV; 0 where neither is counted or the sum is not finite.
fn baseline_exposure(exposure: Option<&[f32]>, offset: Option<&[f32]>) -> f32 {
    let mut ev = 0.0_f32;
    let mut found = false;
    for tag in [exposure, offset].into_iter().flatten() {
        if let &[value] = tag {
            ev += value;
            found = true;
        }
    }
    if !found || !ev.is_finite() {
        return 0.0;
    }
    ev.clamp(-10.0, 10.0)
}

/// A tag's values as f32, as exiv2 reads them: one that is not finite, as a rational
/// with a zero denominator, as 0.
fn floats(entry: &Entry) -> Vec<f32> {
    (0..entry.count() as usize)
        .map(|i| {
            Some(entry.force_f32(i))
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        })
        .collect()
}

/// darktable's `_check_usercrop` (`src/common/exif.cc`): DefaultUserCrop's values, top,
/// left, bottom and right as fractions of the image, kept only where there are four, at
/// least one is off the default 0, 0, 1, 1, and they are more than 0.05 apart each way.
fn user_crop(values: &[f32]) -> Option<[f32; 4]> {
    let &[top, left, bottom, right] = values else {
        return None;
    };
    let off = top > 0.0 || left > 0.0 || bottom < 1.0 || right < 1.0;
    (off && bottom - top > 0.05 && right - left > 0.05).then_some([top, left, bottom, right])
}

impl CfaColor {
    /// The colour's letter, as CFA patterns are written: R, G, B, C, M, Y, W.
    pub fn letter(self) -> char {
        match self {
            CfaColor::Red => 'R',
            CfaColor::Green | CfaColor::FujiGreen => 'G',
            CfaColor::Blue => 'B',
            CfaColor::Cyan => 'C',
            CfaColor::Magenta => 'M',
            CfaColor::Yellow => 'Y',
            CfaColor::White => 'W',
            CfaColor::Unknown => '?',
        }
    }
}

fn cfa_color(color: CFAColor) -> CfaColor {
    match color {
        CFAColor::RED => CfaColor::Red,
        CFAColor::GREEN => CfaColor::Green,
        CFAColor::BLUE => CfaColor::Blue,
        CFAColor::CYAN => CfaColor::Cyan,
        CFAColor::MAGENTA => CfaColor::Magenta,
        CFAColor::YELLOW => CfaColor::Yellow,
        CFAColor::WHITE => CfaColor::White,
        CFAColor::FUJI_GREEN => CfaColor::FujiGreen,
        _ => CfaColor::Unknown,
    }
}

fn illuminant_from(illuminant: RawlerIlluminant) -> Illuminant {
    match illuminant {
        RawlerIlluminant::A => Illuminant::A,
        RawlerIlluminant::D50 => Illuminant::D50,
        RawlerIlluminant::D55 => Illuminant::D55,
        RawlerIlluminant::D65 => Illuminant::D65,
        RawlerIlluminant::D75 => Illuminant::D75,
        other => Illuminant::Other(other as u16),
    }
}

fn orientation_from(orientation: RawlerOrientation) -> Orientation {
    match orientation {
        RawlerOrientation::Normal => Orientation::Normal,
        RawlerOrientation::HorizontalFlip => Orientation::MirrorHorizontal,
        RawlerOrientation::Rotate180 => Orientation::Rotate180,
        RawlerOrientation::VerticalFlip => Orientation::MirrorVertical,
        RawlerOrientation::Transpose => Orientation::Transpose,
        RawlerOrientation::Rotate90 => Orientation::Rotate90,
        RawlerOrientation::Transverse => Orientation::Transverse,
        RawlerOrientation::Rotate270 => Orientation::Rotate270,
        RawlerOrientation::Unknown => Orientation::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use rawler::dng::writer::DngWriter;
    use rawler::dng::{DNG_VERSION_V1_4, DngCompression};
    use rawler::formats::tiff::Rational;

    use super::*;

    /// A small DNG from rawler's writer, its raw in a sub-IFD or in the first IFD, with
    /// no preview, and DefaultUserCrop's `crop`, top, left, bottom and right in
    /// thousandths, in the raw's IFD where there is one, and `in_root` in the first IFD.
    fn written_dng(on_root: bool, crop: Option<[u32; 4]>, in_root: Option<[u32; 4]>) -> Vec<u8> {
        let mut file = Cursor::new(Vec::new());
        let mut dng = DngWriter::new(&mut file, DNG_VERSION_V1_4).unwrap();
        let mut raw = if on_root {
            dng.subframe_on_root(0)
        } else {
            dng.subframe(0)
        };
        raw.rgb_image_u16(&[1000; 8 * 6 * 3], 8, 6, DngCompression::Uncompressed, 1)
            .unwrap();
        if let Some(crop) = crop {
            let values = crop.map(|n| Rational::new(n, 1000));
            raw.ifd_mut().add_tag(DngTag::DefaultUserCrop, values);
        }
        raw.finalize().unwrap();
        if let Some(crop) = in_root {
            let values = crop.map(|n| Rational::new(n, 1000));
            dng.root_ifd_mut().add_tag(DngTag::DefaultUserCrop, values);
        }
        dng.close().unwrap();
        file.into_inner()
    }

    /// A DNG whose Exif directory lies in its first [`EXIF_PREFIX`] bytes but whose
    /// DateTimeOriginal lies past them, which rawler skips on the start alone: the capture
    /// time comes from the whole file.
    #[test]
    fn a_capture_time_past_the_start_is_read_from_the_whole_file() {
        let mut file = Cursor::new(Vec::new());
        let mut dng = DngWriter::new(&mut file, DNG_VERSION_V1_4).unwrap();
        let mut raw = dng.subframe(0);
        raw.rgb_image_u16(&[1000; 8 * 6 * 3], 8, 6, DngCompression::Uncompressed, 1)
            .unwrap();
        raw.finalize().unwrap();
        let time = "2024:02:29 12:34:56";
        dng.exif_ifd_mut()
            .add_tag(ExifTag::DateTimeOriginal, time.to_owned());
        dng.close().unwrap();
        let mut file = file.into_inner();
        // The entry, as the writer writes it in the machine's byte order: the tag, ASCII,
        // 20 bytes, then the value's offset, moved past the start.
        let entry: Vec<u8> = [0x9003u16.to_ne_bytes(), 2u16.to_ne_bytes()]
            .concat()
            .into_iter()
            .chain(20u32.to_ne_bytes())
            .collect();
        let at = file.windows(8).position(|w| w == entry).unwrap() + 8;
        assert!(at < EXIF_PREFIX);
        let value = EXIF_PREFIX + 1024;
        file.resize(value, 0);
        file.extend(time.as_bytes());
        file.push(0);
        file[at..at + 4].copy_from_slice(&(value as u32).to_ne_bytes());

        let path = Path::new("past.dng");
        let exif = read_capture_exif_from(Cursor::new(&file), file.len() as u64, path).unwrap();

        let taken = exif.taken.expect("the capture time");
        assert_eq!((taken.year, taken.month, taken.day), (2024, 2, 29));
        assert_eq!((taken.hour, taken.minute, taken.second), (12, 34, 56));
        assert_eq!(read_exif(&file).unwrap().taken, Some(taken));
    }

    /// A RAF whose header places its metadata past the start is read on to the metadata's
    /// end before rawler is given it, never from the start first: rawler fails on the
    /// start and logs it.
    #[test]
    fn a_raf_with_its_metadata_past_the_start_is_read_to_its_end_at_once() {
        let mut file = vec![0u8; EXIF_PREFIX + 4096];
        file[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
        let at = EXIF_PREFIX as u32 + 1024;
        file[92..96].copy_from_slice(&at.to_be_bytes());
        file[96..100].copy_from_slice(&512u32.to_be_bytes());
        let end = u64::from(at) + 512;
        let len = file.len() as u64;
        assert_eq!(raf_metadata_end(&file[..EXIF_PREFIX], len), Some(end));

        let mut given = Vec::new();
        let _ = capture_exif(Cursor::new(&file), len, Path::new("a.raf"), &mut given);
        assert_eq!(given.first(), Some(&(end as usize)));

        // Its metadata inside the start, or a file of another format: read from the start.
        file[92..96].copy_from_slice(&200u32.to_be_bytes());
        assert_eq!(raf_metadata_end(&file[..EXIF_PREFIX], len), None);
        file[..15].copy_from_slice(b"II*\0\x08\0\0\0\0\0\0\0\0\0\0");
        file[92..96].copy_from_slice(&at.to_be_bytes());
        assert_eq!(raf_metadata_end(&file[..EXIF_PREFIX], len), None);
    }

    /// A RAF whose header places its metadata's end past the file, as a corrupt one may,
    /// is read on to the file's end, never told the metadata ends further.
    #[test]
    fn a_raf_whose_metadata_ends_past_the_file_is_read_to_the_file_s_end() {
        let mut file = vec![0u8; EXIF_PREFIX + 4096];
        file[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
        let at = EXIF_PREFIX as u32 + 1024;
        file[92..96].copy_from_slice(&at.to_be_bytes());
        file[96..100].copy_from_slice(&u32::MAX.to_be_bytes());
        let len = file.len() as u64;
        assert_eq!(raf_metadata_end(&file[..EXIF_PREFIX], len), Some(len));

        let mut given = Vec::new();
        let _ = capture_exif(Cursor::new(&file), len, Path::new("a.raf"), &mut given);
        assert_eq!(given.first(), Some(&(len as usize)));
    }

    /// darktable's `_check_usercrop`, on the values alone.
    #[test]
    fn user_crop_is_darktables_check() {
        // The default, and a box of 0.05 or less each way.
        assert_eq!(user_crop(&[0.0, 0.0, 1.0, 1.0]), None);
        assert_eq!(user_crop(&[0.0, 0.0, 0.05, 1.0]), None);
        assert_eq!(user_crop(&[0.0, 0.5, 1.0, 0.54]), None);
        assert_eq!(user_crop(&[0.5, 0.5, 0.52, 0.53]), None);
        // Three values, or five.
        assert_eq!(user_crop(&[0.1, 0.05, 0.9]), None);
        assert_eq!(user_crop(&[0.1, 0.05, 0.9, 0.95, 1.0]), None);
        // Kept: one edge off the default is enough.
        assert_eq!(
            user_crop(&[0.1, 0.05, 0.9, 0.95]),
            Some([0.1, 0.05, 0.9, 0.95])
        );
        assert_eq!(user_crop(&[0.0, 0.0, 1.0, 0.8]), Some([0.0, 0.0, 1.0, 0.8]));
    }

    /// DefaultUserCrop read from the raw's IFD before the first IFD, as darktable reads
    /// `Exif.SubImage1` before `Exif.Image`, and from the first IFD where the raw's has
    /// none, a DNG with no preview keeping its raw's tags there; none where the DNG has no
    /// such tag.
    #[test]
    fn a_dngs_default_user_crop_is_read() {
        let crop = [100, 50, 900, 950];
        let expected = Some([0.1, 0.05, 0.9, 0.95]);
        let other = [200, 100, 800, 900];
        let read = |on_root, crop, in_root| decode(&written_dng(on_root, crop, in_root)).unwrap();
        let in_raw = read(false, Some(crop), None);
        assert_eq!(in_raw.format, "DNG");
        assert_eq!(in_raw.user_crop, expected);
        // The raw's IFD first, where both hold one.
        let in_both = read(false, Some(crop), Some(other));
        assert_eq!(in_both.user_crop, expected);
        // The first IFD where the raw, in a sub-IFD, holds none.
        let in_first = read(false, None, Some(crop));
        assert_eq!(in_first.user_crop, expected);
        // The raw in the first IFD, with no preview.
        let raw_in_root = read(true, Some(crop), None);
        assert_eq!(raw_in_root.user_crop, expected);
        let none = read(false, None, None);
        assert_eq!(none.user_crop, None);
        // darktable's checks, as read: the default.
        let default = read(false, Some([0, 0, 1000, 1000]), None);
        assert_eq!(default.user_crop, None);
    }

    /// darktable 5.8.0's `_check_baseline_exposure`, on the values alone: each tag counted
    /// where it holds one value, their sum clamped to ±10 EV, 0 where neither is counted.
    #[test]
    fn baseline_exposure_is_darktables_check() {
        // BaselineExposure's values, BaselineExposureOffset's and the EV read.
        type Case<'a> = (Option<&'a [f32]>, Option<&'a [f32]>, f32);
        let cases: [Case; 10] = [
            (None, None, 0.0),
            (Some(&[0.9]), None, 0.9),
            (None, Some(&[-0.5]), -0.5),
            (Some(&[0.25]), Some(&[0.5]), 0.75),
            (Some(&[12.0]), None, 10.0),
            (Some(&[-8.0]), Some(&[-3.5]), -10.0),
            // Two values, or none, are not counted.
            (Some(&[1.0, 2.0]), None, 0.0),
            (Some(&[1.0, 2.0]), Some(&[0.5]), 0.5),
            (Some(&[]), None, 0.0),
            // Finite values whose sum is not.
            (Some(&[f32::MAX]), Some(&[f32::MAX]), 0.0),
        ];
        for (exposure, offset, expected) in cases {
            assert_eq!(
                baseline_exposure(exposure, offset),
                expected,
                "{exposure:?} {offset:?}"
            );
        }
    }

    /// BaselineExposure and BaselineExposureOffset read from a DNG's first IFD, as
    /// darktable 5.8.0 reads `Exif.Image`'s, and added, clamped; 0 where the DNG records
    /// neither.
    #[test]
    fn a_dngs_baseline_exposure_is_read() {
        use rawler::formats::tiff::SRational;
        let written = |exposure: Option<SRational>, offset: Option<SRational>| {
            let mut file = Cursor::new(Vec::new());
            let mut dng = DngWriter::new(&mut file, DNG_VERSION_V1_4).unwrap();
            let mut raw = dng.subframe(0);
            raw.rgb_image_u16(&[1000; 8 * 6 * 3], 8, 6, DngCompression::Uncompressed, 1)
                .unwrap();
            raw.finalize().unwrap();
            if let Some(exposure) = exposure {
                dng.root_ifd_mut()
                    .add_tag(DngTag::BaselineExposure, exposure);
            }
            if let Some(offset) = offset {
                dng.root_ifd_mut()
                    .add_tag(DngTag::BaselineExposureOffset, offset);
            }
            dng.close().unwrap();
            decode(&file.into_inner()).unwrap().baseline_exposure
        };
        let ev = |n, d| Some(SRational::new(n, d));
        for (exposure, offset, expected) in [
            (None, None, 0.0),
            // The Pixel 4a's.
            (ev(90, 100), None, 0.9),
            (None, ev(-1, 2), -0.5),
            (ev(25, 100), ev(1, 2), 0.75),
            (ev(12, 1), None, 10.0),
            (ev(-8, 1), ev(-7, 2), -10.0),
            // A zero denominator reads as 0, as exiv2's `toFloat` gives it.
            (ev(1, 0), ev(1, 4), 0.25),
        ] {
            assert_eq!(
                written(exposure, offset),
                expected,
                "{exposure:?} {offset:?}"
            );
        }
    }

    #[test]
    fn rejects_a_file_that_is_not_a_raw() {
        let err = decode(b"not a raw file at all").unwrap_err();
        assert!(matches!(err, Error::Decode(_)), "{err}");
    }

    #[test]
    fn reports_a_missing_file() {
        let err = decode_file("no/such/file.ARW").unwrap_err();
        assert!(matches!(err, Error::Read { .. }), "{err}");
    }

    #[test]
    fn lists_the_extensions_it_decodes_in_upper_case() {
        let extensions = extensions();
        for raw in ["ARW", "CR2", "CR3", "DNG", "NEF", "ORF", "RAF", "RW2"] {
            assert!(extensions.contains(&raw), "{raw}");
        }
        assert!(extensions.iter().all(|e| *e == e.to_uppercase()));
    }
}
