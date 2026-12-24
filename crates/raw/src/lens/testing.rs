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

//! What the lens readers' tests share: little-endian TIFFs made by hand, an IFD0 and
//! optionally one SubIFD, as an ARW and a DNG hold their raw image, and the directories
//! they are made of.

use rawler::tags::TiffCommonTag;

/// One entry of a hand-made TIFF: its tag, TIFF type and count, and its values' bytes,
/// little-endian.
#[derive(Debug, Clone)]
pub(super) struct Field {
    pub tag: u16,
    pub kind: u16,
    pub count: u32,
    pub bytes: Vec<u8>,
}

impl Field {
    /// SSHORT values, each kept to its low 16 bits.
    pub fn sshorts(tag: impl Into<u16>, values: &[i64]) -> Self {
        Self {
            tag: tag.into(),
            kind: 8,
            count: values.len() as u32,
            bytes: values
                .iter()
                .flat_map(|&value| (value as i16).to_le_bytes())
                .collect(),
        }
    }

    /// One LONG, as a directory's pointer to another is stored.
    pub fn long(tag: impl Into<u16>, value: u32) -> Self {
        Self {
            tag: tag.into(),
            kind: 4,
            count: 1,
            bytes: value.to_le_bytes().to_vec(),
        }
    }

    /// FLOAT values, as Olympus's maker note stores its corrections.
    pub fn floats(tag: impl Into<u16>, values: &[f32]) -> Self {
        Self {
            tag: tag.into(),
            kind: 11,
            count: values.len() as u32,
            bytes: values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        }
    }

    /// UNDEFINED bytes, as a DNG's opcode lists are stored.
    pub fn undefined(tag: impl Into<u16>, bytes: &[u8]) -> Self {
        Self {
            tag: tag.into(),
            kind: 7,
            count: bytes.len() as u32,
            bytes: bytes.to_vec(),
        }
    }
}

/// One IFD's entries: a SubIFDs entry at `sub_ifd`'s offset if given, then each field,
/// inline where it fits in four bytes and otherwise appended to `data`, which starts at
/// `data_start` in the file, or in whatever the directory's offsets are relative to.
pub(super) fn directory(
    fields: &[Field],
    sub_ifd: Option<u32>,
    data_start: usize,
    data: &mut Vec<u8>,
) -> Vec<u8> {
    let mut entries: Vec<(u16, u16, u32, [u8; 4])> = Vec::new();
    if let Some(offset) = sub_ifd {
        entries.push((TiffCommonTag::SubIFDs.into(), 4, 1, offset.to_le_bytes()));
    }
    for field in fields {
        let mut inline = [0; 4];
        if field.bytes.len() <= 4 {
            inline[..field.bytes.len()].copy_from_slice(&field.bytes);
        } else {
            inline = ((data_start + data.len()) as u32).to_le_bytes();
            data.extend(&field.bytes);
        }
        entries.push((field.tag, field.kind, field.count, inline));
    }
    entries.sort_by_key(|entry| entry.0);
    let mut out = (entries.len() as u16).to_le_bytes().to_vec();
    for (tag, kind, count, inline) in entries {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(inline);
    }
    out.extend(0u32.to_le_bytes());
    out
}

/// A little-endian TIFF whose IFD0 holds `ifd0`'s fields and, with `sub`, a SubIFD holding
/// its fields.
pub(super) fn tiff(ifd0: &[Field], sub: Option<&[Field]>) -> Vec<u8> {
    let size = |entries: usize| 2 + 12 * entries + 4;
    let sub_at = 8 + size(ifd0.len() + usize::from(sub.is_some()));
    let data_start = sub_at + sub.map_or(0, |fields| size(fields.len()));
    let mut data = Vec::new();
    let link = sub.is_some().then_some(sub_at as u32);
    let root = directory(ifd0, link, data_start, &mut data);
    let sub = sub.map_or_else(Vec::new, |fields| {
        directory(fields, None, data_start, &mut data)
    });
    [&b"II*\0"[..], &8u32.to_le_bytes(), &root, &sub, &data].concat()
}
