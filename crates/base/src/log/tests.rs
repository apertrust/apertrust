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

use super::*;

#[test]
fn switches_parse_domains_all_and_verbose() {
    assert_eq!(
        Switches::parse(&["perf", "pipe,perf"]).unwrap(),
        Switches {
            domains: vec!["perf", "pipe"],
            verbose: false
        }
    );
    let all = Switches::parse(&["all", "verbose"]).unwrap();
    assert_eq!(all.domains.len(), DOMAINS.len());
    assert!(all.verbose);
    // darktable's name for its signals turns on the events.
    assert_eq!(
        Switches::parse(&["signal", "event"]).unwrap().domains,
        ["event"]
    );
    assert!(matches!(
        Switches::parse(&["opencl"]),
        Err(Error::UnknownDomain(name)) if name == "opencl"
    ));
}

#[test]
fn warnings_always_show_and_domains_only_when_on() {
    let none = Switches::default();
    assert!(none.admits("rawler::decoders", Level::WARN));
    assert!(none.admits("perf", Level::ERROR));
    assert!(!none.admits("perf", Level::DEBUG));

    let perf = Switches::parse(&["perf"]).unwrap();
    assert!(perf.admits("perf", Level::DEBUG));
    assert!(!perf.admits("perf", Level::TRACE));
    assert!(!perf.admits("pipe", Level::DEBUG));
}

#[test]
fn domains_match_targets_exactly() {
    let raw = Switches::parse(&["raw", "gpu"]).unwrap();
    assert!(raw.admits("raw", Level::DEBUG));
    assert!(!raw.admits("rawler::decoders", Level::DEBUG));
    assert!(!raw.admits("gpu_alloc", Level::DEBUG));
    assert!(!raw.admits("wgpu_core::device", Level::INFO));
}

#[test]
fn verbose_adds_detail_and_wgpus_own_lines() {
    let gpu = Switches::parse(&["gpu", "verbose"]).unwrap();
    assert!(gpu.admits("gpu", Level::TRACE));
    assert!(gpu.admits("wgpu_hal::vulkan", Level::INFO));
    assert!(!gpu.admits("wgpu_hal::vulkan", Level::DEBUG));
}

/// Held by each test that logs through a dispatcher of its own: tracing's callsites
/// keep one interest for every dispatcher, rebuilt as a filter changes, and a rebuild
/// in another test meanwhile can lose an event of this one's.
pub(super) fn serial() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The lines `log` writes with `switches` on, each without its time.
fn written(switches: &[&str], log: impl FnOnce()) -> (Vec<String>, Option<String>) {
    let _serial = serial();
    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let captured = Captured::default();
    let writer = captured.clone();
    let switches = Switches::parse(switches).unwrap();
    let (lines, shared) = layer(Instant::now(), switches.verbose, move || writer.clone());
    let subscriber = tracing_subscriber::registry().with(lines.with_filter(switches));
    tracing::subscriber::with_default(subscriber, log);
    let text = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let untimed = |line: &str| line.get(11..).unwrap_or_default().to_owned();
    let lines = text.lines().map(untimed).collect();
    (lines, shared.repeats().as_deref().map(untimed))
}

/// rawler's warnings for one Canon EOS 5D Mark IV raw (B13A0729.CR2), as it logs them.
fn lens_lookup() {
    tracing::warn!(
        target: "rawler::lens",
        "Found multiple (10) lens definitions, unable to determine which lens to use. \
         Please open an issue at https://github.com/dnglab/dnglab/issues and provide this \
         message (optionally the RAW file, if you can license it under CC0-license)."
    );
    tracing::warn!(
        target: "rawler::lens",
        "No lens definition found in database, search parameters: Mounts: [\"cn-mount\", \
         \"ef-mount\"], ID: '137:0', Keyname: '24-70mm', Focal len: '40/1'. Please open an \
         issue at https://github.com/dnglab/dnglab/issues and provide this message \
         (optionally the RAW file, if you can license it under CC0-license)."
    );
    tracing::warn!(
        target: "rawler::decoders",
        "Lens resolver found no matching lens, falling back to EXIF lens data: make: None, \
         model: Some(\"24-70mm\"), spec: Some([Rational {{ n: 24, d: 1 }}])"
    );
}

#[test]
fn rawlers_lens_lookups_are_one_line_of_the_raw_domain() {
    let (lines, _) = written(&[], || {
        lens_lookup();
        tracing::warn!(target: "rawler::decoders", "ARW makernote not found");
    });
    assert_eq!(lines, ["[raw] warning: ARW makernote not found"]);

    let (lines, _) = written(&["raw"], || {
        lens_lookup();
        tracing::debug!(target: "raw", "levels: black 511, white 14008");
        lens_lookup();
    });
    assert_eq!(
        lines,
        [
            "[raw] lens: not identified by rawler",
            "[raw] levels: black 511, white 14008",
            "[raw] lens: not identified by rawler",
        ]
    );
}

