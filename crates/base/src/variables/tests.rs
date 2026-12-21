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

//! Every name the list offers, and no other, expanded for one photo.

use super::*;

/// A Nikon photo of an export's seventh, with every value set.
fn photo() -> Values {
    let time = |year, month, day, hour, minute, second, microsecond| DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        microsecond,
    };
    Values {
        jobcode: "export".to_owned(),
        sequence: 7,
        now: time(2026, 11, 5, 14, 3, 9, 250_417),
        max: Size {
            width: 2048,
            height: 2048,
        },
        upscale: false,
        version: "0.4.0+12~gabcdef0".to_owned(),
        user_name: "ana".to_owned(),
        home: "/home/ana".to_owned(),
        pictures: "/home/ana/Pictures".to_owned(),
        desktop: Some("/home/ana/Desktop".to_owned()),
        open_folder: Some("/home/ana/Photos/2017".to_owned()),
        path: "/home/ana/Photos/2017/Garden/DSC_0042.NEF".to_owned(),
        maker: "Nikon".to_owned(),
        model: "D5100".to_owned(),
        lens: "AF-S DX Zoom-Nikkor 18-70mm f/3.5-4.5G IF-ED".to_owned(),
        taken: Some(time(2017, 7, 20, 10, 52, 48, 500_000)),
        exposure: 1.0 / 50.0,
        aperture: 8.0,
        focal_length: 18.0,
        focus_distance: 0.4,
        iso: 500.0,
        exposure_bias: Some(-1.0 / 3.0),
        exposure_program: Some(1),
        metering_mode: Some(5),
        white_balance: Some(0),
        flash: Some(16),
        latitude: Some(47.958509),
        longitude: Some(-11.846224),
        elevation: Some(602.35),
        creator: Some("Ansel".to_owned()),
        rights: Some("CC BY".to_owned()),
        description: None,
        metadata: Metadata {
            title: Some(Field::Alternative(vec![
                ("x-default".to_owned(), "Garden at dawn".to_owned()),
                ("de".to_owned(), "Garten im Morgengrauen".to_owned()),
            ])),
            description: None,
            creator: Some(Field::List(vec!["Ansel".to_owned(), "Ada".to_owned()])),
            publisher: Some(Field::List(vec!["Garden Press".to_owned()])),
            rights: None,
            notes: Some(Field::Text("Print for Ana".to_owned())),
            preserved_file_name: Some("DSC_0042.NEF".to_owned()),
        },
        version_name: "Square".to_owned(),
        copy_version: 1,
        copies: 2,
        crop_factor: 1.5,
        sensor: Size {
            width: 4992,
            height: 3280,
        },
        raw: Size {
            width: 4928,
            height: 3264,
        },
        crop: Size {
            width: 4928,
            height: 3264,
        },
    }
}

