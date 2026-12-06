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

//! The ICC profile of the screen an X11 window is on, for `display.profile = system`
//! (decision 26; `docs/gui.md`, Display colour).
//!
//! [`display_profile`] reads it as the ICC Profiles in X specification sets it: the
//! `_ICC_PROFILE` property of the root window for screen 0, `_ICC_PROFILE_n` for screen
//! *n*, CARDINAL of format 8, which colord, GNOME, KDE, `dispwin -I` and DisplayCAL set.
//! The screen is the RandR monitor the window's centre lies on, numbered in `GetMonitors`'s
//! order ([`monitor_of`]). Where the atom is not set, colord's default profile for the
//! output, over D-Bus, takes its place. Under XWayland there is none: its root carries no
//! profile of the screen's, and the app runs natively on Wayland there.
//!
//! [`Watcher`] follows a changed profile: `PropertyNotify` on the root window for the
//! `_ICC_PROFILE*` atoms, read on a thread of its own, which only calls back.
//!
//! Each reaches the X server over a connection of its own, x11rb's, to the display winit
//! opened, never winit's own.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use x11rb::connection::Connection;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError};
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _, CreateWindowAux,
    EventMask, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

/// The atom of screen 0's profile; screen *n*'s adds `_n`.
const PROFILE_ATOM: &str = "_ICC_PROFILE";

/// colord's bus name, and its manager's interface.
const COLORD: &str = "org.freedesktop.ColorManager";

/// How long each of colord's calls is waited for: a colord that hangs leaves the screen
/// unknown, rather than holding whoever waits for the read.
const COLORD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// A screen's ICC profile, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Profile {
    /// The profile's bytes, as the ICC file holds them.
    pub(crate) icc: Vec<u8>,
    /// The RandR output the window is on, as `xrandr` names it.
    pub(crate) output: String,
    /// Where the profile was read.
    pub(crate) source: Source,
}

/// Where a screen's profile was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The root window's `_ICC_PROFILE` or `_ICC_PROFILE_n`.
    Atom,
    /// colord's default profile for the output.
    Colord,
}

/// The RandR monitor a window is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Monitor {
    /// Its place in `GetMonitors`'s order, the screen number of its profile's atom.
    pub(crate) index: usize,
    /// Its first output's name, as `xrandr` and colord's `XRANDR_name` give it, which a
    /// monitor made with `xrandr --setmonitor` or a tiled one need not share; the
    /// monitor's own name where it lists no output.
    pub(crate) output: String,
}

