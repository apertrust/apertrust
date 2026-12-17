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

//! The camera's own picture of a raw, its embedded JPEG, which a thumbnail shows until
//! Apertrust's render of the photo arrives, as darktable shows it
//! (`dt_imageio_large_thumbnail`, then `dt_iop_flip_and_zoom_8` in `_init_8` of
//! `src/common/mipmap_cache.c`): read without decoding the mosaic, made smaller to the
//! size asked and turned upright by the photo's orientation, since the camera stores it as
//! the sensor sees it.
//!
//! rawler gives two pictures, a thumbnail (a DNG's) and a preview (most formats'); the
//! smaller that is at least the size asked is taken, and the larger where neither is. Its
//! ORF decoder gives neither, so an Olympus or OM System raw's preview is read from its
//! maker note here ([`olympus_preview`]).
//!
//! The disk cache keeps the pictures read here as JPEGs (decision 76): [`PREVIEW_VERSION`]
//! names how they were read, and [`read_jpeg`] reads one back, through rawler's own JPEG
//! decoder, so no decoder of its own is added.

use std::io::{Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use rawler::decoders::{
    Decoder, FormatHint, Orientation as RawlerOrientation, RawDecodeParams, RawMetadata,
};
use rawler::decompressors::decompress_strips;
use rawler::decompressors::jpeg::JpegDecompressor;
use rawler::formats::tiff::ifd::OffsetMode;
use rawler::formats::tiff::reader::TiffReader;
use rawler::formats::tiff::{GenericTiffReader, IFD, Value};
use rawler::rawsource::RawSource;
use rawler::tags::{ExifTag, TiffCommonTag};

use crate::highlight::{olympus_directory, olympus_note_start};
use crate::{EXIF_PREFIX, Error, Orientation, orientation_from, read_error, read_rest, read_start};

/// Olympus's CameraSettings directory in its maker note, and its PreviewImageValid,
/// PreviewImageStart and PreviewImageLength.
const OLYMPUS_CAMERA_SETTINGS: u16 = 0x2020;
const PREVIEW_VALID: u16 = 0x0100;
const PREVIEW_START: u16 = 0x0101;
const PREVIEW_LENGTH: u16 = 0x0102;

/// Pentax's PreviewImageSize, PreviewImageLength and PreviewImageStart in its maker note.
const PENTAX_PREVIEW_SIZE: u16 = 0x0002;
const PENTAX_PREVIEW_LENGTH: u16 = 0x0003;
const PENTAX_PREVIEW_START: u16 = 0x0004;

/// A picture in 8-bit RGBA, rows top to bottom, four bytes a pixel, upright.
#[derive(Clone, PartialEq, Eq)]
pub struct Preview {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The pixels are too many to print.
        write!(f, "Preview({}×{})", self.width, self.height)
    }
}

/// How the embedded picture is read: rawler's version, which reads it, and this module's
/// own, raised whenever [`read_preview`] would give another picture for the same file. A
/// cached thumbnail of another reading is read again (decision 76). A test holds the first
/// to `Cargo.lock`, so updating rawler fails until it is raised.
pub const PREVIEW_VERSION: &str = "rawler 0.8.0, preview 2";

/// The decoder's 16-bit RGB and the resulting RGBA together. Cached thumbnails need
/// far less; a corrupt JPEG header must not request tens of gigabytes before decoding.
const MAX_JPEG_BYTES: u64 = 512 * 1024 * 1024;

/// Reads the raw file's embedded picture, at most `longest` pixels on its longer side and
/// upright. `None` where the file holds none rawler reads; an error where the file cannot
/// be read or parsed. Only the parts of the file the picture needs are read, where its
/// format places them ([`read_preview_from`]).
pub fn read_preview_file(path: impl AsRef<Path>, longest: u32) -> Result<Option<Preview>, Error> {
    let path = path.as_ref();
    let file = std::fs::File::open(path).map_err(read_error(path))?;
    let len = file.metadata().map_err(read_error(path))?.len();
    read_preview_from(file, len, path, longest)
}

/// [`read_preview_file`]'s read of the raw `reader` gives, `len` bytes long, the file at
/// `path`: its first [`EXIF_PREFIX`] bytes, which hold the metadata, then only the parts
/// the picture lies in, as the metadata places them, so a thumbnail of a raw on a network
/// share does not read it whole. The whole file is read once instead where its format
/// places the picture in no way read cheaply, a CR3's, where rawler cannot read the
/// metadata from the start, an IIQ's, an X3F's or an older Pentax PEF's, or where a
/// part placed is uncompressed, a DNG's 8-bit thumbnail, or a picture placed does not
/// decode or its orientation cannot be read, a 3FR's, which `-d raw` says. It reads into
/// memory and never maps the file, whose map rawler asks to be read whole at once.
pub fn read_preview_from(
    mut reader: impl Read + Seek,
    len: u64,
    path: &Path,
    longest: u32,
) -> Result<Option<Preview>, Error> {
    let start = read_start(&mut reader, path)?;
    let source = |contents| RawSource::new_from_shared_vec(contents).with_path(path);
    if start.len() < EXIF_PREFIX {
        // The whole file.
        return read_preview_source(&source(Arc::new(start)), longest);
    }
    let start = Arc::new(start);
    if let Some(picture) = read_placed(&mut reader, &start, len, path, longest)? {
        return Ok(picture);
    }
    let start = Arc::try_unwrap(start).unwrap_or_else(|shared| (*shared).clone());
    reader
        .seek(SeekFrom::Start(start.len() as u64))
        .map_err(read_error(path))?;
    let whole = read_rest(&mut reader, start, len, path, "embedded picture")?;
    read_preview_source(&source(Arc::new(whole)), longest)
}