/// Each name with what it expands to for [`photo`], in [`list`]'s order.
const EXPECTED: &[(&str, &str)] = &[
    ("ROLL.NAME", "Garden"),
    ("FILE.FOLDER", "/home/ana/Photos/2017/Garden"),
    ("FILE.NAME", "DSC_0042"),
    ("FILE.EXTENSION", "NEF"),
    (
        "IMAGE.FILENAME",
        "/home/ana/Photos/2017/Garden/DSC_0042.NEF",
    ),
    ("VERSION", "1"),
    ("VERSION.IF.MULTI", "1"),
    ("VERSION.NAME", "Square"),
    ("IMPORT.NAME", "export"),
    ("SEQUENCE", "0007"),
    ("WIDTH.MAX", "2048"),
    ("WIDTH.SENSOR", "4992"),
    ("WIDTH.RAW", "4928"),
    ("WIDTH.CROP", "4928"),
    ("WIDTH.EXPORT", "2048"),
    ("HEIGHT.MAX", "2048"),
    ("HEIGHT.SENSOR", "3280"),
    ("HEIGHT.RAW", "3264"),
    ("HEIGHT.CROP", "3264"),
    // 3264 × (2048 / 4928) is 1356.47.
    ("HEIGHT.EXPORT", "1356"),
    ("YEAR", "2026"),
    ("YEAR.SHORT", "26"),
    ("MONTH", "11"),
    ("MONTH.SHORT", "Nov"),
    ("MONTH.LONG", "November"),
    ("DAY", "05"),
    ("HOUR", "14"),
    ("HOUR.AMPM", "02 PM"),
    ("MINUTE", "03"),
    ("SECOND", "09"),
    ("MSEC", "250"),
    ("EXIF.DATE.REGIONAL", "07/20/17"),
    ("EXIF.TIME.REGIONAL", "10:52:48"),
    ("EXIF.YEAR", "2017"),
    ("EXIF.YEAR.SHORT", "17"),
    ("EXIF.MONTH", "07"),
    ("EXIF.MONTH.SHORT", "Jul"),
    ("EXIF.MONTH.LONG", "July"),
    ("EXIF.DAY", "20"),
    ("EXIF.HOUR", "10"),
    ("EXIF.HOUR.AMPM", "10 AM"),
    ("EXIF.MINUTE", "52"),
    ("EXIF.SECOND", "48"),
    // darktable rebuilds the photo's time from whole seconds.
    ("EXIF.MSEC", "000"),
    ("EXIF.ISO", "500"),
    ("EXIF.EXPOSURE.BIAS", "-0.33"),
    ("EXIF.EXPOSURE.PROGRAM", "Manual"),
    ("EXIF.EXPOSURE", "1_50"),
    ("EXIF.APERTURE", "8.0"),
    ("EXIF.CROP.FACTOR", "1.5"),
    ("EXIF.FOCAL.LENGTH", "18.0"),
    ("EXIF.FOCAL.LENGTH.EQUIV", "27.0"),
    ("EXIF.FOCUS.DISTANCE", "0.40"),
    ("EXIF.MAKER", "Nikon"),
    ("EXIF.MODEL", "D5100"),
    ("EXIF.WHITEBALANCE", "Auto"),
    ("EXIF.METERING", "Multi-segment"),
    ("EXIF.LENS", "AF-S DX Zoom-Nikkor 18-70mm f/3.5-4.5G IF-ED"),
    ("EXIF.FLASH.ICON", ""),
    ("EXIF.FLASH", "no"),
    ("GPS.LONGITUDE", "W011.846224"),
    ("GPS.LATITUDE", "N47.958509"),
    ("GPS.ELEVATION", "602.35"),
    ("GPS.LOCATION.ICON", "📌"),
    ("GPS.LOCATION", "N47.958509, W011.846224, 602.35"),
    ("STARS", ""),
    ("RATING.ICONS", ""),
    ("LABELS", ""),
    ("LABELS.ICONS", ""),
    ("IMAGE.TAGS.HIERARCHY", ""),
    ("IMAGE.TAGS", ""),
    ("IMAGE.ID", ""),
    ("IMAGE.ID.NEXT", ""),
    ("IMAGE.EXIF", "1/50 f/8.0 18mm ISO 500"),
    ("USERNAME", "ana"),
    ("FOLDER.PICTURES", "/home/ana/Pictures"),
    ("FOLDER.HOME", "/home/ana"),
    ("FOLDER.DESKTOP", "/home/ana/Desktop"),
    ("FOLDER.OPEN", "/home/ana/Photos/2017"),
    ("OPENCL.ACTIVATED", ""),
    ("CATEGORY", ""),
    ("APERTRUST.NAME", "Apertrust"),
    ("APERTRUST.VERSION", "0.4.0+12~gabcdef0"),
    ("SIDECAR.TXT", ""),
    ("WORKSPACE.LABEL", ""),
    ("Xmp.dc.title", "Garden at dawn"),
    ("Xmp.dc.description", ""),
    ("Xmp.dc.creator", "Ansel, Ada"),
    ("Xmp.dc.publisher", "Garden Press"),
    ("Xmp.dc.rights", "CC BY"),
    ("Xmp.acdsee.notes", "Print for Ana"),
    ("Xmp.xmpMM.PreservedFileName", "DSC_0042.NEF"),
];

