// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2025  darktable developers (ported from src/common/variables.c and src/gui/gtkentry.c)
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

//! The variables a pattern names, one dotted name each, with what each expands to ([`Key`]):
//! darktable's `_get_base_value`'s, Apertrust's two of D7 and its own folder open and
//! Import name (decision 85), in darktable's list with its descriptions
//! (`_default_path_compl_list` in `src/gui/gtkentry.c`). darktable's older spellings, with
//! underscores or under other names, are not read (`docs/ports/variables.md`).

use std::fmt;

use serde::{Deserialize, Serialize};

/// What a variable expands to: one for each of `_get_base_value`'s branches that Apertrust
/// reads, a name each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    // The export's time, darktable's `time`: the local time as the export starts.
    YearShort,
    Year,
    MonthShort,
    MonthLong,
    Month,
    Day,
    HourAmPm,
    Hour,
    Minute,
    Second,
    Msec,
    // The photo's EXIF time.
    ExifDateRegional,
    ExifTimeRegional,
    ExifYearShort,
    ExifYear,
    ExifMonthShort,
    ExifMonthLong,
    ExifMonth,
    ExifDay,
    ExifHourAmPm,
    ExifHour,
    ExifMinute,
    ExifSecond,
    ExifMsec,
    // The photo's shooting data.
    ExifIso,
    ExposureBias,
    ExposureProgram,
    Exposure,
    Aperture,
    CropFactor,
    FocalLengthEquivalent,
    FocalLength,
    FocusDistance,
    FlashIcon,
    Flash,
    Metering,
    WhiteBalance,
    Longitude,
    Latitude,
    Elevation,
    LocationIcon,
    Location,
    Maker,
    Model,
    Lens,
    // The library's.
    ImageIdNext,
    ImageId,
    ImageExif,
    VersionName,
    VersionIfMulti,
    Version,
    ImportName,
    // The file's.
    RollName,
    FileFolder,
    ImageFilename,
    FileName,
    FileExtension,
    Sequence,
    // The person's.
    Username,
    Home,
    Pictures,
    Desktop,
    // Apertrust's own, the client's: the folder open in the app (decision 85).
    OpenFolder,
    // The library's.
    Stars,
    RatingIcons,
    LabelsIcons,
    Labels,
    // darktable's own.
    OpenCl,
    WorkspaceLabel,
    // The sizes.
    MaxWidth,
    SensorWidth,
    RawWidth,
    CropWidth,
    ExportWidth,
    MaxHeight,
    SensorHeight,
    RawHeight,
    CropHeight,
    ExportHeight,
    // The library's.
    Category,
    TagsHierarchy,
    Tags,
    SidecarTxt,
    // The program's.
    ProgramVersion,
    ProgramName,
    // darktable's default metadata fields (`data.meta_data`).
    Title,
    Description,
    Creator,
    Publisher,
    Rights,
    Notes,
    PreservedFileName,
}

/// The parameters a variable takes after its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    Nothing,
    /// `SEQUENCE`'s digits as one digit, `$(SEQUENCE4)`, or `[n,m]`, digits and start.
    Sequence,
    /// `[n]`, `_get_var_parameter`'s: ROLL.NAME's levels, an image id's digits.
    Number,
    /// `CATEGORY`'s level as one digit and its category in parentheses,
    /// `$(CATEGORY0(places))`, or `[n,category]`.
    Category,
}

impl Key {
    pub(crate) fn takes(self) -> Takes {
        match self {
            Key::Sequence => Takes::Sequence,
            Key::RollName | Key::ImageId | Key::ImageIdNext => Takes::Number,
            Key::Category => Takes::Category,
            _ => Takes::Nothing,
        }
    }

    /// Why Apertrust has no value for it, D7: `None` where it has one.
    pub(crate) fn not_here(self) -> Option<NotHere> {
        Some(match self {
            Key::LabelsIcons | Key::SidecarTxt => NotHere::ImageInformation,
            Key::ImageIdNext | Key::ImageId => NotHere::Library,
            Key::Stars | Key::RatingIcons => NotHere::Ratings,
            Key::Labels => NotHere::Labels,
            Key::Category | Key::TagsHierarchy | Key::Tags => NotHere::Tags,
            Key::OpenCl => NotHere::OpenCl,
            Key::WorkspaceLabel => NotHere::Workspaces,
            _ => return None,
        })
    }
}

