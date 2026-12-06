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

//! The colour of the monitor a Windows window is on, for `display.profile = system`
//! (decision 26; `docs/gui.md`, Display colour): Windows' part of [`crate::ScreenWatch`].
//!
//! [`watch`] finds the monitor the window is mostly on (`MonitorFromWindow`), and its
//! target in the display configuration, which names it and says whether Windows' advanced
//! colour is active there: Automatic colour management (ACM), a wide colour mode or HDR,
//! `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2` where Windows has it, else
//! `…_ADVANCED_COLOR_INFO`. Active, Windows converts an sRGB window's colours itself, so the
//! app converts nothing. Otherwise the monitor's default ICC profile: WCS's, in the scope
//! Colour Management says the monitor uses (the current user's, or the system's), else the
//! one `GetICMProfileW` gives the monitor's device context, read from the colour folder.
//! With none assigned the screen is unknown, sRGB.
//!
//! It reads on a thread of its own, and reads again as the window moves to another monitor
//! (`EVENT_OBJECT_LOCATIONCHANGE` from a `WINEVENT_OUTOFCONTEXT` hook on the app's
//! process, delivered to the thread's message loop) and as the displays or the system's
//! settings change (`WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE` to a hidden top-level window of
//! the thread's own, since a message-only window gets no broadcasts). A profile assigned
//! or removed in Colour Management sends neither, so the monitor is also read once a second
//! ([`READ_EVERY`]), about 0.9 ms on the thread; an unchanged answer wakes nothing.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::thread::JoinHandle;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig,
};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_CLASS_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND,
    ERROR_SUCCESS, HWND, LPARAM, LRESULT, LUID, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW, GetMonitorInfoW, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::ColorSystem::{
    CPST_NONE, CPT_ICC, GetColorDirectoryW, GetICMProfileW, WCS_PROFILE_MANAGEMENT_SCOPE,
    WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER, WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE,
    WcsGetDefaultColorProfile, WcsGetUsePerUserProfiles,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EVENT_OBJECT_LOCATIONCHANGE, GetMessageW, MSG, OBJID_WINDOW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetTimer, WINEVENT_OUTOFCONTEXT, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
};

use crate::screen_colour::{Report, ScreenColour};

/// `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2`, Windows 11 24H2's, which
/// `windows-sys` does not have yet.
const ADVANCED_COLOR_INFO_2: DISPLAYCONFIG_DEVICE_INFO_TYPE = 15;

/// `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`, as `wingdi.h` lays it out.
#[repr(C)]
#[derive(Default)]
struct AdvancedColorInfo2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    /// Its bit fields: supported, active, a reserved bit, limited by policy, HDR supported,
    /// HDR enabled by the user, wide colour supported, wide colour enabled by the user.
    value: u32,
    color_encoding: i32,
    bits_per_color_channel: u32,
    /// `DISPLAYCONFIG_ADVANCED_COLOR_MODE`: SDR 0, wide colour (WCG) 1, HDR 2.
    active_color_mode: i32,
}

/// `CLASS_MONITOR` of `icm.h`, the four characters `mntr`.
const CLASS_MONITOR: u32 = u32::from_be_bytes(*b"mntr");

/// How often the monitor is read again, in milliseconds: a profile assigned or removed in
/// Colour Management sends no message.
const READ_EVERY: u32 = 1000;

/// The hidden window's class, registered once a process.
const CLASS: &str = "Apertrust screen colour";

/// What Windows does with an sRGB window's colours on a monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Advanced {
    /// Nothing: the app converts to the monitor's profile.
    Off,
    /// Automatic colour management, or a wide colour mode: Windows converts.
    Acm,
    /// HDR: Windows converts.
    Hdr,
}

impl Advanced {
    /// From `…_ADVANCED_COLOR_INFO_2`'s active colour mode.
    fn of_mode(mode: i32) -> Advanced {
        match mode {
            1 => Advanced::Acm,
            2 => Advanced::Hdr,
            _ => Advanced::Off,
        }
    }

    /// From `…_ADVANCED_COLOR_INFO`'s bit fields, before Windows 11 24H2: advanced colour
    /// enabled (bit 1) is HDR, or ACM where wide colour is enforced (bit 2).
    fn of_bits(value: u32) -> Advanced {
        match (value & 0b10 != 0, value & 0b100 != 0) {
            (false, _) => Advanced::Off,
            (true, true) => Advanced::Acm,
            (true, false) => Advanced::Hdr,
        }
    }
}

