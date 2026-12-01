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

use std::io;

use apertrust_base::settings::{Applies, Overrides, Owner, Storage};

use super::registry::*;
use super::*;
use crate::size;

/// Settings held in a text, read and never written.
struct Text<'a>(&'a str);

impl Storage for Text<'_> {
    fn location(&self) -> String {
        "settings.toml".to_owned()
    }

    fn read(&self) -> io::Result<Option<String>> {
        Ok((!self.0.is_empty()).then(|| self.0.to_owned()))
    }

    fn write(&mut self, _: &str) -> io::Result<()> {
        unreachable!("a store that never writes")
    }

    fn set_aside(&mut self) -> io::Result<String> {
        unreachable!("a store that never writes")
    }
}

/// The store `file` and `--conf`'s `conf` give, as the CLI opens it.
fn read(file: &str, conf: &[&str]) -> Store {
    let overrides = Overrides::read(conf, registry::ALL).expect("read");
    Store::read_only(&Text(file), registry::ALL).with_overrides(&overrides)
}

/// Each export setting with darktable's key and what darktable's conf reads for
/// it with nothing in darktablerc: `darktableconfig.xml.in`'s default, or, for a key it
/// does not declare, none, the empty text (`_conf_get_var`), which its getters read as
/// 0 and false.
const DARKTABLE: [(&str, &str, &str); 16] = [
    (
        "export.disk.path",
        "plugins/imageio/storage/disk/file_directory",
        "$(FILE_FOLDER)/darktable_exported/$(FILE_NAME)",
    ),
    (
        "export.disk.on_conflict",
        "plugins/imageio/storage/disk/overwrite",
        "",
    ),
    (
        "export.format",
        "plugins/lighttable/export/format_name",
        "jpeg",
    ),
    (
        "export.jpeg.quality",
        "plugins/imageio/format/jpeg/quality",
        "95",
    ),
    (
        "export.jpeg.subsample",
        "plugins/imageio/format/jpeg/subsample",
        "",
    ),
    (
        "export.png.bit_depth",
        "plugins/imageio/format/png/bpp",
        "8",
    ),
    (
        "export.png.compression",
        "plugins/imageio/format/png/compression",
        "5",
    ),
    (
        "export.size.mode",
        "plugins/lighttable/export/dimensions_type",
        "0",
    ),
    ("export.size.width", "plugins/lighttable/export/width", "0"),
    (
        "export.size.height",
        "plugins/lighttable/export/height",
        "0",
    ),
    (
        "export.size.dpi",
        "plugins/lighttable/export/print_dpi",
        "300",
    ),
    (
        "export.size.scale",
        "plugins/lighttable/export/resizing_factor",
        "",
    ),
    (
        "export.size.upscale",
        "plugins/lighttable/export/upscale",
        "",
    ),
    (
        "export.size.high_quality",
        "plugins/lighttable/export/high_quality_processing",
        "false",
    ),
    ("export.profile", "plugins/lighttable/export/icctype", "-1"),
    (
        "export.ask_before_overwrite",
        "plugins/lighttable/export/ask_before_export_overwrite",
        "true",
    ),
];

/// What darktable's conf reads for `id`'s key with nothing in darktablerc.
fn darktable(id: &str) -> &'static str {
    let found = DARKTABLE.iter().find(|(ours, ..)| *ours == id);
    found
        .unwrap_or_else(|| panic!("no darktable key for {id}"))
        .2
}

/// `id`'s as `dt_conf_get_int` reads it: none is 0.
fn int(id: &str) -> i32 {
    let text = darktable(id);
    if text.is_empty() {
        0
    } else {
        text.parse().expect("a number")
    }
}

/// `id`'s as `dt_conf_get_bool` reads it: false where it starts with F, f or 0, or is
/// empty.
fn boolean(id: &str) -> bool {
    !matches!(
        darktable(id).bytes().next(),
        None | Some(b'F' | b'f' | b'0')
    )
}

/// The option of `T` darktable's number for it names: its place in darktable's order.
fn nth<T: Choice>(n: i32) -> T {
    T::OPTIONS[usize::try_from(n).expect("a place")].0
}

fn id<T: Choice + PartialEq>(value: T) -> &'static str {
    let option = T::OPTIONS.iter().find(|(option, _)| *option == value);
    option.expect("an option").1
}

fn ids<T: Choice>() -> Vec<&'static str> {
    T::OPTIONS.iter().map(|(_, id)| *id).collect()
}

/// The export settings darktable keeps no conf key for: Apertrust's own.
const OWN: [&str; 1] = ["export.metadata.notes"];