#[test]
fn every_name_expands_as_darktable_writes_it() {
    let names: Vec<&str> = list().iter().map(Listed::name).collect();
    let expected: Vec<&str> = EXPECTED.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, expected, "every name, in the list's order");
    let photo = photo();
    for (name, expected) in EXPECTED {
        let pattern = Pattern::parse(&format!("$({name})")).unwrap();
        assert_eq!(pattern.expand(&photo), *expected, "$({name})");
    }
}

#[test]
fn every_name_with_no_value_here_expands_to_nothing_and_says_so() {
    let photo = photo();
    for listed in list() {
        let name = listed.name();
        let pattern = Pattern::parse(&format!("$({name})")).unwrap();
        let unavailable = pattern.not_here();
        match listed.not_here() {
            Some(why) => {
                assert_eq!(pattern.expand(&photo), "", "$({name})");
                assert_eq!(unavailable, [Unavailable { name, why }], "$({name})");
            }
            None => assert!(unavailable.is_empty(), "$({name})"),
        }
    }
}

#[test]
fn a_photo_without_its_data_expands_as_darktables_image_without_them() {
    // darktable's image starts from 0001-01-01 and no exposure time, as a raw with no
    // EXIF leaves it.
    let photo = Values {
        path: "/photos/IMG.CR3".to_owned(),
        ..Values::default()
    };
    for (pattern, expected) in [
        ("$(EXIF.YEAR)-$(EXIF.MONTH)-$(EXIF.DAY)", "1-01-01"),
        ("$(EXIF.DATE.REGIONAL)", "01/01/01"),
        ("$(EXIF.HOUR.AMPM)", "12 AM"),
        ("$(EXIF.EXPOSURE)", "1_inf"),
        (
            "$(EXIF.APERTURE) $(EXIF.FOCAL.LENGTH) $(EXIF.ISO)",
            "0.0 0.0 0",
        ),
        ("$(EXIF.EXPOSURE.BIAS)", ""),
        ("$(EXIF.FLASH)$(EXIF.FLASH.ICON)", "no info"),
        (
            "$(EXIF.EXPOSURE.PROGRAM)$(EXIF.METERING)$(EXIF.WHITEBALANCE)",
            "",
        ),
        (
            "$(GPS.LATITUDE)$(GPS.LONGITUDE)$(GPS.LOCATION)$(GPS.LOCATION.ICON)",
            "",
        ),
        ("$(GPS.ELEVATION)", "nan"),
        ("$(EXIF.FOCUS.DISTANCE)", "0.00"),
        ("$(WIDTH.EXPORT)x$(HEIGHT.EXPORT)", "0x0"),
        ("$(FOLDER.DESKTOP)", ""),
        ("$(FOLDER.OPEN)", ""),
        ("$(IMAGE.EXIF)", "1/inf f/0.0 0mm ISO 0"),
    ] {
        let expanded = Pattern::parse(pattern).unwrap().expand(&photo);
        assert_eq!(expanded, expected, "{pattern}");
    }
}