/// The embedded picture of the raw `reader` gives, `len` bytes long, read from `start`, its
/// first bytes, and the parts of the file its format places the picture in, at most
/// `longest` on its longer side and upright; `None` where the whole file is needed: the
/// format places none cheaply, rawler cannot read the metadata from `start`, or a picture
/// placed does not decode or comes with no orientation `start` gives.
fn read_placed(
    reader: &mut (impl Read + Seek),
    start: &Arc<Vec<u8>>,
    len: u64,
    path: &Path,
    longest: u32,
) -> Result<Option<Option<Preview>>, Error> {
    let longest = longest.max(1);
    let params = RawDecodeParams::default();
    let head = RawSource::new_from_shared_vec(Arc::clone(start)).with_path(path);
    // A parser bug on an odd file must not take the application down.
    let found = catch_unwind(AssertUnwindSafe(|| {
        let decoder = rawler::get_decoder(&head).ok()?;
        let parts = placed(decoder.format_hint(), &head)?;
        // Needed only where a picture comes.
        let orientation = decoder
            .raw_metadata(&head, &params)
            .ok()
            .map(|metadata| upright(&metadata));
        Some((decoder, orientation, parts))
    }));
    let Ok(Some((decoder, orientation, parts))) = found else {
        return Ok(None);
    };
    if parts.iter().any(|&(_, end)| end > len) {
        return Ok(None);
    }
    let end = parts.iter().map(|&(_, end)| end).max().unwrap_or(0);
    let source = if end <= start.len() as u64 {
        head
    } else {
        // The file's first `end` bytes, its start and the parts read, zeros between them,
        // where no picture lies.
        let mut contents = vec![0; end as usize];
        contents[..start.len()].copy_from_slice(start);
        for (from, to) in parts
            .iter()
            .map(|&(from, to)| (from.max(start.len() as u64), to))
        {
            if from >= to {
                continue;
            }
            reader
                .seek(SeekFrom::Start(from))
                .map_err(read_error(path))?;
            reader
                .read_exact(&mut contents[from as usize..to as usize])
                .map_err(read_error(path))?;
        }
        RawSource::new_from_shared_vec(Arc::new(contents)).with_path(path)
    };
    let read = catch_unwind(AssertUnwindSafe(|| {
        embedded(&*decoder, &source, &params, longest, false)
    }));
    // A picture placed that does not decode, or none from the parts placed, may be a part
    // missed, as may a picture whose orientation the start does not give.
    let Ok(read) = read else {
        return Ok(None);
    };
    match (read.picture, orientation) {
        _ if read.failed => Ok(None),
        (Some(picture), Some(orientation)) => {
            Ok(Some(Some(turn(&shrink(&picture, longest), orientation))))
        }
        (None, _) if parts.is_empty() => Ok(Some(None)),
        _ => Ok(None),
    }
}