#[test]
fn the_export_settings_are_generated_from_the_schema() {
    let ids: Vec<&str> = registry::ALL.iter().map(|setting| setting.id()).collect();
    let darktable_s: Vec<&str> = (ids.iter().copied())
        .filter(|id| !OWN.contains(id))
        .collect();
    assert_eq!(darktable_s, DARKTABLE.map(|(id, ..)| id));
    assert!(OWN.iter().all(|own| ids.contains(own)));
    // Notes stay out of exported files unless the person includes them.
    assert!(!registry::EXPORT_METADATA_NOTES.default());
    assert_eq!(EXPORT_JPEG_QUALITY.owner, Owner::Export);
    assert_eq!(EXPORT_DISK_PATH.owner, Owner::Export);
    assert_eq!(EXPORT_PROFILE.applies, Applies::AtOnce);
}

/// Every default darktable's, its key's as darktable reads it with nothing in
/// darktablerc, but File on disk's folder, `apertrust_exported` (D6), and Scale's: "1",
/// which darktable's reset and its first export write, where its conf reads none,
/// both 1.
#[test]
fn every_default_is_darktable_s() {
    let path = darktable("export.disk.path").replace("darktable_", "apertrust_");
    assert_eq!(EXPORT_DISK_PATH.default(), path);
    assert_eq!(
        EXPORT_DISK_ON_CONFLICT.default(),
        nth(int("export.disk.on_conflict"))
    );
    assert_eq!(id(EXPORT_FORMAT.default()), darktable("export.format"));
    assert_eq!(
        EXPORT_JPEG_QUALITY.default(),
        int("export.jpeg.quality") as f32
    );
    assert_eq!(
        EXPORT_JPEG_SUBSAMPLE.default(),
        nth(int("export.jpeg.subsample"))
    );
    assert_eq!(
        id(EXPORT_PNG_BIT_DEPTH.default()),
        darktable("export.png.bit_depth")
    );
    assert_eq!(
        EXPORT_PNG_COMPRESSION.default(),
        int("export.png.compression") as f32
    );
    assert_eq!(EXPORT_SIZE_MODE.default(), nth(int("export.size.mode")));
    assert_eq!(EXPORT_SIZE_WIDTH.default(), int("export.size.width") as f32);
    assert_eq!(
        EXPORT_SIZE_HEIGHT.default(),
        int("export.size.height") as f32
    );
    assert_eq!(EXPORT_SIZE_DPI.default(), int("export.size.dpi") as f32);
    let scale = EXPORT_SIZE_SCALE.default();
    assert_eq!(scale, "1");
    assert_eq!(
        size::scale_factor(scale),
        size::scale_factor(darktable("export.size.scale"))
    );
    assert_eq!(
        EXPORT_SIZE_UPSCALE.default(),
        boolean("export.size.upscale")
    );
    assert_eq!(
        EXPORT_SIZE_HIGH_QUALITY.default(),
        boolean("export.size.high_quality")
    );
    // -1 is image settings, `DT_COLORSPACE_NONE`; the others darktable keeps by their
    // type, not by their place.
    assert_eq!(int("export.profile"), -1);
    assert_eq!(EXPORT_PROFILE.default(), Profile::ImageSettings);
    assert!(boolean("export.ask_before_overwrite"));
    assert_eq!(
        EXPORT_ASK_BEFORE_OVERWRITE.default(),
        boolean("export.ask_before_overwrite")
    );
    // And the writers' own defaults are these, as darktable-cli's would be.
    let store = Store::nowhere(registry::ALL);
    assert_eq!(
        format(&store, FileFormat::Jpeg),
        Format::Jpeg(jpeg::Options::default())
    );
    assert_eq!(
        format(&store, FileFormat::Png),
        Format::Png(png::Options::default())
    );
}