/// Why a monitor has no profile read, sRGB then.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NoProfile {
    #[error("no monitor for the window")]
    NoMonitor,
    #[error("no profile assigned to {0}")]
    Unassigned(String),
    #[error("{call}: {error}")]
    Call {
        call: &'static str,
        error: io::Error,
    },
    #[error("cannot read {}: {error}", path.display())]
    Read { path: PathBuf, error: io::Error },
    #[error("the watch's thread: {0}")]
    Thread(#[from] io::Error),
}

impl NoProfile {
    /// The error `call` left, from `GetLastError`.
    fn last(call: &'static str) -> NoProfile {
        NoProfile::Call {
            call,
            error: io::Error::last_os_error(),
        }
    }

    /// The error code `call` returned.
    fn code(call: &'static str, code: u32) -> NoProfile {
        NoProfile::Call {
            call,
            error: io::Error::from_raw_os_error(code as i32),
        }
    }
}

/// A profile found for a monitor: its file, and which lookup gave it, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    path: PathBuf,
    source: &'static str,
}

/// The answer for a monitor named `monitor`: the system converts where advanced colour is
/// active, and the profile `found` gives is never looked up; else that profile, read with
/// `read`, or unknown with why.
fn answer(
    monitor: &str,
    advanced: Advanced,
    found: impl FnOnce() -> Result<Option<Found>, NoProfile>,
    read: impl FnOnce(&Path) -> io::Result<Vec<u8>>,
) -> ScreenColour {
    let by = match advanced {
        Advanced::Acm => "ACM",
        Advanced::Hdr => "HDR",
        Advanced::Off => {
            let why = match found() {
                Ok(Some(found)) => match read(&found.path) {
                    Ok(icc) => {
                        return ScreenColour::Profile {
                            icc,
                            output: Some(monitor.to_owned()),
                            source: found.source.to_owned(),
                        };
                    }
                    Err(error) => NoProfile::Read {
                        path: found.path,
                        error,
                    },
                },
                Ok(None) => NoProfile::Unassigned(monitor.to_owned()),
                Err(why) => why,
            };
            return ScreenColour::Unknown {
                why: why.to_string(),
            };
        }
    };
    ScreenColour::SystemConverts {
        by: format!("Windows' advanced colour ({by}) on {monitor}"),
    }
}