/// rawler's decoders' warnings when a raw carries no lens, as the Panasonic DC-S5M2's,
/// are the raw domain's too, so none is written without `-d`.
#[test]
fn rawlers_missing_lens_data_is_the_raw_domains_too() {
    let missing = || {
        tracing::warn!(target: "rawler::decoders::rw2", "No lens data available");
        tracing::warn!(target: "rawler::decoders::orf", "No lens data found");
        tracing::warn!(
            target: "rawler::decoders::cr2",
            "Camera settings in makernote not found, no lens data available"
        );
        tracing::warn!(
            target: "rawler::decoders::nef",
            "Failed to read lens information: UnexpectedEof"
        );
    };
    let (lines, _) = written(&[], missing);
    assert!(lines.is_empty(), "{lines:?}");
    // With `raw` on, each is the one lens line, which the repeats then count.
    let (lines, _) = written(&["raw"], missing);
    assert_eq!(lines, ["[raw] lens: not identified by rawler"]);
}

/// arboard's fallback to the X11 clipboard, as on GNOME's Wayland, shows only with
/// `verbose`, whole; arboard's other warnings, and the same text from elsewhere, show.
#[test]
fn arboards_clipboard_fallback_shows_only_with_verbose() {
    const FALLBACK: &str = "Tried to initialize the wayland data control protocol \
                            clipboard, but failed. Falling back to the X11 clipboard \
                            protocol. The error was: A required Wayland protocol \
                            (ext-data-control, or wlr-data-control version 1) is not \
                            supported by the compositor";
    let fallback = || tracing::warn!(target: "arboard::platform::linux", "{FALLBACK}");
    let (lines, _) = written(&[], fallback);
    assert!(lines.is_empty(), "{lines:?}");
    let (lines, _) = written(&["gpu"], fallback);
    assert!(lines.is_empty(), "{lines:?}");
    let (lines, _) = written(&["verbose"], fallback);
    assert_eq!(lines, [format!("[arboard] warning: {FALLBACK}")]);

    let (lines, _) = written(&[], || {
        tracing::warn!(target: "arboard::platform::linux", "Failed to get clipboard");
        tracing::warn!(target: "smithay_clipboard", "{FALLBACK}");
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "[arboard] warning: Failed to get clipboard");
    assert!(
        lines[1].starts_with("[smithay_clipboard] warning: Tried to initialize"),
        "{lines:?}"
    );
}

/// The kept log follows stderr's rule: arboard's fallback is kept only with `verbose`
/// chosen, arboard's other lines always. (Each stage logs from its own call sites, which
/// `tracing` caches the interest of.)
#[test]
fn the_kept_log_keeps_arboards_clipboard_fallback_only_with_verbose() {
    const FALLBACK: &str = "Tried to initialize the wayland data control protocol \
                            clipboard, but failed. Falling back to the X11 clipboard protocol.";
    let _serial = serial();
    let (kept, dispatch) = Kept::scoped::<&str>(&[]).unwrap();
    let texts = || -> Vec<String> {
        let read = kept.read(&mut kept::Cursor::default());
        let text = |line: &kept::Line| line.text().get(10..).unwrap_or_default().to_owned();
        read.lines.iter().map(text).collect()
    };
    kept.keep(Some(&[]), String::new);
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::warn!(target: "arboard::platform::linux", "{FALLBACK}");
        tracing::error!(target: "arboard::platform::linux", "something else");
    });
    assert_eq!(texts().len(), 1, "{:?}", texts());
    assert!(texts()[0].ends_with("[arboard] error: something else"));

    kept.keep(Some(&[Domain::VERBOSE]), String::new);
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::warn!(target: "arboard::platform::linux", "{FALLBACK}");
    });
    let kept_lines = texts();
    assert_eq!(kept_lines.len(), 2, "{kept_lines:?}");
    assert!(kept_lines[1].ends_with(&format!("[arboard] warning: {FALLBACK}")));
}