/// Why a window's screen has no profile read, sRGB then.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NoProfile {
    #[error("not an X11 window")]
    NotX11,
    #[error("XWayland, whose root carries no profile of the screen's")]
    XWayland,
    #[error("no RandR monitor")]
    NoMonitor,
    #[error("none for {output}: no {atom}, colord: {colord}")]
    Unset {
        output: String,
        atom: String,
        colord: Box<Colord>,
    },
    #[error("X11 connection: {0}")]
    Connect(#[from] ConnectError),
    #[error("X11: {0}")]
    Connection(#[from] ConnectionError),
    #[error("X11: {0}")]
    Reply(#[from] ReplyError),
    #[error("X11: {0}")]
    ReplyOrId(#[from] ReplyOrIdError),
    #[error("the watcher's thread: {0}")]
    Thread(#[from] std::io::Error),
}

/// Why colord gave no profile for an output.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Colord {
    #[error("{0}")]
    Bus(#[from] zbus::Error),
    #[error("{0}")]
    Value(#[from] zbus::zvariant::Error),
    #[error("the device's colour management is off")]
    Disabled,
    #[error("no profile for the device")]
    NoProfile,
    #[error("cannot read {}: {error}", path.display())]
    Read {
        path: PathBuf,
        error: std::io::Error,
    },
}

/// The ICC profile of the screen `window`'s centre lies on: the root window's atom for it,
/// else colord's for its output. It waits for the X server and D-Bus, so call it off the
/// UI thread.
pub(crate) fn display_profile(
    window: &(impl HasWindowHandle + HasDisplayHandle),
) -> Result<Profile, NoProfile> {
    let id = window_id(window)?;
    let (connection, root) = connect(window)?;
    if is_xwayland(&connection)? {
        return Err(NoProfile::XWayland);
    }
    let monitor = monitor_on(&connection, root, id)?;
    if let Some(icc) = atom_profile(&connection, root, monitor.index)? {
        return Ok(Profile {
            icc,
            output: monitor.output,
            source: Source::Atom,
        });
    }
    match colord_profile(&monitor.output) {
        Ok(icc) => Ok(Profile {
            icc,
            output: monitor.output,
            source: Source::Colord,
        }),
        Err(colord) => Err(NoProfile::Unset {
            atom: profile_atom(monitor.index),
            output: monitor.output,
            colord: Box::new(colord),
        }),
    }
}

/// The RandR monitor `window`'s centre lies on, for the app to compare as the window moves.
/// It waits for the X server.
pub(crate) fn monitor_of(
    window: &(impl HasWindowHandle + HasDisplayHandle),
) -> Result<Monitor, NoProfile> {
    let id = window_id(window)?;
    let (connection, root) = connect(window)?;
    monitor_on(&connection, root, id)
}

/// The X11 window `window` is.
fn window_id(window: &impl HasWindowHandle) -> Result<Window, NoProfile> {
    let handle = window.window_handle().map_err(|_| NoProfile::NotX11)?;
    match handle.as_raw() {
        RawWindowHandle::Xlib(xlib) => Window::try_from(xlib.window).map_err(|_| NoProfile::NotX11),
        RawWindowHandle::Xcb(xcb) => Ok(xcb.window.get()),
        _ => Err(NoProfile::NotX11),
    }
}

/// A connection of its own to the X display `window` is on, the one `DISPLAY` names as
/// winit's, and its screen's root window.
fn connect(window: &impl HasDisplayHandle) -> Result<(RustConnection, Window), NoProfile> {
    let handle = window.display_handle().map_err(|_| NoProfile::NotX11)?;
    if !matches!(
        handle.as_raw(),
        RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)
    ) {
        return Err(NoProfile::NotX11);
    }
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    Ok((connection, root))
}

/// Whether the X server is XWayland, which says so with an extension of its own.
fn is_xwayland(connection: &RustConnection) -> Result<bool, NoProfile> {
    Ok(connection.query_extension(b"XWAYLAND")?.reply()?.present)
}

/// The RandR monitor the centre of window `id` lies on.
fn monitor_on(connection: &RustConnection, root: Window, id: Window) -> Result<Monitor, NoProfile> {
    let geometry = connection.get_geometry(id)?.reply()?;
    let half = |size: u16| i16::try_from(size / 2).unwrap_or(i16::MAX);
    let centre = connection
        .translate_coordinates(id, root, half(geometry.width), half(geometry.height))?
        .reply()?;
    let monitors = connection.randr_get_monitors(root, true)?.reply()?.monitors;
    let areas: Vec<Area> = monitors
        .iter()
        .map(|monitor| Area {
            x: monitor.x,
            y: monitor.y,
            width: monitor.width,
            height: monitor.height,
            primary: monitor.primary,
        })
        .collect();
    let index = monitor_index(&areas, centre.dst_x, centre.dst_y).ok_or(NoProfile::NoMonitor)?;
    let monitor = &monitors[index];
    let name = match monitor.outputs.first() {
        Some(&output) => {
            let info = connection.randr_get_output_info(output, x11rb::CURRENT_TIME)?;
            info.reply()?.name
        }
        None => connection.get_atom_name(monitor.name)?.reply()?.name,
    };
    Ok(Monitor {
        index,
        output: String::from_utf8_lossy(&name).into_owned(),
    })
}

/// A RandR monitor's place on the root window.
#[derive(Debug, Clone, Copy)]
struct Area {
    x: i16,
    y: i16,
    width: u16,
    height: u16,
    primary: bool,
}

/// The monitor point (`x`, `y`) lies on, else the primary one, else the first: a window's
/// centre off every screen counts as on the one the desktop starts from.
fn monitor_index(areas: &[Area], x: i16, y: i16) -> Option<usize> {
    let on = |area: &Area| {
        let (x, y) = (i32::from(x), i32::from(y));
        let (left, top) = (i32::from(area.x), i32::from(area.y));
        (left..left + i32::from(area.width)).contains(&x)
            && (top..top + i32::from(area.height)).contains(&y)
    };
    areas
        .iter()
        .position(on)
        .or_else(|| areas.iter().position(|area| area.primary))
        .or((!areas.is_empty()).then_some(0))
}

/// The name of screen `index`'s profile atom: `_ICC_PROFILE` for 0, `_ICC_PROFILE_1` for 1.
fn profile_atom(index: usize) -> String {
    if index == 0 {
        PROFILE_ATOM.to_owned()
    } else {
        format!("{PROFILE_ATOM}_{index}")
    }
}

/// The screen a profile atom's name is for, none for another atom's.
fn profile_atom_screen(name: &[u8]) -> Option<usize> {
    let rest = name.strip_prefix(PROFILE_ATOM.as_bytes())?;
    if rest.is_empty() {
        return Some(0);
    }
    let digits = rest.strip_prefix(b"_")?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// Screen `index`'s profile from the root window's atom, none where it is not set.
fn atom_profile(
    connection: &RustConnection,
    root: Window,
    index: usize,
) -> Result<Option<Vec<u8>>, NoProfile> {
    let atom = connection
        .intern_atom(true, profile_atom(index).as_bytes())?
        .reply()?
        .atom;
    if atom == u32::from(AtomEnum::NONE) {
        return Ok(None);
    }
    let property = connection
        .get_property(false, root, atom, AtomEnum::CARDINAL, 0, u32::MAX / 4)?
        .reply()?;
    Ok(profile_of(property.type_, property.format, property.value))
}

/// A profile atom's value as its profile: CARDINAL bytes, as the specification sets it;
/// none for another type or format, or none at all.
fn profile_of(type_: u32, format: u8, value: Vec<u8>) -> Option<Vec<u8>> {
    (type_ == u32::from(AtomEnum::CARDINAL) && format == 8 && !value.is_empty()).then_some(value)
}

/// colord's default profile for the RandR output named `output`, the first of its device's
/// profiles, read from its file; none where the device's colour management is off.
fn colord_profile(output: &str) -> Result<Vec<u8>, Colord> {
    let path = async_io::block_on(async {
        let bus = zbus::connection::Builder::system()?
            .method_timeout(COLORD_TIMEOUT)
            .build()
            .await?;
        let device: OwnedObjectPath = bus
            .call_method(
                Some(COLORD),
                "/org/freedesktop/ColorManager",
                Some(COLORD),
                "FindDeviceByProperty",
                &("XRANDR_name", output),
            )
            .await?
            .body()
            .deserialize()?;
        // A device whose colour management is off, as GNOME's Settings › Colour turns it,
        // still lists its profiles.
        let enabled: bool = property(
            &bus,
            &device,
            "org.freedesktop.ColorManager.Device",
            "Enabled",
        )
        .await?
        .try_into()?;
        if !enabled {
            return Err(Colord::Disabled);
        }
        let profiles: Vec<OwnedObjectPath> = property(
            &bus,
            &device,
            "org.freedesktop.ColorManager.Device",
            "Profiles",
        )
        .await?
        .try_into()?;
        let profile = profiles.into_iter().next().ok_or(Colord::NoProfile)?;
        let path: String = property(
            &bus,
            &profile,
            "org.freedesktop.ColorManager.Profile",
            "Filename",
        )
        .await?
        .try_into()?;
        Ok::<_, Colord>(PathBuf::from(path))
    })?;
    std::fs::read(&path).map_err(|error| Colord::Read { path, error })
}

/// One property of a colord object.
async fn property(
    bus: &zbus::Connection,
    object: &OwnedObjectPath,
    interface: &str,
    name: &str,
) -> Result<OwnedValue, Colord> {
    Ok(bus
        .call_method(
            Some(COLORD),
            object,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, name),
        )
        .await?
        .body()
        .deserialize()?)
}

/// Follows the screens' profiles: a thread of its own calls back each time one of the
/// root window's `_ICC_PROFILE*` atoms changes, until it is dropped.
pub(crate) struct Watcher {
    connection: Arc<RustConnection>,
    /// A window of the watcher's own, which an event sent to wakes the thread to stop.
    wake: Window,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    /// Starts watching the root window of the X display `window` is on, `changed` called
    /// from the watcher's thread at each change of a screen's profile, whichever screen's:
    /// the app reads its window's again. None on XWayland, as [`display_profile`].
    pub(crate) fn start(
        window: &impl HasDisplayHandle,
        changed: impl Fn() + Send + 'static,
    ) -> Result<Watcher, NoProfile> {
        let (connection, root) = connect(window)?;
        if is_xwayland(&connection)? {
            return Err(NoProfile::XWayland);
        }
        Watcher::on(connection, root, changed)
    }

    /// Starts watching `root` over `connection`.
    fn on(
        connection: RustConnection,
        root: Window,
        changed: impl Fn() + Send + 'static,
    ) -> Result<Watcher, NoProfile> {
        connection.change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?;
        let wake = connection.generate_id()?;
        connection.create_window(
            0,
            wake,
            root,
            -1,
            -1,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new(),
        )?;
        connection.flush()?;
        let connection = Arc::new(connection);
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("screen profiles".to_owned())
            .spawn({
                let connection = Arc::clone(&connection);
                let stop = Arc::clone(&stop);
                move || watch(&connection, root, &stop, &changed)
            })?;
        Ok(Watcher {
            connection,
            wake,
            stop,
            thread: Some(thread),
        })
    }
}

/// The watcher's thread: waits for the root window's property changes and calls back for
/// each of a profile's, until it is told to stop or the connection ends.
fn watch(connection: &RustConnection, root: Window, stop: &AtomicBool, changed: &dyn Fn()) {
    // Whether each atom seen names a profile: atoms live as long as the server, and the
    // root's other properties, the active window's among them, change often.
    let mut profiles = HashMap::new();
    while let Ok(event) = connection.wait_for_event() {
        if stop.load(Ordering::Acquire) {
            break;
        }
        let Event::PropertyNotify(notify) = event else {
            continue;
        };
        if notify.window != root {
            continue;
        }
        let profile = match profiles.entry(notify.atom) {
            Entry::Occupied(known) => *known.get(),
            Entry::Vacant(new) => {
                let Ok(name) = connection
                    .get_atom_name(notify.atom)
                    .map_err(ReplyError::from)
                    .and_then(|cookie| cookie.reply())
                else {
                    break;
                };
                *new.insert(profile_atom_screen(&name.name).is_some())
            }
        };
        if profile {
            changed();
        }
    }
}

impl Drop for Watcher {
    /// Stops the thread and waits for it: an event sent to the watcher's own window, with
    /// no mask, so the server hands it to the window's maker, wakes it to see the stop.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let wake = ClientMessageEvent::new(32, self.wake, AtomEnum::NONE, [0_u32; 5]);
        let _ = self
            .connection
            .send_event(false, self.wake, EventMask::NO_EVENT, wake);
        let _ = self.connection.flush();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use x11rb::protocol::xproto::PropMode;
    use x11rb::wrapper::ConnectionExt as _;

    use super::*;

    /// Screen 0's atom has no number, the others theirs, and a name reads back as its screen.
    #[test]
    fn a_screen_s_atom_is_named_by_its_number() {
        assert_eq!(profile_atom(0), "_ICC_PROFILE");
        assert_eq!(profile_atom(1), "_ICC_PROFILE_1");
        assert_eq!(profile_atom(12), "_ICC_PROFILE_12");
        for index in [0, 1, 12] {
            assert_eq!(
                profile_atom_screen(profile_atom(index).as_bytes()),
                Some(index)
            );
        }
    }

    /// The root's other properties, and names that only start like a profile's, are no
    /// profile's atom.
    #[test]
    fn other_atoms_are_no_screen_s() {
        for name in [
            &b"_NET_ACTIVE_WINDOW"[..],
            b"_ICC_PROFILE_",
            b"_ICC_PROFILE_IN_X_VERSION",
            b"_ICC_PROFILE1",
            b"_ICC_PROFILE_1a",
            b"_ICC",
        ] {
            assert_eq!(profile_atom_screen(name), None, "{name:?}");
        }
    }

    /// CARDINAL bytes of format 8 are the profile, as they are; anything else is none.
    #[test]
    fn an_atom_s_bytes_are_the_profile() {
        let cardinal = u32::from(AtomEnum::CARDINAL);
        let icc = b"\0\0\x02\x30lcms\x04\x30\0\0mntrRGB XYZ ".to_vec();
        assert_eq!(profile_of(cardinal, 8, icc.clone()), Some(icc.clone()));
        assert_eq!(profile_of(cardinal, 8, Vec::new()), None);
        assert_eq!(profile_of(cardinal, 32, icc.clone()), None);
        assert_eq!(profile_of(u32::from(AtomEnum::STRING), 8, icc), None);
        // A property of another type is not returned at all: its type, format 0, nothing.
        assert_eq!(profile_of(u32::from(AtomEnum::STRING), 0, Vec::new()), None);
    }

    /// The monitor a point lies on, its right and bottom edges outside it; off every
    /// monitor, the primary, else the first; none without monitors.
    #[test]
    fn a_point_lies_on_its_monitor() {
        let area = |x, width, primary| Area {
            x,
            y: 0,
            width,
            height: 1080,
            primary,
        };
        let monitors = [area(0, 1920, false), area(1920, 2560, true)];
        assert_eq!(monitor_index(&monitors, 960, 540), Some(0));
        assert_eq!(monitor_index(&monitors, 1919, 1079), Some(0));
        assert_eq!(monitor_index(&monitors, 1920, 0), Some(1));
        assert_eq!(monitor_index(&monitors, 4480, 0), Some(1));
        assert_eq!(monitor_index(&monitors, -10, 540), Some(1));
        let no_primary = [area(0, 1920, false), area(1920, 2560, false)];
        assert_eq!(monitor_index(&no_primary, 960, 2000), Some(0));
        assert_eq!(monitor_index(&[], 0, 0), None);
    }

    /// The X display `DISPLAY` names, its root, and its RandR monitors' names in order.
    fn this_display() -> (RustConnection, Window, Vec<String>) {
        let (connection, root) = x11rb::connect(None)
            .map(|(connection, screen)| {
                let root = connection.setup().roots[screen].root;
                (connection, root)
            })
            .expect("an X display in DISPLAY");
        let monitors = connection
            .randr_get_monitors(root, true)
            .unwrap()
            .reply()
            .unwrap()
            .monitors;
        let names = monitors
            .iter()
            .map(|monitor| {
                let name = connection.get_atom_name(monitor.name).unwrap().reply();
                String::from_utf8_lossy(&name.unwrap().name).into_owned()
            })
            .collect();
        (connection, root, names)
    }

    /// colord's profile for this machine's screens, by the names RandR gives them, as an
    /// ICC file: `acsp` at byte 36. Needs an X display and colord knowing a screen.
    #[test]
    #[ignore = "needs an X display and colord with a profile for a screen"]
    fn colord_gives_this_machine_s_screen_its_profile() {
        let (_, _, outputs) = this_display();
        let mut read = 0;
        for output in outputs {
            match colord_profile(&output) {
                Ok(icc) => {
                    println!("{output}: colord's profile, {} bytes", icc.len());
                    assert_eq!(icc.get(36..40), Some(&b"acsp"[..]), "{output}");
                    read += 1;
                }
                Err(why) => println!("{output}: none from colord: {why}"),
            }
        }
        assert!(read > 0, "colord gave no screen a profile");
    }

    /// What this machine's X server holds in each screen's atom, XWayland's included. It
    /// only reports, failing only where the server cannot be asked.
    #[test]
    #[ignore = "needs an X display"]
    fn the_root_s_atoms_on_this_display() {
        let (connection, root, outputs) = this_display();
        println!("XWayland: {}", is_xwayland(&connection).unwrap());
        for (index, output) in outputs.iter().enumerate() {
            match atom_profile(&connection, root, index).unwrap() {
                Some(icc) => println!("{output}: {}, {} bytes", profile_atom(index), icc.len()),
                None => println!("{output}: no {}", profile_atom(index)),
            }
        }
    }

    /// The watcher calls back when a screen's atom is set and again when it is deleted,
    /// not for another property, and stops as it is dropped. It sets and deletes
    /// `_ICC_PROFILE_99`, a screen no machine has, on the display's root.
    #[test]
    #[ignore = "needs an X display, whose root it changes for a moment"]
    fn the_watcher_follows_a_screen_s_atom() {
        let (connection, root, _) = this_display();
        let (sender, changes) = std::sync::mpsc::channel();
        let (watching, screen) = x11rb::connect(None).unwrap();
        let watching_root = watching.setup().roots[screen].root;
        let watcher = Watcher::on(watching, watching_root, move || {
            let _ = sender.send(());
        })
        .unwrap();
        let atom = |name: &str| {
            connection
                .intern_atom(false, name.as_bytes())
                .unwrap()
                .reply()
                .unwrap()
                .atom
        };
        let (profile, other) = (atom("_ICC_PROFILE_99"), atom("_APERTRUST_TEST"));
        let set = |atom| {
            connection
                .change_property8(PropMode::REPLACE, root, atom, AtomEnum::CARDINAL, b"icc")
                .unwrap();
            connection.flush().unwrap();
        };
        let wait = std::time::Duration::from_secs(2);
        set(other);
        set(profile);
        changes
            .recv_timeout(wait)
            .expect("a change for the atom set");
        connection.delete_property(root, other).unwrap();
        connection.delete_property(root, profile).unwrap();
        connection.flush().unwrap();
        changes
            .recv_timeout(wait)
            .expect("a change for the atom deleted");
        assert!(changes.recv_timeout(wait / 4).is_err(), "a change too many");
        drop(watcher);
    }
}