/// The first profile `lookups` find, in order, each `(source, lookup)` run only while none
/// before it found one; none where none does, or the first error where one failed and none
/// found one.
fn first_found(
    lookups: impl IntoIterator<Item = (&'static str, Result<Option<PathBuf>, NoProfile>)>,
) -> Result<Option<Found>, NoProfile> {
    let mut failed = None;
    for (source, lookup) in lookups {
        match lookup {
            Ok(Some(path)) => return Ok(Some(Found { path, source })),
            Ok(None) => {}
            Err(why) => {
                failed.get_or_insert(why);
            }
        }
    }
    failed.map_or(Ok(None), Err)
}

/// The monitor a window is on, as read.
struct Monitor {
    handle: HMONITOR,
    /// Its GDI device, `\\.\DISPLAY1` and the like.
    device: Vec<u16>,
    /// Its name for the log: the monitor's friendly name where the display configuration
    /// gives one, else the GDI device's.
    name: String,
    /// Its target in the display configuration, where found.
    target: Option<(LUID, u32)>,
}

/// The window's monitor, and its colour; the error where Windows refuses the display
/// configuration ([`away`]), which says nothing of the monitor ([`on_refusal`]).
fn read(window: HWND) -> Result<(Option<HMONITOR>, ScreenColour), NoProfile> {
    let read = monitor_of(window).and_then(|monitor| {
        let advanced = monitor.target.map_or(Ok(Advanced::Off), advanced_colour)?;
        Ok((monitor, advanced))
    });
    match read {
        Ok((monitor, advanced)) => {
            let colour = answer(
                &monitor.name,
                advanced,
                || profile(&monitor),
                |path| std::fs::read(path),
            );
            Ok((Some(monitor.handle), colour))
        }
        Err(why) if away(&why) => Err(why),
        Err(why) => Ok((
            None,
            ScreenColour::Unknown {
                why: why.to_string(),
            },
        )),
    }
}

/// What a read Windows refused (`why`, [`away`]) answers: nothing where an answer was
/// given before (`answered`), so it stands while the PC is locked; else unknown, with why,
/// so the watch still answers as it starts, under a UAC prompt say.
fn on_refusal(answered: bool, why: &NoProfile) -> Option<ScreenColour> {
    (!answered).then(|| ScreenColour::Unknown {
        why: why.to_string(),
    })
}

/// The monitor `window` is mostly on, its device, name and target.
fn monitor_of(window: HWND) -> Result<Monitor, NoProfile> {
    // SAFETY: a plain call; a window that has gone gives the nearest monitor, or none.
    let handle = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    if handle.is_null() {
        return Err(NoProfile::NoMonitor);
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `info` is a `MONITORINFOEXW` of this function's, its size set, which the call
    // fills.
    if unsafe { GetMonitorInfoW(handle, (&raw mut info).cast()) } == 0 {
        return Err(NoProfile::last("GetMonitorInfoW"));
    }
    let device = terminated(&info.szDevice);
    let target = target_of(&device)?;
    let name = target
        .and_then(friendly_name)
        .unwrap_or_else(|| text(&device));
    Ok(Monitor {
        handle,
        device,
        name,
        target,
    })
}

/// The display configuration's target showing the GDI device `device`, where an active
/// path has it as its source.
fn target_of(device: &[u16]) -> Result<Option<(LUID, u32)>, NoProfile> {
    let (mut paths, mut modes) = (0, 0);
    // SAFETY: the counts are this function's, which the call fills.
    let code =
        unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) };
    if code != ERROR_SUCCESS {
        return Err(NoProfile::code("GetDisplayConfigBufferSizes", code));
    }
    let mut path_info = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
    let mut mode_info = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
    // SAFETY: each array is as long as its count says, which the call may lower.
    let code = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path_info.as_mut_ptr(),
            &mut modes,
            mode_info.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(NoProfile::code("QueryDisplayConfig", code));
    }
    path_info.truncate(paths as usize);
    for path in &path_info {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(),
                path.sourceInfo.adapterId,
                path.sourceInfo.id,
            ),
            ..Default::default()
        };
        // SAFETY: the packet is a `DISPLAYCONFIG_SOURCE_DEVICE_NAME` its header sizes.
        let code = unsafe { DisplayConfigGetDeviceInfo(&mut source.header) };
        refused("DisplayConfigGetDeviceInfo", code)?;
        if code == 0 && terminated(&source.viewGdiDeviceName) == device {
            return Ok(Some((path.targetInfo.adapterId, path.targetInfo.id)));
        }
    }
    Ok(None)
}

/// An error where `code`, a display configuration call's, is Windows refusing it to a
/// process not on the current desktop, as while the PC is locked or a UAC prompt is up
/// ([`away`]): the read stops there, so the last answer stands.
fn refused(call: &'static str, code: i32) -> Result<(), NoProfile> {
    if code == ERROR_ACCESS_DENIED as i32 {
        return Err(NoProfile::code(call, ERROR_ACCESS_DENIED));
    }
    Ok(())
}

/// Whether `why` is Windows refusing the display configuration to a process not on the
/// current desktop ([`refused`]), which says nothing of the monitor.
fn away(why: &NoProfile) -> bool {
    matches!(why, NoProfile::Call { error, .. } if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32))
}

/// The monitor's friendly name, from its EDID, where the target has one: an internal
/// panel's is often empty.
fn friendly_name((adapter, id): (LUID, u32)) -> Option<String> {
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: header(
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(),
            adapter,
            id,
        ),
        ..Default::default()
    };
    // SAFETY: the packet is a `DISPLAYCONFIG_TARGET_DEVICE_NAME` its header sizes.
    let code = unsafe { DisplayConfigGetDeviceInfo(&mut target.header) };
    let name = text(&target.monitorFriendlyDeviceName);
    (code == 0 && !name.is_empty()).then_some(name)
}

/// Whether advanced colour is active on the target: `…_INFO_2` where Windows has it, else
/// `…_INFO`; off where neither answers, and an error where Windows refuses them ([`refused`]).
fn advanced_colour((adapter, id): (LUID, u32)) -> Result<Advanced, NoProfile> {
    let mut info = AdvancedColorInfo2 {
        header: header(
            ADVANCED_COLOR_INFO_2,
            size_of::<AdvancedColorInfo2>(),
            adapter,
            id,
        ),
        ..Default::default()
    };
    // SAFETY: the packet is an `AdvancedColorInfo2`, laid out as `wingdi.h`'s, its header
    // sizing it; an older Windows refuses the type.
    let code = unsafe { DisplayConfigGetDeviceInfo(&mut info.header) };
    refused("DisplayConfigGetDeviceInfo", code)?;
    if code == 0 {
        return Ok(Advanced::of_mode(info.active_color_mode));
    }
    let mut info = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: header(
            DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(),
            adapter,
            id,
        ),
        ..Default::default()
    };
    // SAFETY: the packet is a `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO` its header sizes.
    let code = unsafe { DisplayConfigGetDeviceInfo(&mut info.header) };
    refused("DisplayConfigGetDeviceInfo", code)?;
    if code != 0 {
        return Ok(Advanced::Off);
    }
    // SAFETY: the union is the bit fields' 32 bits, either way read.
    Ok(Advanced::of_bits(unsafe { info.Anonymous.value }))
}