#[test]
fn the_copy_s_fields_expand_as_darktable_holds_them() {
    let text = |text: &str| Some(Field::Text(text.to_owned()));
    let expand = |pattern: &str, values: &Values| Pattern::parse(pattern).unwrap().expand(values);
    // A photo with none: darktable's empty metadata, its first version, and no crop factor.
    let none = Values::default();
    for (pattern, expected) in [
        (
            "$(Xmp.dc.title)$(Xmp.dc.description)$(Xmp.dc.creator)$(Xmp.dc.publisher)$(Xmp.dc.rights)",
            "",
        ),
        ("$(Xmp.acdsee.notes)$(Xmp.xmpMM.PreservedFileName)", ""),
        ("$(VERSION.NAME)", ""),
        ("$(VERSION)", "0"),
        ("$(VERSION.IF.MULTI)", ""),
        ("$(EXIF.CROP.FACTOR) $(EXIF.FOCAL.LENGTH.EQUIV)", "0.0 0.0"),
    ] {
        assert_eq!(expand(pattern, &none), expected, "{pattern}");
    }
    // Each with a value.
    let mut values = Values {
        focal_length: 50.0,
        crop_factor: 28.0 / 18.3,
        version_name: "Black and white".to_owned(),
        metadata: Metadata {
            title: text("Morning market"),
            description: text("Stalls at seven"),
            creator: text("Ana"),
            publisher: text("Lisbon Press"),
            rights: text("CC BY-SA"),
            notes: text("Ask before printing"),
            preserved_file_name: Some("IMG_0001.CR3".to_owned()),
        },
        ..Values::default()
    };
    for (pattern, expected) in [
        ("$(Xmp.dc.title)", "Morning market"),
        ("$(Xmp.dc.description)", "Stalls at seven"),
        ("$(Xmp.dc.creator)", "Ana"),
        ("$(Xmp.dc.publisher)", "Lisbon Press"),
        ("$(Xmp.dc.rights)", "CC BY-SA"),
        ("$(Xmp.acdsee.notes)", "Ask before printing"),
        ("$(Xmp.xmpMM.PreservedFileName)", "IMG_0001.CR3"),
        ("$(VERSION.NAME)", "Black and white"),
        // `%.1f` of the crop factor, and of the focal length times it in float.
        ("$(EXIF.CROP.FACTOR)", "1.5"),
        ("$(EXIF.FOCAL.LENGTH.EQUIV)", "76.5"),
    ] {
        assert_eq!(expand(pattern, &values), expected, "{pattern}");
    }
    // The camera's own text where the copy holds none, and the copy's over it.
    values.creator = Some("Artist".to_owned());
    values.rights = Some("Copyright".to_owned());
    values.description = Some("UserComment".to_owned());
    let fields = "$(Xmp.dc.creator)|$(Xmp.dc.rights)|$(Xmp.dc.description)";
    assert_eq!(expand(fields, &values), "Ana|CC BY-SA|Stalls at seven");
    values.metadata.creator = None;
    values.metadata.rights = None;
    values.metadata.description = None;
    assert_eq!(expand(fields, &values), "Artist|Copyright|UserComment");
    // The title and the publisher have no camera's text.
    values.metadata = Metadata::default();
    assert_eq!(expand("$(Xmp.dc.title)$(Xmp.dc.publisher)", &values), "");
}

#[test]
fn the_version_is_written_where_the_photo_has_several_copies() {
    let expand = |copies, copy_version| {
        let values = Values {
            copies,
            copy_version,
            ..Values::default()
        };
        Pattern::parse("$(VERSION.IF.MULTI)|$(VERSION)")
            .unwrap()
            .expand(&values)
    };
    assert_eq!(expand(1, 0), "|0");
    // darktable's first version is 0, written as such among several.
    assert_eq!(expand(2, 0), "0|0");
    assert_eq!(expand(2, 1), "1|1");
}