/// Each range darktable's (`darktableconfig.xml.in`'s `min` and `max`): JPEG's quality
/// 5 to 100, PNG's compression 0 to 9, the dpi 72 to 9600, the sizes from 0 with no
/// most; and each choice's options darktable's, in its order, so the number darktable
/// keeps for one is its place, but the profile's, which darktable keeps by its type.
#[test]
fn each_range_and_each_choice_s_options_are_darktable_s() {
    assert_eq!(EXPORT_JPEG_QUALITY.range(), 5.0..=100.0);
    assert_eq!(EXPORT_PNG_COMPRESSION.range(), 0.0..=9.0);
    assert_eq!(EXPORT_SIZE_DPI.range(), 72.0..=9600.0);
    assert_eq!(EXPORT_SIZE_WIDTH.range(), 0.0..=f32::MAX);
    assert_eq!(EXPORT_SIZE_HEIGHT.range(), 0.0..=f32::MAX);
    // `dt_disk_onconflict_actions_t`, 0 to 3.
    assert_eq!(
        ids::<OnConflict>(),
        [
            "create_unique_filename",
            "overwrite",
            "overwrite_if_changed",
            "skip"
        ]
    );
    // `dt_imageio_jpeg_subsample_t`, 0 to 4.
    assert_eq!(
        ids::<jpeg::Subsample>(),
        ["auto", "444", "440", "422", "420"]
    );
    let options = jpeg::Subsample::OPTIONS.iter().map(|(option, _)| *option);
    assert!(options.eq(jpeg::Subsample::ALL));
    // `bpp`'s enum, as darktable declares it.
    assert_eq!(ids::<png::BitDepth>(), ["8", "16"]);
    // `dt_dimensions_type_t`, 0 to 3.
    assert_eq!(ids::<SizeMode>(), ["pixels", "cm", "inch", "scale"]);
    // darktable's names for the formats built.
    assert_eq!(ids::<FileFormat>(), ["jpeg", "png"]);
    // Image settings, which darktable keeps as -1, then its export profiles in `out_pos`
    // order, each kept as its `dt_colorspaces_color_profile_type_t`, sRGB's 1.
    assert_eq!(ids::<Profile>(), ["image_settings", "srgb"]);
}

/// A format's options are the file's, `--conf`'s over them for the run, as
/// darktable-cli's are darktablerc's with darktable's `--conf` over them.
#[test]
fn a_format_s_options_are_the_file_s_and_conf_s_over_them() {
    let file = "version = 1\n[export]\nformat = \"png\"\n\
                [export.jpeg]\nquality = 80\nsubsample = \"420\"\n\
                [export.png]\nbit_depth = \"16\"\ncompression = 9\n";
    let from_file = read(file, &[]);
    assert_eq!(
        format(&from_file, FileFormat::Jpeg),
        Format::Jpeg(jpeg::Options {
            quality: 80,
            subsample: jpeg::Subsample::S420,
            dpi: 300,
        })
    );
    assert_eq!(
        format(&from_file, FileFormat::Png),
        Format::Png(png::Options {
            bit_depth: png::BitDepth::Sixteen,
            compression: 9,
        })
    );
    let conf = [
        "export.jpeg.quality=70",
        "export.png.bit_depth=8",
        "export.png.compression=0",
    ];
    let from_conf = read(file, &conf);
    assert_eq!(
        format(&from_conf, FileFormat::Jpeg),
        Format::Jpeg(jpeg::Options {
            quality: 70,
            subsample: jpeg::Subsample::S420,
            dpi: 300,
        })
    );
    // 0, zlib's none, a level all the same, where darktable takes 5 only for a key it
    // has never kept (`dt_conf_key_exists`).
    assert_eq!(
        format(&from_conf, FileFormat::Png),
        Format::Png(png::Options {
            bit_depth: png::BitDepth::Eight,
            compression: 0,
        })
    );
    // Out of range, the nearer end; with decimals, rounded; an option none of the
    // type's, the default, warned of.
    let file = "version = 1\n[export.jpeg]\nquality = 2\nsubsample = \"4:2:0\"\n\
                [export.png]\ncompression = 6.6\n";
    let read = read(file, &[]);
    assert_eq!(
        format(&read, FileFormat::Jpeg),
        Format::Jpeg(jpeg::Options {
            quality: 5,
            ..jpeg::Options::default()
        })
    );
    assert_eq!(
        format(&read, FileFormat::Png),
        Format::Png(png::Options {
            compression: 7,
            ..png::Options::default()
        })
    );
    assert!(
        read.warnings()
            .iter()
            .any(|w| w.starts_with("export.jpeg.subsample")),
        "{:?}",
        read.warnings()
    );
}

/// A JPEG's density is the print dpi in the cm and inch modes, as darktable's export
/// module sets `metadata/resolution` to it there and back to 300 in the others.
#[test]
fn a_jpeg_s_density_is_the_print_dpi_in_the_print_modes() {
    let dpi = |file: &str| match format(&read(file, &[]), FileFormat::Jpeg) {
        Format::Jpeg(options) => options.dpi,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        dpi("version = 1\n[export.size]\nmode = \"cm\"\ndpi = 600\n"),
        600
    );
    assert_eq!(
        dpi("version = 1\n[export.size]\nmode = \"inch\"\ndpi = 72\n"),
        72
    );
    assert_eq!(dpi("version = 1\n[export.size]\nmode = \"inch\"\n"), 300);
    for mode in ["pixels", "scale"] {
        let file = format!("version = 1\n[export.size]\nmode = \"{mode}\"\ndpi = 600\n");
        assert_eq!(dpi(&file), 300, "{mode}");
    }
}