/// The parts of the raw whose first bytes `head` holds that rawler reads its embedded
/// pictures from, as rawler 0.8.0's decoder of each `format` finds them in the metadata,
/// sorted, each from its first byte to the one past its last, those that touch merged;
/// none where the format holds no picture or keeps it in the metadata already read, as an
/// RW2 does. `None` where the format places its picture in no way read cheaply, a CR3's,
/// or the metadata does not parse from `head`.
///
/// `None` too where a part would be read uncompressed, as a CR2's first strip or a DNG's
/// 8-bit thumbnail may be ([`compressed`]): the parts not read are zeros, which a JPEG
/// fails to decode from, so a part placed wrongly falls back to the whole file
/// ([`Pictures::failed`]), but which uncompressed pixels decode from without an error, to
/// a black picture the cache would keep.
fn placed(format: FormatHint, head: &RawSource) -> Option<Vec<(u64, u64)>> {
    let tiff = || GenericTiffReader::new(&mut head.reader(), 0, 0, None, &[]).ok();
    let jpeg = |ifd: &IFD| {
        let at = |tag| ifd.get_entry(tag).map(|entry| entry.force_u64(0));
        Some((
            at(ExifTag::JPEGInterchangeFormat)?,
            at(ExifTag::JPEGInterchangeFormatLength)?,
        ))
    };
    let parts = match format {
        // The largest JPEG of a reduced-resolution IFD, else the first IFD's image.
        FormatHint::NEF | FormatHint::NRW => {
            let tiff = tiff()?;
            let jpegs = tiff.find_ifds_with_filter(|ifd| {
                ifd.get_new_sub_file_type() == Some(1)
                    && ifd.has_entry(ExifTag::JPEGInterchangeFormatLength)
            });
            match jpegs.into_iter().max_by_key(|ifd| {
                ifd.get_entry(ExifTag::JPEGInterchangeFormatLength)
                    .map(|entry| entry.force_u32(0))
            }) {
                Some(ifd) => vec![jpeg(ifd)?],
                None => image_parts(tiff.root_ifd())?,
            }
        }
        // The first IFD's JPEG, where it has one.
        FormatHint::ARW => jpeg(tiff()?.root_ifd()).into_iter().collect(),
        // The first IFD's one strip.
        FormatHint::CR2 | FormatHint::TFR => {
            let tiff = tiff()?;
            let ifd = tiff.root_ifd();
            compressed(ifd)?;
            let at = |tag| ifd.get_entry(tag).map(|entry| entry.force_u64(0));
            let offset = at(TiffCommonTag::StripOffsets)?;
            vec![(
                u64::from(ifd.base) + offset,
                at(TiffCommonTag::StripByteCounts)?,
            )]
        }
        // The thumbnail, the first IFD where it is a reduced-resolution one, and the
        // preview, the first such IFD of its SubIFDs.
        FormatHint::DNG => {
            let tiff = tiff()?;
            let root = tiff.root_ifd();
            let reduced = |ifd: &&IFD| {
                ifd.get_entry(TiffCommonTag::NewSubFileType)
                    .is_some_and(|entry| entry.force_u32(0) == 1)
            };
            let subs = root.get_sub_ifd_all(TiffCommonTag::SubIFDs);
            // rawler skips a SubIFD it cannot parse, as one past the start is: the preview
            // may be that one, so the start alone would give the thumbnail in its place.
            if let Some(listed) = root.get_entry(TiffCommonTag::SubIFDs) {
                let past = (0..listed.count() as usize)
                    .any(|i| u64::from(root.base) + listed.force_u64(i) >= head.buf().len() as u64);
                if past || subs.map_or(0, Vec::len) < listed.count() as usize {
                    return None;
                }
            }
            let preview = subs.and_then(|ifds| ifds.iter().find(reduced));
            let mut parts = Vec::new();
            for ifd in Some(root).filter(reduced).into_iter().chain(preview) {
                parts.extend(image_parts(ifd)?);
            }
            parts
        }
        // PreviewImageStart in the maker note, from the maker note's start.
        FormatHint::PEF => {
            let tiff = tiff()?;
            let exif = tiff.find_first_ifd_with_tag(ExifTag::MakerNotes)?;
            let note = exif
                .parse_makernote(&mut head.reader(), OffsetMode::Absolute, &[])
                .ok()??;
            let note_start = exif
                .get_entry(ExifTag::MakerNotes)
                .and_then(|entry| entry.offset())
                .unwrap_or(0) as u64;
            let at = |tag| note.get_entry(tag).map(|entry| entry.force_u64(0));
            match (
                note.get_entry(PENTAX_PREVIEW_SIZE),
                at(PENTAX_PREVIEW_LENGTH),
                at(PENTAX_PREVIEW_START),
            ) {
                (Some(_), Some(length), Some(start)) if length > 0 && start > 0 => {
                    vec![(note_start + start, length)]
                }
                _ => Vec::new(),
            }
        }
        // The JPEG the header places, its offset and length at 84.
        FormatHint::RAF => {
            let header = head.subview(84, 8).ok()?;
            let offset = u32::from_be_bytes(*header.first_chunk()?);
            let length = u32::from_be_bytes(*header.last_chunk()?);
            vec![(offset.into(), length.into())]
        }
        // In the first IFD, read with the metadata.
        FormatHint::RW2 => Vec::new(),
        // In the movie's track, whose boxes reach the file's end.
        FormatHint::CR3 => return None,
        // rawler reads no picture of these; an Olympus raw's preview is placed by its
        // maker note ([`olympus_preview`]).
        FormatHint::Unknown
        | FormatHint::CRW
        | FormatHint::ARI
        | FormatHint::DCR
        | FormatHint::DCS
        | FormatHint::ERF
        | FormatHint::IIQ
        | FormatHint::KDC
        | FormatHint::MEF
        | FormatHint::MOS
        | FormatHint::MRW
        | FormatHint::ORF
        | FormatHint::QTK
        | FormatHint::SRW
        | FormatHint::X3F => olympus_place(head).into_iter().collect(),
    };
    let mut parts: Vec<(u64, u64)> = parts
        .into_iter()
        .map(|(offset, length)| Some((offset, offset.checked_add(length)?)))
        .collect::<Option<_>>()?;
    parts.sort_unstable();
    parts.dedup_by(|next, kept| {
        let touches = next.0 <= kept.1;
        if touches {
            kept.1 = kept.1.max(next.1);
        }
        touches
    });
    Some(parts)
}

