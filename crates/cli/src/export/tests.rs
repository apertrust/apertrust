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

use apertrust_base::settings::Overrides;
use apertrust_export::{jpeg, png};
use clap::Parser;

use super::*;
use crate::{Cli, Command, export, registries};

#[test]
fn a_full_disk_stops_a_run_whether_the_rename_or_the_encoder_found_it() {
    let full = || std::io::Error::from(std::io::ErrorKind::StorageFull);
    let renamed = anyhow::Error::new(DiskError::Write {
        path: "a.jpg".into(),
        source: full(),
    });
    let encoded =
        anyhow::Error::new(apertrust_export::Error::Io(full())).context("cannot write a.jpg");
    assert!(destination_failed(&renamed));
    assert!(destination_failed(&encoded));
    // A photo's own error does not.
    let bad = anyhow::Error::new(apertrust_export::Error::Quality(1)).context("cannot write");
    assert!(!destination_failed(&bad));
    assert!(!destination_failed(&anyhow!("any other")));
}

#[test]
fn output_extension_chooses_the_format_as_darktable_cli_does() {
    let defaults = Store::nowhere(&registries());
    let format = |output: &str| format_of(Path::new(output), &defaults).map_err(|e| e.to_string());
    let jpeg = Ok(Format::Jpeg(jpeg::Options::default()));
    assert_eq!(format("out.jpg"), jpeg);
    assert_eq!(format("folder.d/out.jpeg"), jpeg);
    assert_eq!(format("out.png"), Ok(Format::Png(png::Options::default())));
    // darktable-cli compares the extension as it is, so an upper-case one is unknown.
    for output in ["out.JPG", "out.tif", "out.webp"] {
        assert!(format(output).unwrap_err().starts_with("unknown extension"));
    }
    for output in ["out", "out.", "folder.d/out"] {
        assert!(
            format(output)
                .unwrap_err()
                .starts_with("no output file extension")
        );
    }
}

/// `-o` is a pattern over export.disk.path, as darktable-cli reads it: its extension
/// is the format and no part of the name, a folder that exists is `FOLDER/$(FILE_NAME)`
/// and an `-o` left out is the setting's.
#[test]
fn output_is_the_pattern_over_export_disk_path() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-dest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let conf = ["export.disk.path=~/shots/$(FILE_NAME)", "export.format=png"];
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let jpeg = Format::Jpeg(jpeg::Options::default());
    let png = Format::Png(png::Options::default());
    let destination = |output: Option<&Path>| destination(output, &store).expect("a pattern");

    assert_eq!(
        destination(Some(Path::new("$(FILE_NAME)_x.jpg"))),
        ("$(FILE_NAME)_x".to_owned(), jpeg)
    );
    assert_eq!(
        destination(Some(Path::new("out/a.b.png"))),
        ("out/a.b".to_owned(), png)
    );
    // Left out: the setting's pattern and format.
    assert_eq!(destination(None), ("~/shots/$(FILE_NAME)".to_owned(), png));
    // A folder that exists: its files by their names, in export.format's format.
    let text = folder.to_string_lossy().replace('\\', "/");
    let expected = (format!("{text}/$(FILE_NAME)"), png);
    assert_eq!(destination(Some(&folder)), expected);
    assert_eq!(destination(Some(&folder.join(""))), expected);
    std::fs::remove_dir_all(&folder).expect("removed");
    // A name with no extension that is no folder is an error, as darktable-cli's.
    assert!(
        crate::export::destination(Some(&folder), &store)
            .unwrap_err()
            .to_string()
            .starts_with("no output file extension")
    );
}

/// Several files, and `-o` left out, parse.
#[test]
fn export_takes_several_files_and_an_optional_output() {
    let parsed = |args: &[&str]| {
        let args = [&["apertrust-cli", "export"], args].concat();
        match Cli::try_parse_from(args).map(|cli| cli.command) {
            Ok(Command::Export(export::Args { files, output, .. })) => Ok((files.len(), output)),
            Ok(other) => panic!("{other:?}"),
            Err(error) => Err(error.kind()),
        }
    };
    assert_eq!(
        parsed(&["a.ARW", "b.ARW", "-o", "out/$(FILE_NAME).jpg"]),
        Ok((2, Some(PathBuf::from("out/$(FILE_NAME).jpg"))))
    );
    assert_eq!(parsed(&["a.ARW"]), Ok((1, None)));
    assert!(parsed(&["-o", "out.jpg"]).is_err());
}

/// The format's options are the export settings', and `-o`'s extension comes over
/// `export.format` (decision 56); the settings file's are `tests/settings.rs`'.
#[test]
fn the_format_s_options_are_the_settings_and_its_kind_the_extension_s() {
    let conf = [
        "export.format=png",
        "export.jpeg.quality=80",
        "export.png.compression=9",
    ];
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let jpeg = jpeg::Options {
        quality: 80,
        ..jpeg::Options::default()
    };
    let format = |output: &str| format_of(Path::new(output), &store).expect("a format");
    assert_eq!(format("out.jpg"), Format::Jpeg(jpeg));
    let png = png::Options {
        compression: 9,
        ..png::Options::default()
    };
    assert_eq!(format("out.png"), Format::Png(png));
}