fn header(
    kind: DISPLAYCONFIG_DEVICE_INFO_TYPE,
    size: usize,
    adapter: LUID,
    id: u32,
) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size as u32,
        adapterId: adapter,
        id,
    }
}

/// The monitor's default profile: WCS's in the scope the monitor uses, then the one its
/// device context gives.
fn profile(monitor: &Monitor) -> Result<Option<Found>, NoProfile> {
    let key = monitor_key(&monitor.device);
    let lookups = [
        |key: &Option<Vec<u16>>, _: &Monitor| -> (&'static str, _) {
            let Some(key) = key else {
                return ("WCS", Ok(None));
            };
            match per_user(key) {
                Ok(true) => (
                    "WCS, current user",
                    wcs_default(key, WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER),
                ),
                Ok(false) => (
                    "WCS, system",
                    wcs_default(key, WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE),
                ),
                Err(why) => ("WCS", Err(why)),
            }
        },
        |_: &Option<Vec<u16>>, monitor: &Monitor| ("GetICMProfileW", icm_profile(&monitor.device)),
    ];
    first_found(lookups.iter().map(|lookup| lookup(&key, monitor)))
}

/// The registry key of the monitor on the GDI device `device`, the name WCS knows it by:
/// the first monitor `EnumDisplayDevicesW` lists on that adapter.
fn monitor_key(device: &[u16]) -> Option<Vec<u16>> {
    let device: Vec<u16> = device.iter().copied().chain([0]).collect();
    let mut found = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: `device` is terminated, and `found` a `DISPLAY_DEVICEW` of this function's,
    // its size set, which the call fills.
    let listed = unsafe { EnumDisplayDevicesW(device.as_ptr(), 0, &mut found, 0) };
    let key = terminated(&found.DeviceKey);
    (listed != 0 && !key.is_empty()).then(|| key.into_iter().chain([0]).collect())
}

/// Whether the monitor whose registry key is `key` (terminated) uses the current user's
/// profiles, Colour Management's "Use my settings for this device".
fn per_user(key: &[u16]) -> Result<bool, NoProfile> {
    let mut used = 0;
    // SAFETY: `key` is terminated, and `used` this function's, which the call fills.
    if unsafe { WcsGetUsePerUserProfiles(key.as_ptr(), CLASS_MONITOR, &mut used) } == 0 {
        return Err(NoProfile::last("WcsGetUsePerUserProfiles"));
    }
    Ok(used != 0)
}

/// WCS's default ICC profile for the monitor whose registry key is `key` (terminated) in
/// `scope`, in the colour folder: none where none is assigned.
fn wcs_default(
    key: &[u16],
    scope: WCS_PROFILE_MANAGEMENT_SCOPE,
) -> Result<Option<PathBuf>, NoProfile> {
    let mut name = [0_u16; 260];
    // SAFETY: `key` is terminated, and `name` a buffer of this function's of the size in
    // bytes given, which the call fills.
    let got = unsafe {
        WcsGetDefaultColorProfile(
            scope,
            key.as_ptr(),
            CPT_ICC,
            CPST_NONE,
            0,
            size_of_val(&name) as u32,
            name.as_mut_ptr(),
        )
    };
    if got == 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_FILE_NOT_FOUND | ERROR_NOT_FOUND) => Ok(None),
            _ => Err(NoProfile::Call {
                call: "WcsGetDefaultColorProfile",
                error,
            }),
        };
    }
    let name = path(&name);
    if name.as_os_str().is_empty() {
        return Ok(None);
    }
    Ok(Some(colour_folder()?.join(name)))
}