/// sctk-adwaita's button-layout warnings, as GNOME's default layout brings at every
/// start, show only with `verbose`; its other warnings and its errors always.
#[test]
fn sctk_adwaitas_button_layout_warnings_show_only_with_verbose() {
    let frame = || {
        tracing::warn!(target: "sctk_adwaita::buttons", "Ignoring unknown button type: ");
        tracing::warn!(
            target: "sctk_adwaita::buttons",
            "No valid buttons found in configuration"
        );
        tracing::warn!(target: "sctk_adwaita", "a frame warning");
        tracing::error!(target: "sctk_adwaita", "trying to resize the hidden frame.");
    };
    let others = [
        "[sctk_adwaita] warning: a frame warning",
        "[sctk_adwaita] error: trying to resize the hidden frame.",
    ];
    let (lines, _) = written(&[], frame);
    assert_eq!(lines, others);
    let (lines, _) = written(&["all"], frame);
    assert_eq!(lines, others);
    let (lines, _) = written(&["verbose"], frame);
    assert_eq!(
        lines,
        [
            "[sctk_adwaita] warning: Ignoring unknown button type: ",
            "[sctk_adwaita] warning: No valid buttons found in configuration",
            others[0],
            others[1],
        ]
    );
}

#[test]
fn a_repeated_line_is_written_once_with_its_count() {
    let (lines, pending) = written(&[], || {
        for _ in 0..3 {
            tracing::warn!(target: "wgpu_core::device", "a buffer is too large");
        }
        tracing::warn!(target: "perf", "--scopes with --changes 0: no changes to count");
        // The same text, but an error now: both show.
        tracing::warn!(target: "wgpu_core::device", "a buffer is too large");
        tracing::error!(target: "wgpu_core::device", "a buffer is too large");
        tracing::error!(target: "wgpu_core::device", "a buffer is too large");
    });
    assert_eq!(
        lines,
        [
            "[gpu] warning: a buffer is too large",
            "[gpu] warning: a buffer is too large (repeated 2×)",
            "[perf] warning: --scopes with --changes 0: no changes to count",
            "[gpu] warning: a buffer is too large",
            "[gpu] error: a buffer is too large",
        ]
    );
    // What `Logging` writes as it is dropped.
    assert_eq!(
        pending.as_deref(),
        Some("[gpu] error: a buffer is too large (repeated 1×)\n")
    );

    // Two long messages that differ only past the width are two lines.
    let long = "x".repeat(120);
    let (lines, _) = written(&[], || {
        tracing::warn!(target: "rawler::tiff", "{long} a");
        tracing::warn!(target: "rawler::tiff", "{long} b");
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
}

#[test]
fn errors_of_other_crates_are_whole_on_one_line() {
    let error = "Validation Error\n\nCaused by:\n  In a CommandEncoder::copy_buffer_to_buffer, \
                 label = 'viewport frame'\n    Copy error\n      Source buffer \
                 (0, 1, Metal) with 'display 0' label has been destroyed";
    let (lines, _) = written(&[], || {
        tracing::error!(target: "wgpu_core::device", "{error}");
    });
    assert_eq!(lines, [format!("[gpu] error: {}", one_line(error))]);
    assert!(lines[0].ends_with("label has been destroyed"));
}

#[test]
fn other_crates_lines_fit_the_width() {
    assert_eq!(
        condense("ARW makernote not found", 80),
        "ARW makernote not found"
    );
    assert_eq!(
        condense(
            "Unsupported bps: 9. Please open an issue at https://github.com/dnglab/dnglab/issues and provide this message",
            80
        ),
        "Unsupported bps: 9."
    );
    let long = "Validation Error: in a set_bind_group command, the buffer binding is larger than the device allows for storage buffers";
    let cut = condense(long, 60);
    assert_eq!(cut.chars().count(), 60, "{cut}");
    assert!(cut.ends_with('…') && long.starts_with(cut.trim_end_matches('…')));
    assert_eq!(
        condense("Validation Error\n\nCaused by:\n  a buffer", 60),
        "Validation Error Caused by: a buffer"
    );
    // Cut, the innermost cause stays.
    let error = "Validation Error\n\nCaused by:\n  In a CommandEncoder::copy_buffer_to_buffer, \
                 label = 'viewport frame'\n    Source buffer has been destroyed";
    let cut = condense(error, 70);
    assert_eq!(cut.chars().count(), 70, "{cut}");
    assert!(cut.starts_with("Validation Error Caused by: In a"), "{cut}");
    assert!(cut.ends_with("… Source buffer has been destroyed"), "{cut}");
}

#[test]
fn library_targets_map_to_domains() {
    assert_eq!(domain_of("perf"), "perf");
    assert_eq!(domain_of("wgpu_hal::vulkan::instance"), "gpu");
    assert_eq!(domain_of("rawler::decoders::arw"), "raw");
    assert_eq!(domain_of("apertrust_engine::pipeline"), "apertrust_engine");
}