/// Why a variable darktable has expands to nothing in Apertrust (D7): the export goes on,
/// and the dialog says so in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NotHere {
    /// darktable expands it only in its image information and overlays (job code
    /// "infos"), and to nothing in an export: `LABELS.ICONS`, `SIDECAR.TXT`.
    ImageInformation,
    /// A library's image ids, which Apertrust has not yet.
    Library,
    /// Star ratings, which Apertrust has not yet.
    Ratings,
    /// Colour labels, which Apertrust has not yet.
    Labels,
    /// Tags, which Apertrust has not yet.
    Tags,
    /// Whether OpenCL runs: Apertrust has no OpenCL.
    OpenCl,
    /// darktable's workspaces, which Apertrust has not.
    Workspaces,
}

impl fmt::Display for NotHere {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NotHere::ImageInformation => "darktable shows it only in its image information",
            NotHere::Library => "Apertrust has no image ids yet",
            NotHere::Ratings => "Apertrust has no ratings yet",
            NotHere::Labels => "Apertrust has no colour labels yet",
            NotHere::Tags => "Apertrust has no tags yet",
            NotHere::OpenCl => "Apertrust does not use OpenCL",
            NotHere::Workspaces => "Apertrust has no workspaces",
        })
    }
}

/// The name `text` starts with, the longest, with what it expands to. The names are the
/// list's, one for each variable; darktable's older spellings of them are not read.
pub(crate) fn name_at(text: &str) -> Option<(&'static str, Key)> {
    LIST.iter()
        .map(|listed| (listed.name(), listed.key))
        .filter(|(name, _)| text.starts_with(name))
        .max_by_key(|(name, _)| name.len())
}

/// The name nearest to `typed`, an unknown name, for a "did you mean" (D8): one of the
/// list's, ignoring case, within an edit distance that grows with the name's length, 1 up
/// to 4 characters, 2 up to 8 and 3 beyond.
pub(crate) fn nearest(typed: &str) -> Option<&'static str> {
    if typed.is_empty() {
        return None;
    }
    let length = typed.chars().count();
    let reach = length.div_ceil(4).clamp(1, 3);
    // A name whose length differs by more than the reach is beyond it, so a long typed
    // name costs nothing.
    let mut candidates = LIST
        .iter()
        .map(|listed| listed.name())
        .filter(|name| name.chars().count().abs_diff(length) <= reach)
        .peekable();
    candidates.peek()?;
    let typed: Vec<char> = typed.to_lowercase().chars().collect();
    let mut best: Option<(usize, &'static str)> = None;
    for name in candidates {
        let distance = distance(&typed, &name.to_lowercase().chars().collect::<Vec<_>>());
        if distance <= reach && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, name));
        }
    }
    best.map(|(_, name)| name)
}

/// Levenshtein's edit distance between `a` and `b`.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

/// A variable of darktable's list, which its path field offers after "$(", with its
/// description (`_default_path_compl_list`), for the Export dialog's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    insert: &'static str,
    description: &'static str,
    key: Key,
}

impl Listed {
    /// What the list inserts after "$(", before its ")": darktable's `varname`, the name
    /// with its parameters' brackets, such as `SEQUENCE[4,1]` or `ROLL.NAME[]`.
    pub fn insert(&self) -> &'static str {
        self.insert
    }

    /// The name alone, such as `SEQUENCE`.
    pub fn name(&self) -> &'static str {
        self.insert
            .split_once('[')
            .map_or(self.insert, |(name, _)| name)
    }

    /// The variable as darktable's description spells it, with its parameters'
    /// placeholders, such as `$(SEQUENCE[n,m])`: the name the list shows.
    pub fn spelled(&self) -> &'static str {
        self.parts().0
    }

    /// darktable's description after the variable it spells, in English, such as
    /// `sequence number, n: number of digits, m: start number`.
    pub fn description(&self) -> &'static str {
        self.parts().1
    }

    /// darktable's description cut at its first ` - `, the variable spelled before it.
    fn parts(&self) -> (&'static str, &'static str) {
        (self.description.split_once(" - ")).unwrap_or((self.insert, self.description))
    }

    /// Why it expands to nothing in Apertrust (D7), `None` where it has a value.
    pub fn not_here(&self) -> Option<NotHere> {
        self.key.not_here()
    }
}