#[test]
fn a_list_is_joined_and_an_alternative_gives_its_default_item() {
    let items = |items: &[(&str, &str)]| {
        let items = items
            .iter()
            .map(|(lang, text)| ((*lang).to_owned(), (*text).to_owned()));
        Field::Alternative(items.collect())
    };
    // Exiv2 writes a list's items with ", " between them, as darktable then holds them.
    let creators = Field::List(vec!["Ana Silva".to_owned(), "Jo\u{e3}o Costa".to_owned()]);
    assert_eq!(creators.text(), "Ana Silva, Jo\u{e3}o Costa");
    let values = Values {
        metadata: Metadata {
            creator: Some(creators),
            ..Metadata::default()
        },
        ..Values::default()
    };
    let creator = Pattern::parse("$(Xmp.dc.creator)").unwrap().expand(&values);
    assert_eq!(creator, "Ana Silva, Jo\u{e3}o Costa");
    // The x-default item, wherever it is; with none, the first.
    let title = items(&[("pl", "Targ"), ("x-default", "Market")]);
    assert_eq!(title.text(), "Market");
    let title = items(&[("pt-PT", "Mercado"), ("en-GB", "Market")]);
    assert_eq!(title.text(), "Mercado");
    let values = Values {
        metadata: Metadata {
            title: Some(title),
            ..Metadata::default()
        },
        ..Values::default()
    };
    assert_eq!(
        Pattern::parse("$(Xmp.dc.title)").unwrap().expand(&values),
        "Mercado"
    );
    assert_eq!(items(&[]).text(), "");
}

/// A pattern's fixed part: the person's folders and name expanded, up to the first other variable, which ends it.
#[test]
fn a_pattern_s_fixed_part_ends_at_its_first_other_variable() {
    let values = Values {
        home: "/home/ana".to_owned(),
        pictures: "/home/ana/Pictures".to_owned(),
        desktop: Some("/home/ana/Desktop".to_owned()),
        user_name: "ana".to_owned(),
        open_folder: Some("/home/ana/Photos/Trips".to_owned()),
        ..Values::default()
    };
    let fixed = |text: &str| Pattern::parse(text).unwrap().expand_fixed(&values);
    let whole = |text: &str| (text.to_owned(), true);
    let cut = |text: &str| (text.to_owned(), false);
    assert_eq!(
        fixed("$(FOLDER.PICTURES)/Apertrust"),
        whole("/home/ana/Pictures/Apertrust")
    );
    assert_eq!(fixed("$(FOLDER.PICTURES)/x"), whole("/home/ana/Pictures/x"));
    assert_eq!(
        fixed("$(FOLDER.HOME)/$(USERNAME)/Photos"),
        whole("/home/ana/ana/Photos")
    );
    assert_eq!(fixed("$(FOLDER.DESKTOP)/in"), whole("/home/ana/Desktop/in"));
    assert_eq!(fixed("$(FOLDER.OPEN)"), whole("/home/ana/Photos/Trips"));
    assert_eq!(
        fixed("$(FOLDER.OPEN)/$(YEAR)"),
        cut("/home/ana/Photos/Trips/")
    );
    assert_eq!(fixed("/Volumes/NAS/Photos"), whole("/Volumes/NAS/Photos"));
    assert_eq!(
        fixed("$(FOLDER.HOME)/Photos/$(YEAR)/$(MONTH)"),
        cut("/home/ana/Photos/")
    );
    assert_eq!(
        fixed("$(FOLDER.HOME)/Shoot_$(IMPORT.NAME)"),
        cut("/home/ana/Shoot_")
    );
    assert_eq!(fixed("$(EXIF.YEAR)"), cut(""));
    // A variable of the person's own with another nested in its operation is as fixed as
    // that one: a dynamic one ends the fixed part before it.
    assert_eq!(fixed("$(USERNAME-$(FOLDER.HOME))/x"), whole("ana/x"));
    assert_eq!(
        fixed("$(FOLDER.HOME)/$(USERNAME+$(YEAR))/x"),
        cut("/home/ana/")
    );
    assert_eq!(fixed("$(USERNAME/a/$(MONTH))"), cut(""));
    assert_eq!(fixed("$(USERNAME-$(IMPORT.NAME-$(YEAR)))"), cut(""));
}

/// Import's name, darktable's job code, expands with its operations as any variable does
/// (decision 85).
#[test]
fn the_import_name_takes_operations() {
    let values = Values {
        jobcode: "Wedding".to_owned(),
        ..Values::default()
    };
    let expand = |text: &str| Pattern::parse(text).unwrap().expand(&values);
    assert_eq!(expand("$(IMPORT.NAME)"), "Wedding");
    assert_eq!(expand("$(IMPORT.NAME^^)"), "WEDDING");
    assert!(
        Pattern::parse("$(IMPORT.NAME)")
            .unwrap()
            .not_here()
            .is_empty()
    );
}