/// The offsets and lengths of the image `ifd` holds in strips, from its base, or in tiles,
/// as rawler reads them; `None` where it holds neither or holds it uncompressed
/// ([`compressed`]).
fn image_parts(ifd: &IFD) -> Option<Vec<(u64, u64)>> {
    compressed(ifd)?;
    let (offsets, counts, base) = if ifd.has_entry(TiffCommonTag::StripOffsets) {
        (
            ifd.get_entry(TiffCommonTag::StripOffsets)?,
            ifd.get_entry(TiffCommonTag::StripByteCounts)?,
            u64::from(ifd.base),
        )
    } else {
        (
            ifd.get_entry(TiffCommonTag::TileOffsets)?,
            ifd.get_entry(TiffCommonTag::TileByteCounts)?,
            0,
        )
    };
    let count = offsets.count().min(counts.count()) as usize;
    Some(
        (0..count)
            .map(|i| (base + offsets.force_u64(i), counts.force_u64(i)))
            .collect(),
    )
}

/// `Some` where the image `ifd` holds is compressed, `None` where its Compression is 1 or
/// missing, which rawler reads as uncompressed: such pixels decode from any bytes, so a part
/// [`placed`] wrongly would give a wrong picture with no error.
fn compressed(ifd: &IFD) -> Option<()> {
    let compression = ifd.get_entry(TiffCommonTag::Compression)?.force_u32(0);
    (compression != 1).then_some(())
}

/// Reads a raw file's embedded picture from its contents, as [`read_preview_file`].
pub fn read_preview(file: &[u8], longest: u32) -> Result<Option<Preview>, Error> {
    read_preview_source(&RawSource::new_from_slice(file), longest)
}

pub(crate) fn read_preview_source(
    source: &RawSource,
    longest: u32,
) -> Result<Option<Preview>, Error> {
    read_source(source, longest, false).map(|(picture, _)| picture)
}

/// The embedded picture as [`read_preview_file`] reads it, with the stored size of the
/// largest the file holds; `None` for both where it holds none.
pub type Embedded = (Option<Preview>, Option<(u32, u32)>);