/// darktable-cli's size flags and their defaults: no limit, high quality resampling,
/// no upscaling; `--hq` and `--upscale` take 0, 1, false or true in any case.
#[test]
fn export_takes_darktable_cli_s_size_flags() {
    let size = |args: &[&str]| {
        sizes(args).map(|sizes| {
            let request = sizes.request(None);
            assert!(!request.dialog && request.scale.is_none());
            let (width, height) = (request.width, request.height);
            (width, height, request.high_quality, request.upscale)
        })
    };
    assert_eq!(size(&[]), Ok((0, 0, true, false)));
    assert_eq!(
        size(&["--width", "2048", "--height", "1024", "--hq", "FALSE"]),
        Ok((2048, 1024, false, false))
    );
    assert_eq!(
        size(&["--hq", "0", "--upscale", "True"]),
        Ok((0, 0, false, true))
    );
    assert_eq!(size(&["--upscale", "1"]), Ok((0, 0, true, true)));
    assert!(size(&["--hq", "yes"]).is_err());
    assert!(size(&["--width", "-5"]).is_err());
}

/// `export`'s size flags as given after `args`.
fn sizes(args: &[&str]) -> Result<Sizes, clap::error::ErrorKind> {
    let args = [
        &["apertrust-cli", "export", "photo.CR2", "-o", "out.jpg"],
        args,
    ]
    .concat();
    match Cli::try_parse_from(args).map(|cli| cli.command) {
        Ok(Command::Export(export::Args {
            width,
            height,
            hq,
            upscale,
            ..
        })) => Ok(Sizes {
            width,
            height,
            hq,
            upscale,
        }),
        Ok(other) => panic!("{other:?}"),
        Err(error) => Err(error.kind()),
    }
}

/// A store of the export settings with the Export preset `name` applied, as `export
/// --preset` applies it, the person's presets in `folder`.
fn with_preset(name: &str, folder: Option<&Path>) -> Result<Store> {
    let mut store = Store::nowhere(&registries());
    let settings = export_preset(name, folder)?;
    export_settings::apply_preset(&mut store, &settings);
    Ok(store)
}

/// `--preset for-sharing` exports a JPEG within 2048 × 2048 in sRGB, whatever the
/// settings held, the size flags given winning over the preset's; without a preset the
/// size is darktable-cli's flags' alone, never export.size's.
#[test]
fn a_preset_s_size_applies_and_the_size_flags_win_over_it() {
    let store = with_preset("for-sharing", None).unwrap();
    let request = sizes(&[]).unwrap().request(Some(&store));
    assert_eq!((request.width, request.height), (2048, 2048));
    assert_eq!(request.scale, None);
    assert!(!request.upscale && !request.high_quality && request.dialog);
    assert_eq!(store.get(&EXPORT_FORMAT), FileFormat::Jpeg);
    let profile = store.get(&export_settings::registry::EXPORT_PROFILE);
    assert_eq!(profile, export_settings::Profile::Srgb);
    let flags = sizes(&["--width", "1024", "--hq", "true"]).unwrap();
    let request = flags.request(Some(&store));
    assert_eq!((request.width, request.height), (1024, 2048));
    assert!(request.high_quality);
    let full = with_preset("Full size JPEG", None).unwrap();
    // A single limit given never upscales, the preset's other side left at 0.
    let one = sizes(&["--width", "8000", "--upscale", "true"]).unwrap();
    let request = one.request(Some(&full));
    assert_eq!((request.width, request.height), (8000, 0));
    assert!(request.upscale && !request.dialog);
    let request = sizes(&[]).unwrap().request(Some(&full));
    assert_eq!((request.width, request.height), (0, 0));
    // No preset: darktable-cli's flags, the settings' size left alone.
    let request = sizes(&[]).unwrap().request(None);
    assert_eq!((request.width, request.high_quality), (0, true));
}

/// `--preset NAME` takes a built-in by its id first, then the person's preset named
/// exactly NAME, then a built-in by its English name; none is an error naming the
/// presets there are, and one a newer Apertrust wrote is refused.
#[test]
fn a_preset_is_named_by_a_built_in_s_id_then_the_person_s_then_a_built_in_s_name() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let write = |name: &str, settings: &[(&str, &str)], version: u32| {
        let mut stored = presets::Stored::new(presets::Kind::Preset, name);
        stored.settings_tool = Some("export".to_owned());
        stored.settings = (settings.iter())
            .map(|(key, text)| (key.to_string(), text.to_string()))
            .collect();
        stored.version = version;
        let path = folder.join(format!("{}.appreset", presets::file_name(name)));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(path, stored.to_xml("0.1.0")).unwrap();
    };
    write("for-sharing", &[("export.size.width", "100")], 1);
    write("For sharing", &[("export.size.width", "300")], 1);
    write("Web", &[("export.format", "png")], 1);
    write("Later", &[], 2);
    let width = |name: &str| {
        let store = with_preset(name, Some(&folder)).unwrap();
        store.get(&export_settings::registry::EXPORT_SIZE_WIDTH)
    };
    // The id first, then the person's by exact name, before the built-in's name.
    assert_eq!(width("for-sharing"), 2048.0);
    assert_eq!(width("For sharing"), 300.0);
    assert_eq!(width("Full size JPEG"), 0.0);
    let web = with_preset("Web", Some(&folder)).unwrap();
    assert_eq!(web.get(&EXPORT_FORMAT), FileFormat::Png);
    let none = export_preset("web", Some(&folder)).unwrap_err().to_string();
    assert!(none.contains("for-sharing, full-size-jpeg"), "{none}");
    assert!(none.contains("Web"), "{none}");
    let later = export_preset("Later", Some(&folder))
        .unwrap_err()
        .to_string();
    assert!(later.contains("cannot apply"), "{later}");
    assert!(export_preset("Web", None).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}