/// What a pattern reads, told from its variables: the file name apart from the camera,
/// which only a photo's EXIF gives.
#[test]
fn a_pattern_reads_the_file_name_apart_from_the_camera() {
    let none = Reads::default();
    let cases = [
        ("$(FILE.NAME)", Reads { file: true, ..none }),
        (
            "$(EXIF.MODEL)",
            Reads {
                camera: true,
                ..none
            },
        ),
        (
            "$(EXIF.MAKER)_$(FILE.EXTENSION)",
            Reads {
                file: true,
                camera: true,
                ..none
            },
        ),
        (
            "$(EXIF.YEAR)",
            Reads {
                taken: true,
                ..none
            },
        ),
        ("$(IMPORT.NAME)", none),
    ];
    for (text, expected) in cases {
        assert_eq!(Pattern::parse(text).unwrap().reads(), expected, "{text}");
    }
}

/// The folder open in the app is read, nested ones included, which is how Import tells
/// that Folder needs one (decision 85).
#[test]
fn a_pattern_reads_the_folder_open() {
    let open = Reads {
        open_folder: true,
        ..Reads::default()
    };
    for text in [
        "$(FOLDER.OPEN)",
        "$(FOLDER.OPEN)/Selects",
        "$(FOLDER.HOME-$(FOLDER.OPEN))",
    ] {
        assert_eq!(Pattern::parse(text).unwrap().reads(), open, "{text}");
    }
    let home = Pattern::parse("$(FOLDER.HOME)/Photos").unwrap().reads();
    assert!(!home.open_folder);
}

/// darktable's older spellings are not read: each is an unknown variable, with the listed
/// name nearest to it where one is near.
#[test]
fn a_removed_name_is_unknown_and_suggests_its_kept_name() {
    for (removed, kept) in [
        ("FILE_NAME", Some("FILE.NAME")),
        ("FILE_FOLDER", Some("FILE.FOLDER")),
        ("EXIF_YEAR", Some("EXIF.YEAR")),
        ("EXIF_ISO", Some("EXIF.ISO")),
        ("PICTURES_FOLDER", None),
        ("MAX_WIDTH", None),
        ("JOBCODE", None),
        ("IMPORT_NAME", Some("IMPORT.NAME")),
        ("EXIF.CROP_FACTOR", Some("EXIF.CROP.FACTOR")),
        ("VERSION.IF_MULTI", Some("VERSION.IF.MULTI")),
        ("SIDECAR_TXT", Some("SIDECAR.TXT")),
        ("OPEN_FOLDER", None),
        ("LONGITUDE", None),
        ("DATE.LONG_YEAR", None),
        ("SHORT_YEAR", None),
        ("IMAGE.BASENAME", None),
        ("HOME", None),
        ("MAKER", None),
        ("NL", None),
        ("DATE", None),
        ("EXIF.DATE", None),
        ("DARKTABLE.NAME", None),
        ("ID", None),
        ("TAGS", None),
        ("TITLE", None),
        ("Xmp.darktable.version_name", None),
        ("Xmp.darktable.image_id", None),
    ] {
        let error = Pattern::parse(&format!("$({removed})")).unwrap_err();
        let PatternError::Unknown {
            name, suggestion, ..
        } = error
        else {
            panic!("$({removed}): {error:?}");
        };
        assert_eq!(name, removed);
        if let Some(kept) = kept {
            assert_eq!(suggestion, Some(kept), "$({removed})");
        }
    }
}

/// A name past the list's, a listed name with more after it, is unknown too.
#[test]
fn a_listed_name_with_more_name_after_it_is_unknown() {
    assert!(Pattern::parse("$(FILE.NAMES)").is_err());
    assert!(Pattern::parse("$(IMPORT.NAME_2)").is_err());
}