/// darktable's list, in its order (`_default_path_compl_list`), then the default metadata
/// fields it adds, those not internal, in their display order (`_init_completion_model`),
/// for the Export dialog's list of variables, each variable once. `APERTRUST.NAME` and
/// `APERTRUST.VERSION` stand where darktable lists `DARKTABLE.NAME` and
/// `DARKTABLE.VERSION`, `IMPORT.NAME` where it lists `JOBCODE`, and Apertrust's
/// `FOLDER.OPEN` follows the person's folders (decision 85).
pub fn list() -> &'static [Listed] {
    LIST
}

const fn listed(insert: &'static str, description: &'static str, key: Key) -> Listed {
    Listed {
        insert,
        description,
        key,
    }
}

const LIST: &[Listed] = &[
    listed(
        "ROLL.NAME[]",
        "$(ROLL.NAME[n]) - roll of the input image, n: levels used",
        Key::RollName,
    ),
    listed(
        "FILE.FOLDER",
        "$(FILE.FOLDER) - folder containing the input image",
        Key::FileFolder,
    ),
    listed(
        "FILE.NAME",
        "$(FILE.NAME) - basename of the input image",
        Key::FileName,
    ),
    listed(
        "FILE.EXTENSION",
        "$(FILE.EXTENSION) - extension of the input image",
        Key::FileExtension,
    ),
    listed(
        "IMAGE.FILENAME",
        "$(IMAGE.FILENAME) - full path of the input image",
        Key::ImageFilename,
    ),
    listed("VERSION", "$(VERSION) - duplicate version", Key::Version),
    listed(
        "VERSION.IF.MULTI",
        "$(VERSION.IF.MULTI) - same as $(VERSION) but null string if only one version exists",
        Key::VersionIfMulti,
    ),
    listed(
        "VERSION.NAME",
        "$(VERSION.NAME) - version name from metadata",
        Key::VersionName,
    ),
    listed(
        "IMPORT.NAME",
        "$(IMPORT.NAME) - job code for import",
        Key::ImportName,
    ),
    listed(
        "SEQUENCE[4,1]",
        "$(SEQUENCE[n,m]) - sequence number, n: number of digits, m: start number",
        Key::Sequence,
    ),
    listed(
        "WIDTH.MAX",
        "$(WIDTH.MAX) - maximum image export width",
        Key::MaxWidth,
    ),
    listed(
        "WIDTH.SENSOR",
        "$(WIDTH.SENSOR) - image sensor width",
        Key::SensorWidth,
    ),
    listed("WIDTH.RAW", "$(WIDTH.RAW) - RAW image width", Key::RawWidth),
    listed(
        "WIDTH.CROP",
        "$(WIDTH.CROP) - image width after crop",
        Key::CropWidth,
    ),
    listed(
        "WIDTH.EXPORT",
        "$(WIDTH.EXPORT) - exported image width",
        Key::ExportWidth,
    ),
    listed(
        "HEIGHT.MAX",
        "$(HEIGHT.MAX) - maximum image export height",
        Key::MaxHeight,
    ),
    listed(
        "HEIGHT.SENSOR",
        "$(HEIGHT.SENSOR) - image sensor height",
        Key::SensorHeight,
    ),
    listed(
        "HEIGHT.RAW",
        "$(HEIGHT.RAW) - RAW image height",
        Key::RawHeight,
    ),
    listed(
        "HEIGHT.CROP",
        "$(HEIGHT.CROP) - image height after crop",
        Key::CropHeight,
    ),
    listed(
        "HEIGHT.EXPORT",
        "$(HEIGHT.EXPORT) - exported image height",
        Key::ExportHeight,
    ),
    listed("YEAR", "$(YEAR) - year", Key::Year),
    listed(
        "YEAR.SHORT",
        "$(YEAR.SHORT) - year without century",
        Key::YearShort,
    ),
    listed("MONTH", "$(MONTH) - month", Key::Month),
    listed(
        "MONTH.SHORT",
        "$(MONTH.SHORT) - abbreviated month name according to the current locale",
        Key::MonthShort,
    ),
    listed(
        "MONTH.LONG",
        "$(MONTH.LONG) - full month name according to the current locale",
        Key::MonthLong,
    ),
    listed("DAY", "$(DAY) - day", Key::Day),
    listed("HOUR", "$(HOUR) - hour", Key::Hour),
    listed(
        "HOUR.AMPM",
        "$(HOUR.AMPM) - hour, 12-hour clock",
        Key::HourAmPm,
    ),
    listed("MINUTE", "$(MINUTE) - minute", Key::Minute),
    listed("SECOND", "$(SECOND) - second", Key::Second),
    listed("MSEC", "$(MSEC) - millisecond", Key::Msec),
    listed(
        "EXIF.DATE.REGIONAL",
        "$(EXIF.DATE.REGIONAL) - localized EXIF date",
        Key::ExifDateRegional,
    ),
    listed(
        "EXIF.TIME.REGIONAL",
        "$(EXIF.TIME.REGIONAL) - localized EXIF time",
        Key::ExifTimeRegional,
    ),
    listed("EXIF.YEAR", "$(EXIF.YEAR) - EXIF year", Key::ExifYear),
    listed(
        "EXIF.YEAR.SHORT",
        "$(EXIF.YEAR.SHORT) - EXIF year without century",
        Key::ExifYearShort,
    ),
    listed("EXIF.MONTH", "$(EXIF.MONTH) - EXIF month", Key::ExifMonth),
    listed(
        "EXIF.MONTH.SHORT",
        "$(EXIF.MONTH.SHORT) - abbreviated EXIF month name according to the current locale",
        Key::ExifMonthShort,
    ),
    listed(
        "EXIF.MONTH.LONG",
        "$(EXIF.MONTH.LONG) - full EXIF month name according to the current locale",
        Key::ExifMonthLong,
    ),
    listed("EXIF.DAY", "$(EXIF.DAY) - EXIF day", Key::ExifDay),
    listed("EXIF.HOUR", "$(EXIF.HOUR) - EXIF hour", Key::ExifHour),
    listed(
        "EXIF.HOUR.AMPM",
        "$(EXIF.HOUR.AMPM) - EXIF hour, 12-hour clock",
        Key::ExifHourAmPm,
    ),
    listed(
        "EXIF.MINUTE",
        "$(EXIF.MINUTE) - EXIF minute",
        Key::ExifMinute,
    ),
    listed(
        "EXIF.SECOND",
        "$(EXIF.SECOND) - EXIF second",
        Key::ExifSecond,
    ),
    listed(
        "EXIF.MSEC",
        "$(EXIF.MSEC) - EXIF millisecond",
        Key::ExifMsec,
    ),
    listed("EXIF.ISO", "$(EXIF.ISO) - ISO value", Key::ExifIso),
    listed(
        "EXIF.EXPOSURE.BIAS",
        "$(EXIF.EXPOSURE.BIAS) - EXIF exposure bias",
        Key::ExposureBias,
    ),
    listed(
        "EXIF.EXPOSURE.PROGRAM",
        "$(EXIF.EXPOSURE.PROGRAM) - EXIF exposure program",
        Key::ExposureProgram,
    ),
    listed(
        "EXIF.EXPOSURE",
        "$(EXIF.EXPOSURE) - EXIF exposure",
        Key::Exposure,
    ),
    listed(
        "EXIF.APERTURE",
        "$(EXIF.APERTURE) - EXIF aperture",
        Key::Aperture,
    ),
    listed(
        "EXIF.CROP.FACTOR",
        "$(EXIF.CROP.FACTOR) - EXIF crop factor",
        Key::CropFactor,
    ),
    listed(
        "EXIF.FOCAL.LENGTH",
        "$(EXIF.FOCAL.LENGTH) - EXIF focal length",
        Key::FocalLength,
    ),
    listed(
        "EXIF.FOCAL.LENGTH.EQUIV",
        "$(EXIF.FOCAL.LENGTH.EQUIV) - EXIF 35 mm equivalent focal length",
        Key::FocalLengthEquivalent,
    ),
    listed(
        "EXIF.FOCUS.DISTANCE",
        "$(EXIF.FOCUS.DISTANCE) - EXIF focal distance",
        Key::FocusDistance,
    ),
    listed("EXIF.MAKER", "$(EXIF.MAKER) - camera maker", Key::Maker),
    listed("EXIF.MODEL", "$(EXIF.MODEL) - camera model", Key::Model),
    listed(
        "EXIF.WHITEBALANCE",
        "$(EXIF.WHITEBALANCE) - EXIF selected white balance",
        Key::WhiteBalance,
    ),
    listed(
        "EXIF.METERING",
        "$(EXIF.METERING) - EXIF exposure metering mode",
        Key::Metering,
    ),
    listed("EXIF.LENS", "$(EXIF.LENS) - lens", Key::Lens),
    listed(
        "EXIF.FLASH.ICON",
        "$(EXIF.FLASH.ICON) - icon indicating whether flash was used",
        Key::FlashIcon,
    ),
    listed(
        "EXIF.FLASH",
        "$(EXIF.FLASH) - was flash used (yes/no/--)",
        Key::Flash,
    ),
    listed(
        "GPS.LONGITUDE",
        "$(GPS.LONGITUDE) - longitude",
        Key::Longitude,
    ),
    listed("GPS.LATITUDE", "$(GPS.LATITUDE) - latitude", Key::Latitude),
    listed(
        "GPS.ELEVATION",
        "$(GPS.ELEVATION) - elevation",
        Key::Elevation,
    ),
    listed(
        "GPS.LOCATION.ICON",
        "$(GPS.LOCATION.ICON) - icon indicating whether GPS location is known",
        Key::LocationIcon,
    ),
    listed(
        "GPS.LOCATION",
        "$(GPS.LOCATION) - latitude, longitude and elevation, where known",
        Key::Location,
    ),
    listed(
        "STARS",
        "$(STARS) - star rating as number (-1 for rejected)",
        Key::Stars,
    ),
    listed(
        "RATING.ICONS",
        "$(RATING.ICONS) - star/reject rating in icon form",
        Key::RatingIcons,
    ),
    listed("LABELS", "$(LABELS) - color labels as text", Key::Labels),
    listed(
        "LABELS.ICONS",
        "$(LABELS.ICONS) - color labels as icons",
        Key::LabelsIcons,
    ),
    listed(
        "IMAGE.TAGS.HIERARCHY",
        "$(IMAGE.TAGS.HIERARCHY) - tags as set in metadata settings, preserving hierarchy",
        Key::TagsHierarchy,
    ),
    listed(
        "IMAGE.TAGS",
        "$(IMAGE.TAGS) - tags as set in metadata settings, flattened",
        Key::Tags,
    ),
    listed("IMAGE.ID", "$(IMAGE.ID) - image ID", Key::ImageId),
    listed(
        "IMAGE.ID.NEXT",
        "$(IMAGE.ID.NEXT) - next image ID to be assigned on import",
        Key::ImageIdNext,
    ),
    listed(
        "IMAGE.EXIF",
        "$(IMAGE.EXIF) - exposure, aperture, focal length and ISO",
        Key::ImageExif,
    ),
    listed("USERNAME", "$(USERNAME) - login name", Key::Username),
    listed(
        "FOLDER.PICTURES",
        "$(FOLDER.PICTURES) - pictures folder",
        Key::Pictures,
    ),
    listed("FOLDER.HOME", "$(FOLDER.HOME) - home folder", Key::Home),
    listed(
        "FOLDER.DESKTOP",
        "$(FOLDER.DESKTOP) - desktop folder",
        Key::Desktop,
    ),
    listed(
        "FOLDER.OPEN",
        "$(FOLDER.OPEN) - folder open in the app",
        Key::OpenFolder,
    ),
    listed(
        "OPENCL.ACTIVATED",
        "$(OPENCL.ACTIVATED) - whether OpenCL is activated",
        Key::OpenCl,
    ),
    listed(
        "CATEGORY[,]",
        "$(CATEGORY[n,category]) - subtag of level n in hierarchical tags",
        Key::Category,
    ),
    listed(
        "APERTRUST.NAME",
        "$(APERTRUST.NAME) - Apertrust name",
        Key::ProgramName,
    ),
    listed(
        "APERTRUST.VERSION",
        "$(APERTRUST.VERSION) - current Apertrust version",
        Key::ProgramVersion,
    ),
    listed(
        "SIDECAR.TXT",
        "$(SIDECAR.TXT) - contents of .txt sidecar file, if present",
        Key::SidecarTxt,
    ),
    listed(
        "WORKSPACE.LABEL",
        "$(WORKSPACE.LABEL) - label of the current workspace",
        Key::WorkspaceLabel,
    ),
    // `dt_gtkentry_variables_add_metadata`: "$(%s) - from metadata".
    listed(
        "Xmp.dc.title",
        "$(Xmp.dc.title) - from metadata",
        Key::Title,
    ),
    listed(
        "Xmp.dc.description",
        "$(Xmp.dc.description) - from metadata",
        Key::Description,
    ),
    listed(
        "Xmp.dc.creator",
        "$(Xmp.dc.creator) - from metadata",
        Key::Creator,
    ),
    listed(
        "Xmp.dc.publisher",
        "$(Xmp.dc.publisher) - from metadata",
        Key::Publisher,
    ),
    listed(
        "Xmp.dc.rights",
        "$(Xmp.dc.rights) - from metadata",
        Key::Rights,
    ),
    listed(
        "Xmp.acdsee.notes",
        "$(Xmp.acdsee.notes) - from metadata",
        Key::Notes,
    ),
    listed(
        "Xmp.xmpMM.PreservedFileName",
        "$(Xmp.xmpMM.PreservedFileName) - from metadata",
        Key::PreservedFileName,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_unique_and_of_name_characters() {
        for (i, listed) in LIST.iter().enumerate() {
            let name = listed.name();
            assert!(
                name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.'),
                "{name}"
            );
            assert!(!LIST[..i].iter().any(|l| l.name() == name), "{name} twice");
        }
    }

    #[test]
    fn no_name_has_an_underscore() {
        // Dots are the one separator; the `Xmp.*` names are the metadata's own.
        for listed in LIST {
            let name = listed.name();
            assert!(
                name.starts_with("Xmp.") || !name.contains('_'),
                "{name} has an underscore"
            );
        }
    }

    #[test]
    fn every_listed_name_is_a_name_of_its_key() {
        for listed in LIST {
            assert_eq!(name_at(listed.name()), Some((listed.name(), listed.key)));
        }
    }

    #[test]
    fn lists_darktables_variables_with_d7s_two_in_place_of_its_own() {
        // darktable's 86 less the five it lists twice, the three it reads but does not list,
        // its 8 metadata fields but the version name it lists as `VERSION.NAME`, and
        // Apertrust's folder open (decision 85).
        assert_eq!(LIST.len(), 86 - 5 + 3 + 7 + 1);
        assert!(LIST.iter().any(|l| l.name() == "FOLDER.OPEN"));
        assert_eq!(LIST[0].insert(), "ROLL.NAME[]");
        assert!(LIST.iter().all(|l| !l.name().starts_with("DARKTABLE")));
        assert!(LIST.iter().any(|l| l.name() == "APERTRUST.NAME"));
        assert!(LIST.iter().any(|l| l.name() == "IMPORT.NAME"));
        for listed in LIST {
            let spelled = listed.spelled();
            assert!(
                spelled.starts_with(&format!("$({}", listed.name())) && spelled.ends_with(')'),
                "{spelled}"
            );
            let description = listed.description();
            assert!(
                !description.is_empty() && !description.starts_with("$("),
                "{spelled}: {description}"
            );
        }
    }

    #[test]
    fn suggests_the_nearest_name() {
        assert_eq!(nearest("FILE_NAM"), Some("FILE.NAME"));
        assert_eq!(nearest("file.name"), Some("FILE.NAME"));
        assert_eq!(nearest("SEQUENSE"), Some("SEQUENCE"));
        assert_eq!(nearest("EXIF.YAER"), Some("EXIF.YEAR"));
        assert_eq!(nearest("NONEXISTANT"), None);
        assert_eq!(nearest(""), None);
    }
}
