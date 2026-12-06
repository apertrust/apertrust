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

fn found(path: &str, source: &'static str) -> Found {
    Found {
        path: PathBuf::from(path),
        source,
    }
}

fn icc(_: &Path) -> io::Result<Vec<u8>> {
    Ok(b"icc".to_vec())
}

#[test]
fn advanced_colour_reads_the_mode_or_the_bits() {
    assert_eq!(
        [0, 1, 2, 3].map(Advanced::of_mode),
        [Advanced::Off, Advanced::Acm, Advanced::Hdr, Advanced::Off]
    );
    // Supported alone is off; enabled is HDR, or ACM where wide colour is enforced.
    assert_eq!(
        [0b0001, 0b0011, 0b0111, 0b0101, 0b1001].map(Advanced::of_bits),
        [
            Advanced::Off,
            Advanced::Hdr,
            Advanced::Acm,
            Advanced::Off,
            Advanced::Off
        ]
    );
}

#[test]
fn where_windows_converts_no_profile_is_looked_up() {
    for (advanced, by) in [(Advanced::Acm, "ACM"), (Advanced::Hdr, "HDR")] {
        let colour = answer(
            "DELL U2723QE",
            advanced,
            || panic!("looked up"),
            |_| panic!("read"),
        );
        assert_eq!(
            colour,
            ScreenColour::SystemConverts {
                by: format!("Windows' advanced colour ({by}) on DELL U2723QE")
            }
        );
    }
}

#[test]
fn a_profile_found_is_read_and_named_by_its_monitor_and_source() {
    let colour = answer(
        "DELL U2723QE",
        Advanced::Off,
        || Ok(Some(found("C:\\color\\p3.icm", "WCS, current user"))),
        icc,
    );
    assert_eq!(
        colour,
        ScreenColour::Profile {
            icc: b"icc".to_vec(),
            output: Some("DELL U2723QE".into()),
            source: "WCS, current user".into()
        }
    );
}

#[test]
fn no_profile_or_one_unread_is_unknown_with_why() {
    let none = answer("DELL U2723QE", Advanced::Off, || Ok(None), icc);
    assert_eq!(
        none,
        ScreenColour::Unknown {
            why: "no profile assigned to DELL U2723QE".into()
        }
    );
    let unread = answer(
        "DELL U2723QE",
        Advanced::Off,
        || Ok(Some(found("C:\\color\\p3.icm", "WCS, system"))),
        |_| Err(io::ErrorKind::NotFound.into()),
    );
    let ScreenColour::Unknown { why } = unread else {
        panic!("{unread:?}");
    };
    assert!(why.starts_with("cannot read C:\\color\\p3.icm"), "{why}");
}

#[test]
fn the_first_lookup_that_finds_one_wins_and_a_failure_shows_only_where_none_does() {
    let failed = || NoProfile::Unassigned("x".into());
    // WCS's first, the device context's after.
    let both = first_found([
        ("WCS, system", Ok(Some(PathBuf::from("a.icm")))),
        ("GetICMProfileW", Ok(Some(PathBuf::from("b.icm")))),
    ]);
    assert_eq!(both.unwrap(), Some(found("a.icm", "WCS, system")));
    let fallback = first_found([
        ("WCS, system", Ok(None)),
        ("GetICMProfileW", Ok(Some(PathBuf::from("b.icm")))),
    ]);
    assert_eq!(fallback.unwrap(), Some(found("b.icm", "GetICMProfileW")));
    let past_a_failure = first_found([
        ("WCS", Err(failed())),
        ("GetICMProfileW", Ok(Some(PathBuf::from("b.icm")))),
    ]);
    assert_eq!(
        past_a_failure.unwrap(),
        Some(found("b.icm", "GetICMProfileW"))
    );
    assert!(matches!(
        first_found([("WCS", Ok(None)), ("GetICMProfileW", Ok(None))]),
        Ok(None)
    ));
    assert!(matches!(
        first_found([("WCS", Err(failed())), ("GetICMProfileW", Ok(None))]),
        Err(NoProfile::Unassigned(_))
    ));
}

