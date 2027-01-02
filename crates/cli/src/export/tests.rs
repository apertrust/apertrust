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
/// is the format and no part of the name, a folder that exists is `FOLDER/$(FILE.NAME)`
/// and an `-o` left out is the setting's.
#[test]
fn output_is_the_pattern_over_export_disk_path() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-dest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let conf = ["export.disk.path=~/shots/$(FILE.NAME)", "export.format=png"];
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let jpeg = Format::Jpeg(jpeg::Options::default());
    let png = Format::Png(png::Options::default());
    let ask = export_preview::ask();
    let destination = |output: Option<&Path>| destination(output, &store, &ask).expect("a pattern");

    assert_eq!(
        destination(Some(Path::new("$(FILE.NAME)_x.jpg"))),
        ("$(FILE.NAME)_x".to_owned(), jpeg)
    );
    assert_eq!(
        destination(Some(Path::new("out/a.b.png"))),
        ("out/a.b".to_owned(), png)
    );
    // Left out: the setting's pattern and format.
    assert_eq!(destination(None), ("~/shots/$(FILE.NAME)".to_owned(), png));
    // A folder that exists: its files by their names, in export.format's format.
    let text = folder.to_string_lossy().replace('\\', "/");
    let expected = (format!("{text}/$(FILE.NAME)"), png);
    assert_eq!(destination(Some(&folder)), expected);
    assert_eq!(destination(Some(&folder.join(""))), expected);
    std::fs::remove_dir_all(&folder).expect("removed");
    // A name with no extension that is no folder is an error, as darktable-cli's.
    assert!(
        crate::export::destination(Some(&folder), &store, &ask)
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
        parsed(&["a.ARW", "b.ARW", "-o", "out/$(FILE.NAME).jpg"]),
        Ok((2, Some(PathBuf::from("out/$(FILE.NAME).jpg"))))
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

/// Through the session's job, a photo whose camera lensfun's database lacks is written
/// uncorrected and the command succeeds, so its status is 0, with a warning line on
/// stderr naming the photo, the tool and the Lensfun method's note (decision 171).
#[test]
fn the_job_writes_a_photo_whose_camera_lensfun_lacks_and_warns_of_it() {
    use apertrust_engine::gpu::GpuOptions;
    use apertrust_tools::testing::UNKNOWN_CAMERA_NOTE;

    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return;
    };
    let folder = std::env::temp_dir().join(format!("apertrust-cli-notes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let warnings = export_unknown_camera(gpu, &folder);
    assert_eq!(
        warnings,
        format!(
            "apertrust-cli: {}: warning: unknown_camera: {UNKNOWN_CAMERA_NOTE}\n",
            folder.join("a.ARW").display()
        )
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// The variable that makes [`the_job_writes_a_photo_without_lensfun_s_database_and_warns_of_it`]
/// the child that exports, naming the folder it exports in.
const NO_DATABASE: &str = "APERTRUST_CLI_TEST_NO_LENSFUN_DATABASE";

/// Without lensfun's database, as in a package whose `lensfun/` folder is missing, the job
/// writes the photo uncorrected and the command succeeds, so its status is 0, with one
/// warning line naming the photo, the tool and the database's first file, which it cannot
/// read (decision 171). A run reads the database once, so the export runs in a child: a
/// copy of this test program in a package that holds its kind and no `lensfun/`.
#[test]
fn the_job_writes_a_photo_without_lensfun_s_database_and_warns_of_it() {
    use apertrust_base::folders::{PACKAGE_KIND, package_resources};
    use apertrust_engine::gpu::GpuOptions;
    use apertrust_operations::lens::lensfun;

    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return;
    };
    if let Some(folder) = std::env::var_os(NO_DATABASE) {
        let folder = PathBuf::from(folder);
        let warnings = export_unknown_camera(gpu, &folder);
        std::fs::write(folder.join("warnings.txt"), warnings).unwrap();
        return;
    }
    drop(gpu);
    let folder =
        std::env::temp_dir().join(format!("apertrust-cli-no-lensfun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    // The copy of this program is large: removed however the test ends.
    let _removed = Removed(folder.clone());
    let exe = std::env::current_exe().unwrap();
    let bin = folder.join("package").join("bin");
    let program = bin.join(exe.file_name().unwrap());
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::copy(&exe, &program).unwrap();
    let Ok(resources) = package_resources(&program) else {
        eprintln!("this platform keeps a package's resources in no folder");
        return;
    };
    std::fs::create_dir_all(&resources).unwrap();
    std::fs::write(resources.join(PACKAGE_KIND), "tarball\n").unwrap();
    let test = "export::tests::the_job_writes_a_photo_without_lensfun_s_database_and_warns_of_it";
    let child = std::process::Command::new(&program)
        .args([test, "--exact", "--test-threads=1", "--nocapture"])
        .env(NO_DATABASE, &folder)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "the child's export: {}\n{}{}",
        child.status,
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let warnings = std::fs::read_to_string(folder.join("warnings.txt")).unwrap();
    let line = format!(
        "apertrust-cli: {}: warning: unknown_camera: the Lensfun method: lensfun's database is \
         unavailable: cannot read its file {} in {}: ",
        folder.join("a.ARW").display(),
        lensfun::FILES[0].0,
        resources.join(lensfun::FOLDER).display()
    );
    assert!(warnings.starts_with(&line), "{warnings}");
    assert_eq!(warnings.lines().count(), 1, "{warnings}");
    assert!(warnings.ends_with('\n'), "{warnings}");
}

/// A folder removed when this is dropped, a test's end or its panic.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A synthetic photo in `folder`, `a.ARW`, exported through the session's job into
/// `out/a.png` with [`UnknownCamera`](apertrust_tools::testing::UnknownCamera) turned on,
/// as a person turns it on: the warnings the job printed. The job must succeed and write
/// the file.
fn export_unknown_camera(gpu: GpuContext, folder: &Path) -> String {
    use std::sync::mpsc;

    use apertrust_engine::session::Event;
    use apertrust_export::settings::OnConflict;
    use apertrust_tools::testing::UnknownCamera;

    std::fs::create_dir_all(folder).unwrap();
    // The session's raws are synthetic, whatever the file holds.
    let photo = folder.join("a.ARW");
    std::fs::write(&photo, b"synthetic").unwrap();
    let (woken, wakes) = mpsc::channel();
    let session = session::testing::start(gpu, OPERATIONS, &[&UnknownCamera], "0.1.0", move || {
        let _ = woken.send(());
    });
    let until = |done: &dyn Fn(&Event) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(600);
        while !session.events().iter().any(done) {
            assert!(Instant::now() < deadline, "the session did not answer");
            let _ = wakes.recv_timeout(Duration::from_millis(200));
        }
    };
    // The tool on in the photo's edit, as a person turns it on, which the job exports.
    let open = session.send(session::Command::Open(photo.clone()));
    until(&|e| matches!(e, Event::Values(values) if values.live && values.through >= open));
    let on = session.send(session::Command::Enable {
        tool: "unknown_camera".to_owned(),
        on: true,
    });
    until(&|e| matches!(e, Event::Values(values) if values.through >= on));
    let out = folder.join("out");
    let settings = ExportSettings {
        path: format!("{}/$(FILE.NAME)", out.display()).replace('\\', "/"),
        on_conflict: OnConflict::CreateUniqueFilename,
        format: Format::Png(png::Options::default()),
        size: Request::default(),
    };
    let mut warnings = Vec::new();
    let files = [photo];
    let places = Places::default();
    run_job(&session, &wakes, &files, settings, places, &mut warnings).expect("exported");
    assert!(out.join("a.png").is_file());
    String::from_utf8(warnings).unwrap()
}

/// How long a hung folder's ask waits, and how long the folder hangs: an ask with no bound
/// takes all of it.
const ASK_WAIT: Duration = Duration::from_millis(50);
const FOLDER_HANGS: Duration = Duration::from_secs(10);

/// An ask for which every folder hangs, as on a share that does not answer: it gives up
/// after [`ASK_WAIT`], as the real one does after 2 s.
fn hanging_ask() -> Ask {
    std::sync::Arc::new(|folder, _| {
        let asked = folder.to_owned();
        apertrust_library::testing::ask_folder_waiting(folder, None, ASK_WAIT, move || {
            std::thread::sleep(FOLDER_HANGS);
            apertrust_export::disk::preflight(&asked)
        })
    })
}

/// Runs `export_all` on two photos that do not exist, to `output`, `-o`, or with none to the
/// pattern `conf` sets, through the job's path or, with `--tile`, the direct render, asking
/// through `ask`: what it returned and how long it took.
fn export_to(
    output: Option<&Path>,
    conf: &[String],
    tile: Option<u32>,
    ask: &Ask,
) -> (Result<()>, Duration) {
    use apertrust_engine::gpu::GpuOptions;
    use apertrust_engine::settings::Options;
    use apertrust_plugin::WarpInterpolator;
    use apertrust_tools::processing::dynamic_range::Method;

    let engine = Options {
        gpu: GpuOptions::default(),
        budget: None,
        anticipate_move: 1.0,
        warp_interpolator: WarpInterpolator::default(),
        lower_slow_drags: false,
        freeze_slow_drags: false,
        move_geometry_drags: true,
        tone_mapper: Method::default(),
        sources: [Source::Default; 3],
    };
    let overrides = Overrides::read(conf, &registries()).expect("read");
    let store = Store::nowhere(&registries()).with_overrides(&overrides);
    let photos = [Path::new("a.ARW").to_owned(), Path::new("b.ARW").to_owned()];
    let started = Instant::now();
    let result = export_all(
        &photos,
        output,
        &Request::default(),
        &store,
        &SetFlags::default(),
        &[],
        engine,
        None,
        tile,
        ask,
    );
    (result, started.elapsed())
}

/// The direct render, which `--tile`, `--skip`, `--runs`, `--set` and `--param` choose in
/// place of the job, asks the folder the photos go under before any photo, as the job does:
/// one that does not answer, as on a share that hangs, ends the run within the bound with
/// the job's reason and no file or folder made. The pattern is the setting's, no `-o`, so
/// only the direct render's own ask meets the folder. The photos are none that exist, so a
/// run that went on to the first would fail on it in another way.
#[test]
fn the_direct_render_stops_on_a_folder_that_does_not_answer_before_any_photo() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-hang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let _removed = Removed(folder.clone());
    std::fs::create_dir_all(&folder).unwrap();
    let out = folder.join("out");
    // A pattern reads `/` only, a `\` escaping, so Windows' separators are given as `/`.
    let typed = out.to_string_lossy().replace('\\', "/");
    let conf = [
        format!("export.disk.path={typed}/$(FILE.NAME)"),
        "export.format=png".to_owned(),
    ];
    let (result, took) = export_to(None, &conf, Some(256), &hanging_ask());
    assert!(took < FOLDER_HANGS / 2, "ended in {took:?}");
    let error = result.unwrap_err();
    // The folder is named in the system's separators, though typed with `/`.
    assert_eq!(
        error.to_string(),
        format!("{} is not answering", out.display())
    );
    // Nothing made: not the folder, no file, no temporary one.
    assert!(!out.exists());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

/// A path given with `-o` is asked before it is read, to tell a folder from a file, on both
/// paths, the job's and the direct render's: one that does not answer ends the run within
/// the bound with its reason, the folder named, nothing made. The folder is one that is
/// missing, so a run that read the path first finds no extension in it and fails on that.
/// `-o` is a path as written, never a pattern: one with a `$` in its name, as a hidden
/// Windows share's, is asked whole, not cut before the `$`.
#[test]
fn output_naming_a_folder_that_does_not_answer_stops_before_it_is_read() {
    let folder = std::env::temp_dir().join(format!("apertrust-cli-o-hang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let _removed = Removed(folder.clone());
    std::fs::create_dir_all(&folder).unwrap();
    let ask = hanging_ask();
    for name in ["out", "out$"] {
        let out = folder.join(name);
        for tile in [None, Some(256)] {
            let (result, took) = export_to(Some(&out), &[], tile, &ask);
            assert!(
                took < FOLDER_HANGS / 2,
                "ended in {took:?}, {name}, tile {tile:?}"
            );
            assert_eq!(
                result.unwrap_err().to_string(),
                format!("{} is not answering", out.display()),
                "{name}, tile {tile:?}"
            );
            assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        }
    }
}

/// The direct render, whose photos are rendered outside the job, refuses a photo whose file
/// its pattern puts in a folder of a camera card's `DCIM`, as the job does (decision 85). The
/// pattern starts with a variable, so no folder is asked first and this per-photo check is
/// what refuses it; a photo off the card, or put elsewhere on it than in `DCIM`, is let
/// through. No raw is decoded: the check runs on the values the render has made, just before
/// the folder is made.
#[test]
fn the_direct_render_refuses_a_photo_whose_folder_is_in_a_camera_cards_dcim() {
    use apertrust_export::settings::OnConflict;

    let card = crate::testing::Card::new("direct");
    let elsewhere =
        std::env::temp_dir().join(format!("apertrust-cli-direct-{}", std::process::id()));
    let _removed = Removed(elsewhere.clone());
    std::fs::create_dir_all(&elsewhere).unwrap();
    let pattern = "$(FILE.FOLDER)/apertrust_exported/$(FILE.NAME)";
    let disk = Disk::new(pattern, OnConflict::CreateUniqueFilename, 2, None).unwrap();
    let names = names::Export::new(
        names::now(),
        variables::Size {
            width: 0,
            height: 0,
        },
        false,
        "0.1.0",
        Places::default(),
    );
    let zero = variables::Size {
        width: 0,
        height: 0,
    };
    let sizes = names::Sizes {
        sensor: zero,
        developed: zero,
        crop: zero,
    };
    let values = |photo: &Path| {
        let copy = names::CopyFields::default();
        names.values(photo, &Shot::default(), 1, sizes, &copy)
    };
    let error = refuse_card(&disk, &values(&card.photo()), "png").unwrap_err();
    let made = card.photos().join("apertrust_exported");
    assert_eq!(
        error.to_string(),
        format!(
            "{} is in the DCIM folder of the camera card EOS_DIGITAL: choose a folder outside DCIM, or off the card",
            made.display()
        )
    );
    assert!(!made.exists());
    assert_eq!(card.files(), ["IMG.ARW"]);
    // Off the card, the photo goes on.
    refuse_card(&disk, &values(&elsewhere.join("b.ARW")), "png").unwrap();
    // On the card, outside its DCIM, it goes on too.
    let top = card.top().to_string_lossy().replace('\\', "/");
    let outside = format!("{top}/Frame/$(FILE.NAME)");
    let disk = Disk::new(&outside, OnConflict::CreateUniqueFilename, 2, None).unwrap();
    refuse_card(&disk, &values(&card.photo()), "png").unwrap();
    assert!(!card.top().join("Frame").exists());
}

/// Through the session's job, a photo of a camera card exported with the default Export
/// settings' pattern, beside itself in its `DCIM`, is refused, so the command fails with the
/// card's name in its reason and nothing is made on the card (decision 85).
#[test]
fn the_job_refuses_a_destination_in_a_camera_cards_dcim_and_the_command_fails() {
    use std::sync::mpsc;

    use apertrust_engine::gpu::GpuOptions;
    use apertrust_export::settings::OnConflict;

    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a session needs one");
        return;
    };
    let card = crate::testing::Card::new("export");
    let (woken, wakes) = mpsc::channel();
    let session = session::testing::start(gpu, OPERATIONS, TOOLS, "0.1.0", move || {
        let _ = woken.send(());
    });
    let settings = ExportSettings {
        path: "$(FILE.FOLDER)/apertrust_exported/$(FILE.NAME)".to_owned(),
        on_conflict: OnConflict::CreateUniqueFilename,
        format: Format::Png(png::Options::default()),
        size: Request::default(),
    };
    let files = [card.photo()];
    let mut warnings = Vec::new();
    let result = run_job(
        &session,
        &wakes,
        &files,
        settings,
        Places::default(),
        &mut warnings,
    );
    let message = format!("{:#}", result.unwrap_err());
    let made = card.photos().join("apertrust_exported");
    let expected = format!(
        "{} is in the DCIM folder of the camera card EOS_DIGITAL: choose a folder outside DCIM, or off the card",
        made.display()
    );
    assert_eq!(message, expected);
    assert_eq!(card.files(), ["IMG.ARW"]);
}