/// The profile `GetICMProfileW` gives the device context of the GDI device `device`, a
/// whole path.
fn icm_profile(device: &[u16]) -> Result<Option<PathBuf>, NoProfile> {
    let device: Vec<u16> = device.iter().copied().chain([0]).collect();
    // SAFETY: `device` is terminated; the other arguments may be null for a display.
    let context = unsafe {
        CreateDCW(
            device.as_ptr(),
            device.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if context.is_null() {
        return Err(NoProfile::last("CreateDCW"));
    }
    let mut name = [0_u16; 260];
    let mut size = name.len() as u32;
    // SAFETY: the context is the one just made, and `name` a buffer of this function's of
    // `size` characters, which the call fills.
    let got = unsafe { GetICMProfileW(context, &mut size, name.as_mut_ptr()) };
    let error = io::Error::last_os_error();
    // SAFETY: the context made above, deleted once.
    unsafe { DeleteDC(context) };
    if got == 0 {
        return match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_FILE_NOT_FOUND | ERROR_NOT_FOUND) => Ok(None),
            _ => Err(NoProfile::Call {
                call: "GetICMProfileW",
                error,
            }),
        };
    }
    let name = path(&name);
    Ok((!name.as_os_str().is_empty() && !windows_default(&name)).then_some(name))
}

/// Whether `profile` is the one `GetICMProfileW` gives a monitor with none assigned,
/// Windows' own sRGB profile: none, then, so the app converts nothing, as for sRGB. One
/// assigned on purpose is sRGB too.
fn windows_default(profile: &Path) -> bool {
    profile
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("sRGB Color Space Profile.icm"))
}

/// The system's colour folder, `…\spool\drivers\color`.
fn colour_folder() -> Result<PathBuf, NoProfile> {
    let mut folder = [0_u16; 260];
    let mut size = size_of_val(&folder) as u32;
    // SAFETY: `folder` a buffer of this function's of `size` bytes, which the call fills.
    if unsafe { GetColorDirectoryW(std::ptr::null(), folder.as_mut_ptr(), &mut size) } == 0 {
        return Err(NoProfile::last("GetColorDirectoryW"));
    }
    Ok(path(&folder))
}

/// A UTF-16 buffer up to its first NUL.
fn terminated(buffer: &[u16]) -> Vec<u16> {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    buffer[..end].to_vec()
}

fn text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&terminated(buffer))
}

fn path(buffer: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(&terminated(buffer)))
}

/// [`crate::ScreenWatch::start`] on Windows: a thread of its own reports to `report` the
/// colour of the monitor `window` is on, and again at each change, until the [`Watch`] is
/// dropped. None where `window` is not a Win32 window.
pub(crate) fn watch(
    window: &impl HasWindowHandle,
    report: &Report,
) -> Result<Option<Watch>, NoProfile> {
    let Ok(handle) = window.window_handle() else {
        return Ok(None);
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Ok(None);
    };
    let window = handle.hwnd.get();
    let report = report.clone();
    let (ready, started) = mpsc::sync_channel(1);
    let thread = std::thread::Builder::new()
        .name("screen colour".to_owned())
        .spawn(move || follow(window, &ready, Box::new(move |colour| report.send(colour))))?;
    match started.recv() {
        Ok(Ok(hidden)) => Ok(Some(Watch {
            hidden,
            thread: Some(thread),
        })),
        Ok(Err(why)) => {
            let _ = thread.join();
            Err(why)
        }
        Err(_) => {
            let _ = thread.join();
            Err(NoProfile::Thread(io::Error::other("ended as it started")))
        }
    }
}