/// Reads the raw file's embedded picture as [`read_preview_file`] does, with the size of the
/// largest the file holds as it is stored, before it is made smaller or turned upright:
/// what darktable's `dt_imageio_large_thumbnail` gives `_init_8` to compare. `None` for
/// both where the file holds none rawler reads.
pub fn read_embedded_file(path: impl AsRef<Path>, longest: u32) -> Result<Embedded, Error> {
    let path = path.as_ref();
    let source = RawSource::new(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    read_source(&source, longest, true)
}

/// The embedded picture at most `longest` on its longer side, upright, and where `sized`
/// the stored size of the largest the file holds, which reads both of rawler's pictures.
pub(crate) fn read_source(
    source: &RawSource,
    longest: u32,
    sized: bool,
) -> Result<Embedded, Error> {
    let longest = longest.max(1);
    // A parser bug on an odd file must not take the application down.
    let read = catch_unwind(AssertUnwindSafe(|| {
        let decoder = rawler::get_decoder(source).map_err(|e| Error::Decode(e.to_string()))?;
        let params = RawDecodeParams::default();
        let orientation = decoder
            .raw_metadata(source, &params)
            .map_or(Orientation::Normal, |metadata| upright(&metadata));
        let read = embedded(&*decoder, source, &params, longest, sized);
        Ok::<_, Error>((
            read.picture.map(|picture| (picture, orientation)),
            read.size,
        ))
    }))
    .map_err(|_| Error::Decode("the decoder panicked reading the embedded picture".to_owned()))??;
    let (read, size) = read;
    let picture = read.map(|(picture, orientation)| turn(&shrink(&picture, longest), orientation));
    Ok((picture, size))
}

/// How the photo is to be shown, from its EXIF Orientation tag, as darktable and the decode
/// read it; `Normal` where it records none.
fn upright(metadata: &RawMetadata) -> Orientation {
    metadata
        .exif
        .orientation
        .map_or(Orientation::Normal, |tag| {
            orientation_from(RawlerOrientation::from_u16(tag))
        })
}

/// What [`embedded`] reads of a raw: its picture, the stored size of the larger where asked,
/// and whether rawler failed to decode a picture the file holds, which a read of only parts
/// of the file takes for a part missed.
struct Pictures {
    picture: Option<Preview>,
    size: Option<(u32, u32)>,
    failed: bool,
}

/// The smaller of the file's thumbnail and preview that is at least `longest` on its longer
/// side, else the larger; a picture rawler fails to decode counts as none. The thumbnail is
/// the smaller by its nature, so the preview is decoded only where it is not enough, unless
/// `sized` asks for the stored size of the larger too: then each is decoded once, and the
/// size comes with the choice.
fn embedded(
    decoder: &dyn Decoder,
    source: &RawSource,
    params: &RawDecodeParams,
    longest: u32,
    sized: bool,
) -> Pictures {
    let mut failed = false;
    // rawler's pictures are the `image` crate's, read here without naming its types.
    macro_rules! rgba {
        ($picture:expr) => {
            match $picture {
                Ok(picture) => picture.map(|picture| {
                    let rgba = picture.to_rgba8();
                    Preview {
                        width: rgba.width(),
                        height: rgba.height(),
                        pixels: rgba.into_raw(),
                    }
                }),
                Err(_) => {
                    failed = true;
                    None
                }
            }
        };
    }
    let side = |p: &Preview| p.width.max(p.height);
    let thumbnail = rgba!(decoder.thumbnail_image(source, params)).filter(|p| side(p) > 0);
    let enough = |p: &&Preview| side(p) >= longest;
    if !sized && let Some(thumbnail) = thumbnail.as_ref().filter(enough) {
        return Pictures {
            picture: Some(thumbnail.clone()),
            size: None,
            failed,
        };
    }
    let preview = rgba!(decoder.preview_image(source, params))
        .filter(|p| side(p) > 0)
        .or_else(|| olympus_preview(source).filter(|_| thumbnail.is_none()));
    let larger = match (&thumbnail, &preview) {
        (Some(thumbnail), Some(preview)) if side(thumbnail) > side(preview) => Some(thumbnail),
        (thumbnail, preview) => preview.as_ref().or(thumbnail.as_ref()),
    };
    let size = larger.map(|larger| (larger.width, larger.height));
    let picture = match thumbnail.as_ref().filter(enough) {
        Some(thumbnail) => Some(thumbnail.clone()),
        None => larger.cloned(),
    };
    Pictures {
        picture,
        size: size.filter(|_| sized),
        failed,
    }
}

/// The preview an Olympus or OM System raw holds, which rawler's ORF decoder does not
/// give: the JPEG that CameraSettings in the maker note places by its PreviewImageStart,
/// from the maker note's start, and PreviewImageLength, as Exiv2 reads it. `None` for any
/// other raw, a raw whose maker note does not place one, or a JPEG that does not decode.
fn olympus_preview(source: &RawSource) -> Option<Preview> {
    let (start, length) = olympus_place(source)?;
    let jpeg = source.subview(start, length).ok()?;
    read_jpeg(jpeg).ok()
}

/// The offset and length of the preview an Olympus or OM System raw `source` holds, as
/// [`olympus_preview`] reads it; `None` for any other raw or a raw whose maker note does
/// not place one.
fn olympus_place(source: &RawSource) -> Option<(u64, u64)> {
    let mut reader = source.reader();
    let tiff = GenericTiffReader::new(&mut reader, 0, 0, None, &[]).ok()?;
    let exif = tiff.root_ifd().get_sub_ifd(ExifTag::ExifOffset)?;
    let Value::Undefined(data) = &exif.get_entry(ExifTag::MakerNotes)?.value else {
        return None;
    };
    if !(data.starts_with(b"OLYMPUS\0") || data.starts_with(b"OM SYSTEM\0")) {
        return None;
    }
    let settings = olympus_directory(&mut reader, exif, data, OLYMPUS_CAMERA_SETTINGS)?;
    let value = |tag: u16| settings.get_entry(tag).map(|entry| entry.force_u32(0));
    if value(PREVIEW_VALID) == Some(0) {
        return None;
    }
    let start = u64::from(olympus_note_start(exif)?) + u64::from(value(PREVIEW_START)?);
    let length = u64::from(value(PREVIEW_LENGTH)?);
    Some((start, length))
}

/// `picture` at most `longest` pixels on its longer side, each pixel the mean of those
/// under it; never made larger.
fn shrink(picture: &Preview, longest: u32) -> Preview {
    let (width, height) = (picture.width, picture.height);
    let side = width.max(height);
    if side <= longest {
        return picture.clone();
    }
    let scale = f64::from(longest) / f64::from(side);
    let to = |n: u32| ((f64::from(n) * scale).round() as u32).clamp(1, longest);
    let (w, h) = (to(width), to(height));
    // The source columns and rows under each pixel: at least one each.
    let spans = |from: u32, to: u32| -> Vec<(usize, usize)> {
        (0..to)
            .map(|i| {
                let start = (u64::from(i) * u64::from(from) / u64::from(to)) as usize;
                let end = (u64::from(i + 1) * u64::from(from) / u64::from(to)) as usize;
                (start, end.max(start + 1))
            })
            .collect()
    };
    let (columns, rows) = (spans(width, w), spans(height, h));
    let stride = width as usize * 4;
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    let mut sums = vec![0u64; w as usize * 4];
    for &(top, bottom) in &rows {
        sums.fill(0);
        for row in picture.pixels[top * stride..bottom * stride].chunks_exact(stride) {
            for (x, &(left, right)) in columns.iter().enumerate() {
                for pixel in row[left * 4..right * 4].as_chunks::<4>().0 {
                    for (sum, &value) in sums[x * 4..x * 4 + 4].iter_mut().zip(pixel) {
                        *sum += u64::from(value);
                    }
                }
            }
        }
        for (x, &(left, right)) in columns.iter().enumerate() {
            let count = ((right - left) * (bottom - top)) as u64;
            for &sum in &sums[x * 4..x * 4 + 4] {
                pixels.push(((sum + count / 2) / count) as u8);
            }
        }
    }
    Preview {
        width: w,
        height: h,
        pixels,
    }
}

/// Reads a baseline JPEG of three components, as the cache writes thumbnails, into 8-bit
/// RGBA, alpha opaque, through rawler's JPEG decoder; an error where it is none, another
/// kind, or does not end with its end marker, as one cut short does, which the decoder
/// would read without a word. The decoded RGB and RGBA together may use at most 512 MiB.
pub fn read_jpeg(jpeg: &[u8]) -> Result<Preview, Error> {
    if !jpeg.ends_with(&[0xFF, 0xD9]) {
        return Err(Error::Decode("a JPEG cut short".to_owned()));
    }
    let (width, height) =
        jpeg_size(jpeg).ok_or_else(|| Error::Decode("not a JPEG with a frame".to_owned()))?;
    let decoded_bytes = u64::from(width) * u64::from(height) * 10;
    if decoded_bytes > MAX_JPEG_BYTES {
        return Err(Error::Decode(format!(
            "JPEG preview is too large: {decoded_bytes} decoded bytes"
        )));
    }
    let (w, h) = (width as usize, height as usize);
    // One strip of every row, so the picture is decoded once.
    let decode = || decompress_strips::<u16, _>(jpeg, w * 3, h, false, h, JpegDecompressor::new());
    let rgb = catch_unwind(AssertUnwindSafe(decode))
        .map_err(|_| Error::Decode("the JPEG decoder panicked".to_owned()))?
        .map_err(Error::Decode)?;
    let mut pixels = Vec::with_capacity(w * h * 4);
    for rgb in rgb.data.as_chunks::<3>().0 {
        // 8-bit samples, held in 16 bits unscaled.
        pixels.extend(rgb.iter().map(|&v| v.min(255) as u8));
        pixels.push(255);
    }
    Ok(Preview {
        width,
        height,
        pixels,
    })
}

/// A JPEG's width and height from its frame header, a baseline, extended or progressive
/// one's; `None` where there is none before the scan.
fn jpeg_size(jpeg: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    loop {
        let (&[0xFF, marker], rest) = jpeg.get(at..)?.split_first_chunk::<2>()? else {
            return None;
        };
        let length = usize::from(u16::from_be_bytes(*rest.first_chunk::<2>()?));
        if matches!(marker, 0xC0..=0xC2) {
            // Length, precision, then the height and the width.
            let height = u16::from_be_bytes(*rest.get(3..)?.first_chunk::<2>()?);
            let width = u16::from_be_bytes(*rest.get(5..)?.first_chunk::<2>()?);
            return (width > 0 && height > 0).then_some((width.into(), height.into()));
        }
        if marker == 0xDA {
            return None;
        }
        at += 2 + length;
    }
}

/// `picture` turned upright by `orientation`, the EXIF Orientation's transform from the
/// stored picture to the one shown.
fn turn(picture: &Preview, orientation: Orientation) -> Preview {
    let (width, height) = (picture.width as usize, picture.height as usize);
    if matches!(orientation, Orientation::Normal | Orientation::Unknown) {
        return picture.clone();
    }
    // A turn by a quarter swaps the sides.
    let quarter = matches!(
        orientation,
        Orientation::Transpose
            | Orientation::Rotate90
            | Orientation::Transverse
            | Orientation::Rotate270
    );
    let (w, h) = if quarter {
        (height, width)
    } else {
        (width, height)
    };
    // Each pixel shown at (x, y) is the stored one at `from(x, y)`.
    let from = |x: usize, y: usize| match orientation {
        Orientation::Normal | Orientation::Unknown => (x, y),
        Orientation::MirrorHorizontal => (width - 1 - x, y),
        Orientation::Rotate180 => (width - 1 - x, height - 1 - y),
        Orientation::MirrorVertical => (x, height - 1 - y),
        Orientation::Transpose => (y, x),
        // A quarter turn clockwise.
        Orientation::Rotate90 => (y, height - 1 - x),
        Orientation::Transverse => (width - 1 - y, height - 1 - x),
        // A quarter turn anticlockwise.
        Orientation::Rotate270 => (width - 1 - y, x),
    };
    let mut pixels = Vec::with_capacity(picture.pixels.len());
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = from(x, y);
            let at = (sy * width + sx) * 4;
            pixels.extend_from_slice(&picture.pixels[at..at + 4]);
        }
    }
    Preview {
        width: w as u32,
        height: h as u32,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use rawler::dng::writer::DngWriter;
    use rawler::dng::{DNG_VERSION_V1_4, DngCompression};

    use super::*;

    /// A DNG of rawler's writer with an 8 by 6 thumbnail in its first IFD, then its raw and
    /// a 32 by 24 preview in SubIFDs, each compressed, the preview's directory moved past
    /// the first [`EXIF_PREFIX`] bytes.
    fn dng_with_its_preview_past_the_start() -> Vec<u8> {
        let mut file = Cursor::new(Vec::new());
        let mut dng = DngWriter::new(&mut file, DNG_VERSION_V1_4).unwrap();
        let mut thumbnail = dng.subframe_on_root(1);
        thumbnail
            .rgb_image_u8(&[40; 8 * 6 * 3], 8, 6, DngCompression::Lossless, 1)
            .unwrap();
        thumbnail.finalize().unwrap();
        let mut raw = dng.subframe(0);
        raw.rgb_image_u16(&[1000; 8 * 6 * 3], 8, 6, DngCompression::Lossless, 1)
            .unwrap();
        raw.finalize().unwrap();
        let mut preview = dng.subframe(1);
        preview
            .rgb_image_u8(&[200; 32 * 24 * 3], 32, 24, DngCompression::Lossless, 1)
            .unwrap();
        preview.finalize().unwrap();
        dng.close().unwrap();
        let mut file = file.into_inner();
        let tiff = GenericTiffReader::new(&mut Cursor::new(&file), 0, 0, None, &[]).unwrap();
        let listed = tiff.root_ifd().get_entry(TiffCommonTag::SubIFDs).unwrap();
        let (count, array) = (listed.count() as usize, listed.offset().unwrap());
        assert_eq!(count, 2);
        // The second listed, the preview: its count of entries, them, the next offset.
        let at = listed.force_u64(1) as usize;
        let entries = usize::from(u16::from_ne_bytes([file[at], file[at + 1]]));
        let directory = file[at..at + 2 + 12 * entries + 4].to_vec();
        let moved = EXIF_PREFIX + 1024;
        file.resize(moved, 0);
        file.extend(directory);
        file[array + 4..array + 8].copy_from_slice(&(moved as u32).to_ne_bytes());
        file
    }

    #[test]
    fn a_dng_whose_preview_lies_past_the_start_is_read_whole() {
        let file = dng_with_its_preview_past_the_start();
        let whole = read_preview(&file, 32).unwrap().unwrap();
        assert_eq!((whole.width, whole.height), (32, 24));
        let path = Path::new("past.dng");

        let read = read_preview_from(Cursor::new(&file), file.len() as u64, path, 32);

        assert_eq!(read.unwrap(), Some(whole));
    }

    /// A picture 3 wide and 2 high whose pixels are numbered 1 to 6 in reading order, each
    /// pixel's four bytes its number.
    ///
    /// ```text
    /// 1 2 3
    /// 4 5 6
    /// ```
    fn numbered() -> Preview {
        Preview {
            width: 3,
            height: 2,
            pixels: (1..=6u8).flat_map(|n| [n; 4]).collect(),
        }
    }

    /// The pixels' numbers in reading order, and the size.
    fn numbers(picture: &Preview) -> (u32, u32, Vec<u8>) {
        let numbers = picture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0])
            .collect();
        (picture.width, picture.height, numbers)
    }

    /// A TIFF file whose Exif IFD holds a maker note starting `make`, in Olympus's layout, and
    /// whose CameraSettings place a JPEG after it by `valid`, then its start from the
    /// maker note's and its length.
    fn olympus(make: &[u8; 8], valid: u16, jpeg: &[u8]) -> Vec<u8> {
        let entry = |tag: u16, kind: u16, value: u32| {
            [tag.to_le_bytes(), kind.to_le_bytes()]
                .into_iter()
                .flatten()
                .chain(1u32.to_le_bytes())
                .chain(value.to_le_bytes())
                .collect::<Vec<u8>>()
        };
        // The note: its header, one IFD with CameraSettings at 30, which is 42 long.
        let mut note = make.to_vec();
        note.extend(b"II\x03\x00");
        note.extend(1u16.to_le_bytes());
        note.extend(entry(0x2020, 4, 30));
        note.extend(0u32.to_le_bytes());
        note.extend(3u16.to_le_bytes());
        note.extend(entry(0x0100, 3, valid.into()));
        note.extend(entry(0x0101, 4, 72));
        note.extend(entry(0x0102, 4, jpeg.len() as u32));
        note.extend(0u32.to_le_bytes());
        assert_eq!(note.len(), 72);
        let mut file = b"II*\x00\x08\x00\x00\x00".to_vec();
        file.extend(1u16.to_le_bytes());
        file.extend(entry(0x8769, 4, 26));
        file.extend(0u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        let mut maker_note = entry(0x927c, 7, 44);
        maker_note[4..8].copy_from_slice(&72u32.to_le_bytes());
        file.extend(maker_note);
        file.extend(0u32.to_le_bytes());
        assert_eq!(file.len(), 44);
        file.extend(note);
        file.extend(jpeg);
        file
    }

    const FOUR_BY_TWO: &[u8] = include_bytes!("../tests/corpus/four-by-two.jpg");

    #[test]
    fn an_olympus_raw_s_preview_is_read_from_its_maker_note() {
        let file = olympus(b"OLYMPUS\0", 1, FOUR_BY_TWO);
        let picture = olympus_preview(&RawSource::new_from_slice(&file)).unwrap();
        assert_eq!((picture.width, picture.height), (4, 2));
        assert!(picture.pixels[0] > 150 && picture.pixels[1] < 80);
    }

    #[test]
    fn no_olympus_preview_is_read_where_the_note_says_none_or_is_another_make() {
        let invalid = olympus(b"OLYMPUS\0", 0, FOUR_BY_TWO);
        let other = olympus(b"SONY DSC", 1, FOUR_BY_TWO);
        let cut = olympus(b"OLYMPUS\0", 1, &FOUR_BY_TWO[..100]);
        for file in [invalid, other, cut] {
            assert!(olympus_preview(&RawSource::new_from_slice(&file)).is_none());
        }
    }

    #[test]
    fn each_orientation_turns_the_stored_picture_upright() {
        let cases = [
            (Orientation::Normal, (3, 2, vec![1, 2, 3, 4, 5, 6])),
            (Orientation::Unknown, (3, 2, vec![1, 2, 3, 4, 5, 6])),
            (
                Orientation::MirrorHorizontal,
                (3, 2, vec![3, 2, 1, 6, 5, 4]),
            ),
            (Orientation::Rotate180, (3, 2, vec![6, 5, 4, 3, 2, 1])),
            (Orientation::MirrorVertical, (3, 2, vec![4, 5, 6, 1, 2, 3])),
            // Across the main diagonal.
            (Orientation::Transpose, (2, 3, vec![1, 4, 2, 5, 3, 6])),
            // A quarter turn clockwise: the left column becomes the top row, read upwards.
            (Orientation::Rotate90, (2, 3, vec![4, 1, 5, 2, 6, 3])),
            // Across the other diagonal.
            (Orientation::Transverse, (2, 3, vec![6, 3, 5, 2, 4, 1])),
            // A quarter turn anticlockwise: the right column becomes the top row.
            (Orientation::Rotate270, (2, 3, vec![3, 6, 2, 5, 1, 4])),
        ];
        for (orientation, expected) in cases {
            assert_eq!(
                numbers(&turn(&numbered(), orientation)),
                expected,
                "{orientation:?}"
            );
        }
    }

    #[test]
    fn a_quarter_turn_and_its_opposite_give_the_picture_back() {
        let picture = numbered();
        let back = turn(
            &turn(&picture, Orientation::Rotate90),
            Orientation::Rotate270,
        );
        assert_eq!(back, picture);
    }

    #[test]
    fn a_picture_is_made_smaller_by_the_mean_of_the_pixels_under_each() {
        // 4 × 2, two grey levels on the left and right halves.
        let picture = Preview {
            width: 4,
            height: 2,
            pixels: [10u8, 10, 30, 30, 10, 10, 30, 30]
                .iter()
                .flat_map(|&v| [v, v, v, 255])
                .collect(),
        };

        let small = shrink(&picture, 2);

        assert_eq!((small.width, small.height), (2, 1));
        assert_eq!(small.pixels, [10, 10, 10, 255, 30, 30, 30, 255]);
        // Never larger, and a picture that fits stays as it is.
        assert_eq!(shrink(&picture, 8), picture);
        // A long thin one keeps a row.
        let thin = Preview {
            width: 100,
            height: 1,
            pixels: vec![7; 400],
        };
        let small = shrink(&thin, 10);
        assert_eq!((small.width, small.height), (10, 1));
        assert!(small.pixels.iter().all(|&v| v == 7));
    }

    #[test]
    fn a_file_that_is_no_raw_is_an_error() {
        assert!(matches!(
            read_preview(b"not a raw", 256),
            Err(Error::Decode(_))
        ));
    }

    /// The reading's version names the rawler that `Cargo.lock` holds, so updating rawler
    /// fails here until the version is raised and cached thumbnails are read again.
    #[test]
    fn the_preview_version_names_the_rawler_in_use() {
        let lock = include_str!("../../../Cargo.lock");
        let rawler = lock
            .split("\n[[package]]\n")
            .find_map(|package| package.strip_prefix("name = \"rawler\"\nversion = \""))
            .and_then(|rest| rest.split('"').next())
            .expect("rawler in Cargo.lock");
        assert!(
            PREVIEW_VERSION.starts_with(&format!("rawler {rawler}, ")),
            "{PREVIEW_VERSION} for rawler {rawler}: raise it"
        );
    }

    /// What is no JPEG, or one cut short, is an error, never a panic.
    #[test]
    fn what_is_no_jpeg_is_an_error() {
        assert!(read_jpeg(b"").is_err());
        assert!(read_jpeg(b"not a jpeg").is_err());
        // A start and a frame header of 2 by 1, and no scan.
        let header = [
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x01, 0x00, 0x02, 0x03,
        ];
        assert_eq!(jpeg_size(&header), Some((2, 1)));
        assert!(read_jpeg(&header).is_err());
        assert_eq!(jpeg_size(&header[..9]), None);
    }

    #[test]
    fn oversized_jpeg_headers_are_rejected_before_decoder_allocation() {
        let header = [
            0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0xff, 0xff, 0xff, 0xff, 3, 1, 0x11, 0, 2, 0x11, 0, 3,
            0x11, 0, 0xff, 0xd9,
        ];
        assert_eq!(jpeg_size(&header), Some((65535, 65535)));
        assert!(
            matches!(read_jpeg(&header), Err(Error::Decode(message)) if message.contains("too large"))
        );
    }
}