#[test]
fn windows_own_srgb_profile_is_recognised() {
    let default =
        Path::new(r"C:\WINDOWS\system32\spool\drivers\color\sRGB Color Space Profile.icm");
    assert!(windows_default(default));
    assert!(windows_default(Path::new("SRGB COLOR SPACE PROFILE.ICM")));
    assert!(!windows_default(Path::new(r"C:\color\Display P3.icc")));
    assert!(!windows_default(Path::new(
        r"C:\color\sRGB IEC61966-2.1.icc"
    )));
}

/// While the PC is locked, or a UAC prompt is up, Windows refuses the display
/// configuration: the read stops with that, and the last answer stands; any other failure
/// is an answer of its own.
#[test]
fn a_refused_display_configuration_keeps_the_last_answer() {
    assert!(refused("QueryDisplayConfig", 0).is_ok());
    assert!(refused("QueryDisplayConfig", 87).is_ok());
    let locked = refused("QueryDisplayConfig", ERROR_ACCESS_DENIED as i32).unwrap_err();
    assert!(away(&locked));
    assert!(!away(&NoProfile::code("QueryDisplayConfig", 87)));
    assert!(!away(&NoProfile::NoMonitor));
    assert!(!away(&NoProfile::Unassigned("LG ULTRAFINE".into())));
    // Refused as the watch starts, it still answers, unknown with why; after that, nothing.
    let first = on_refusal(false, &locked);
    assert!(
        matches!(&first, Some(ScreenColour::Unknown { why }) if why.contains("QueryDisplayConfig")),
        "{first:?}"
    );
    assert_eq!(on_refusal(true, &locked), None);
}

/// The desktop's window, as winit's windows hand theirs over.
struct Desktop(HWND);

impl HasWindowHandle for Desktop {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let hwnd = std::num::NonZeroIsize::new(self.0 as isize).expect("a window");
        let raw = RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(hwnd));
        // SAFETY: the desktop's window lives as long as the session.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for Desktop {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
}

/// A watch answers as it starts, and its drop stops and joins its thread; a second
/// finds the hidden window's class registered by the first.
#[test]
fn a_watch_answers_as_it_starts_and_stops_as_it_drops() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
    // SAFETY: a plain call.
    let desktop = Desktop(unsafe { GetDesktopWindow() });
    for _ in 0..2 {
        let watch = crate::ScreenWatch::start(&desktop, || {});
        let colour = watch.take().expect("an answer as it starts");
        // Neither a part that failed nor none at all, which says the colour is not read.
        assert!(
            !matches!(
                &colour,
                ScreenColour::Unknown { why } if why.contains("failed") || why.contains("is not read on")
            ),
            "{colour:?}"
        );
        let dropped = std::time::Instant::now();
        drop(watch);
        assert!(dropped.elapsed() < std::time::Duration::from_secs(1));
    }
}

/// This machine's monitor under the desktop, printed: `cargo test -p apertrust-display
/// -- --ignored --nocapture this_machine`.
#[test]
#[ignore = "reads this machine's display settings"]
fn this_machine_s_monitor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow;
    // SAFETY: a plain call.
    let desktop = unsafe { GetDesktopWindow() };
    let monitor = monitor_of(desktop).expect("a monitor");
    println!("monitor: {} ({})", monitor.name, text(&monitor.device));
    println!(
        "advanced colour: {:?}",
        monitor.target.map(advanced_colour).transpose()
    );
    let key = monitor_key(&monitor.device);
    println!("key: {:?}", key.as_deref().map(text));
    if let Some(key) = &key {
        println!("per user: {:?}", per_user(key));
        for scope in [
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE,
        ] {
            println!("WCS scope {scope}: {:?}", wcs_default(key, scope));
        }
    }
    println!("GetICMProfileW: {:?}", icm_profile(&monitor.device));
    let (_, colour) = read(desktop).expect("the display configuration, this desktop's");
    match colour {
        ScreenColour::Profile {
            icc,
            output,
            source,
        } => {
            println!(
                "answer: profile of {} bytes, {output:?}, {source}",
                icc.len()
            );
        }
        other => println!("answer: {other:?}"),
    }
    let reads = 200;
    let started = std::time::Instant::now();
    for _ in 0..reads {
        let _ = std::hint::black_box(read(desktop));
    }
    println!("a read: {:?}", started.elapsed() / reads);
}