/// The pairs of `settings`, as an Export preset holds them.
fn pairs(settings: &[(&str, &str)]) -> Vec<(String, String)> {
    (settings.iter())
        .map(|(key, text)| (key.to_string(), text.to_string()))
        .collect()
}

/// An Export preset sets every setting it holds, its own values and the defaults for
/// the rest, whatever was set before, but `export.ask_before_overwrite` and a setting
/// `--conf` holds; a value that cannot be read takes its default, a key no preset sets
/// is not applied.
#[test]
fn a_preset_sets_every_setting_it_holds_and_the_defaults_for_the_rest() {
    let file = "version = 1\n\
        [export]\nformat = \"png\"\nprofile = \"srgb\"\nask_before_overwrite = false\n\
        [export.jpeg]\nquality = 70\n[export.size]\nwidth = 640\n";
    let mut store = read(file, &["export.disk.path=~/given"]);
    let preset = pairs(&[
        ("export.format", "jpeg"),
        ("export.size.width", "2048"),
        ("export.size.height", "2048"),
        ("export.size.upscale", "maybe"),
        ("export.disk.path", "~/elsewhere"),
        ("export.ask_before_overwrite", "true"),
        ("export.someday", "1"),
    ]);
    apply_preset(&mut store, &preset);
    assert_eq!(store.get(&registry::EXPORT_FORMAT), FileFormat::Jpeg);
    assert_eq!(store.get(&EXPORT_SIZE_WIDTH), 2048.0);
    assert_eq!(store.get(&EXPORT_SIZE_HEIGHT), 2048.0);
    // Not in the preset, or unreadable: the default.
    assert_eq!(store.get(&EXPORT_JPEG_QUALITY), 95.0);
    assert_eq!(store.get(&registry::EXPORT_PROFILE), Profile::ImageSettings);
    assert!(!store.get(&EXPORT_SIZE_UPSCALE));
    // `--conf`'s, and the one no preset sets, as they were.
    assert_eq!(store.get(&registry::EXPORT_DISK_PATH), "~/given");
    assert!(!store.get(&EXPORT_ASK_BEFORE_OVERWRITE));
}

/// What a preset saves is every setting it holds, as text in the schema's order, but
/// one `--conf` holds; applied to any store, it gives those settings back.
#[test]
fn a_preset_saves_every_setting_it_holds_but_conf_s_and_gives_them_back() {
    let file = "version = 1\n[export]\nformat = \"png\"\n[export.png]\ncompression = 9\n\
        [export.size]\nmode = \"scale\"\nscale = \"1/2\"\nhigh_quality = true\n";
    let store = read(file, &["export.profile=srgb"]);
    let saved = preset_settings(&store);
    let keys: Vec<&str> = saved.iter().map(|(key, _)| key.as_str()).collect();
    let expected: Vec<&str> = (in_presets().map(|s| s.id()))
        .filter(|id| *id != "export.profile")
        .collect();
    assert_eq!(keys, expected);
    let text = |key: &str| {
        saved
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, t)| t.as_str())
    };
    assert_eq!(text("export.format"), Some("png"));
    assert_eq!(text("export.png.compression"), Some("9"));
    assert_eq!(text("export.size.scale"), Some("1/2"));
    assert_eq!(text("export.size.high_quality"), Some("true"));
    let mut other = read("version = 1\n[export.jpeg]\nquality = 50\n", &[]);
    apply_preset(&mut other, &saved);
    let mut back = preset_settings(&other);
    let profile = back.iter().position(|(key, _)| key == "export.profile");
    assert_eq!(
        profile.map(|at| back.remove(at)),
        Some(("export.profile".into(), "image_settings".into()))
    );
    assert_eq!(back, saved);
    assert!(!in_presets().any(|s| s.id() == "export.ask_before_overwrite"));
}

/// The size the settings ask for, as the tool asks it: by scale its text alone, else the
/// largest width and height, with the export module's rule.
#[test]
fn the_size_is_the_tool_s_by_its_mode() {
    let size = |file: &str| super::size(&read(file, &[]));
    assert_eq!(
        size("version = 1\n[export.size]\nwidth = 2048\nheight = 1024\nupscale = true\n"),
        Request {
            width: 2048,
            height: 1024,
            scale: None,
            upscale: true,
            high_quality: false,
            dialog: true,
        }
    );
    let scaled =
        size("version = 1\n[export.size]\nmode = \"scale\"\nwidth = 2048\nscale = \"0.5\"\n");
    assert_eq!((scaled.width, scaled.height), (0, 0));
    assert_eq!(scaled.scale.as_deref(), Some("0.5"));
}