/// The thread that follows the monitor's colour, and its hidden window, a message to which
/// stops it.
pub(crate) struct Watch {
    /// The hidden window's handle, as a number, since a handle is not `Send`.
    hidden: isize,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Watch {
    /// Stops the thread and waits for it: `WM_CLOSE` to its hidden window destroys it, which
    /// ends its message loop. A read under way ends first. It needs nothing of winit's, so it
    /// may be dropped anywhere.
    fn drop(&mut self) {
        // SAFETY: a plain call; a window that has gone refuses it.
        unsafe { PostMessageW(self.hidden as HWND, WM_CLOSE, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the watch's thread keeps between its messages, which its window procedure and its
/// event hook, called with no data of their own, reach.
struct Following {
    window: HWND,
    /// The monitor last read, none where none was found.
    monitor: Option<HMONITOR>,
    /// Whether an answer was sent ([`on_refusal`]).
    answered: bool,
    send: Box<dyn Fn(ScreenColour)>,
}

impl Following {
    fn read(&mut self) {
        let colour = match read(self.window) {
            Ok((monitor, colour)) => {
                self.monitor = monitor;
                Some(colour)
            }
            Err(why) => on_refusal(self.answered, &why),
        };
        if let Some(colour) = colour {
            self.answered = true;
            (self.send)(colour);
        }
    }
}

thread_local! {
    static FOLLOWING: RefCell<Option<Following>> = const { RefCell::new(None) };
}

/// Runs `then` on the thread's [`Following`], unless a read under way has it already.
fn following(then: impl FnOnce(&mut Following)) {
    FOLLOWING.with(|following| {
        if let Ok(mut following) = following.try_borrow_mut()
            && let Some(following) = following.as_mut()
        {
            then(following);
        }
    });
}

/// The watch's thread: its hidden window and event hook, the first read, which `ready`
/// learns of with the window's handle, then its message loop until the window is closed.
fn follow(
    window: isize,
    ready: &SyncSender<Result<isize, NoProfile>>,
    send: Box<dyn Fn(ScreenColour)>,
) {
    let hidden = match hidden_window() {
        Ok(hidden) => hidden,
        Err(why) => {
            let _ = ready.send(Err(why));
            return;
        }
    };
    // SAFETY: an out-of-context hook, whose callback runs on this thread's message loop,
    // for this process's windows; unhooked below, on this thread.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            std::ptr::null_mut(),
            Some(moved),
            GetCurrentProcessId(),
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_null() {
        let _ = ready.send(Err(NoProfile::last("SetWinEventHook")));
        // SAFETY: the window this thread made.
        unsafe { DestroyWindow(hidden) };
        return;
    }
    FOLLOWING.with(|following| {
        *following.borrow_mut() = Some(Following {
            window: window as HWND,
            monitor: None,
            answered: false,
            send,
        });
    });
    following(Following::read);
    let _ = ready.send(Ok(hidden as isize));
    let mut message = MSG::default();
    // SAFETY: this thread's own queue, read into a `MSG` of this function's.
    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
        // SAFETY: a message the call above has just read.
        unsafe { DispatchMessageW(&message) };
    }
    // SAFETY: the hook set above, on this thread.
    unsafe { UnhookWinEvent(hook) };
    FOLLOWING.with(|following| following.borrow_mut().take());
}

/// A top-level window of the thread's own, never shown, for the system's broadcasts.
fn hidden_window() -> Result<HWND, NoProfile> {
    let class: Vec<u16> = CLASS.encode_utf16().chain([0]).collect();
    // SAFETY: a plain call, for the module of the process's executable.
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let window_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(hidden_procedure),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    // SAFETY: the class is described in full, its name terminated; a second watch finds it
    // registered by the first.
    if unsafe { RegisterClassExW(&window_class) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32) {
            return Err(NoProfile::Call {
                call: "RegisterClassExW",
                error,
            });
        }
    }
    // SAFETY: the class registered above, its name terminated; no parent, so top-level, and
    // never shown.
    let hidden = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if hidden.is_null() {
        return Err(NoProfile::last("CreateWindowExW"));
    }
    // SAFETY: the window just made, on this thread, whose loop the timer's messages reach;
    // it ends with the window.
    if unsafe { SetTimer(hidden, 1, READ_EVERY, None) } == 0 {
        let why = NoProfile::last("SetTimer");
        // SAFETY: the window this thread made.
        unsafe { DestroyWindow(hidden) };
        return Err(why);
    }
    Ok(hidden)
}

/// The hidden window's procedure: the displays or the system's settings changed, or a
/// second passed, the monitor is read again; closed, the thread's loop ends.
unsafe extern "system" fn hidden_procedure(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match message {
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            let why = if message == WM_DISPLAYCHANGE {
                "WM_DISPLAYCHANGE"
            } else {
                "WM_SETTINGCHANGE"
            };
            tracing::debug!(target: "gpu", "screen colour: {why}, read again");
            following(Following::read);
            0
        }
        WM_TIMER => {
            following(Following::read);
            0
        }
        WM_DESTROY => {
            // SAFETY: a plain call, on the thread whose loop it ends.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: the arguments as the system passed them.
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

/// The event hook's callback: the window moved or was resized, its monitor read again only
/// where it is another.
unsafe extern "system" fn moved(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
        return;
    }
    following(|following| {
        if window != following.window {
            return;
        }
        // SAFETY: a plain call.
        let now = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        if following.monitor != Some(now) {
            following.read();
        }
    });
}

#[cfg(test)]
mod tests;
