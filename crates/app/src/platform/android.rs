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

//! Android's part of the app's platform module, the app on an Android tablet (decision 122;
//! experimental): how it starts and runs there, in one window, with the dialogs and alerts
//! drawn inside it. What it decides with nothing of Android's to ask is in `android_logic`,
//! which every platform's tests run.
//!
//! **The entry** is `android_main` ([`start`]), which android-activity's GameActivity glue
//! calls on a thread of its own once the activity is created, in place of `main`. It reads
//! the activity's intent's `args` extra as the command line (`android_logic::command_line`),
//! refusing the flags that name a folder (`android_logic::folder_flag`), checks the device
//! is a tablet with the memory the app needs (`android_logic::check`), showing an alert and
//! ending where it is not, then runs the desktop's `main` on the event loop android-activity
//! gives (`with_android_app`), the command line it read its own (`command_line_given`). Its
//! log lines go to stderr as on the desktop, which android-activity hands to logcat through
//! liblog, tagged `RustStdoutStderr`.
//!
//! **The window** is drawn edge to edge, as Android 15 and later have it, its interface laid
//! out within the system bars and the display cutout ([`insets`], `within_bars`).
//!
//! **The type** follows Android's Font size, the design system's type tokens alone, read as
//! the app starts and again as Android's configuration changes ([`font_size`]; decision 122,
//! step 5). **Touch mode,** step 5's other part, is the interface mode there: the
//! `interface.mode` setting's computed default on Android is Touch, and the desktop's Touch
//! mode is the app's own (`docs/gui.md`, Touch mode).
//!
//! **Typing** reaches egui through GameActivity's text input, which winit 0.30 drops
//! ([`keyboard`], `android_logic::text`), installed on the main window's context as it is
//! made (`install`).
//!
//! **The folders** are the app's own ([`folders`]): the user data folder its files folder,
//! the cache in its no-backup folder (decision 122, step 2). **The machine id** is
//! `ANDROID_ID`'s, hashed with the files folder ([`machine`]).
//!
//! **As the app leaves the screen,** when winit reports `Suspended`, a gesture under way
//! ends as a cancelled touch, completing its change (`android_logic::touch`), its settings
//! and `state.toml` are written, as the desktop writes them on exit, since Android may end a
//! process in the background with none, and the session frees the memory the engine can
//! render again, as it does on a low-memory warning ([`pause`]; decision 122, step 4). The
//! surface comes and goes with the window; the engine stays.
//!
//! **All files access** is read as the app starts and as it comes back, and the start
//! window asks for it; without it nothing opens ([`files`]; decision 122, step 3).
//!
//! **The system's pickers** take the file dialogs' place, their choices mapped to paths
//! ([`picking`], `android_logic::documents`); the log window's save dialog answers as a
//! cancel. **Import's sources** are the volumes Android reports ([`volumes`]).
//!
//! **Another app's open,** `ACTION_VIEW` as the app starts or while it runs, opens as a drop
//! of the file would where its URI maps to a path, and is refused otherwise ([`receiving`],
//! `android_logic::opened`; decision 122, step 6).

mod files;
mod folders;
mod font_size;
mod insets;
mod keyboard;
mod machine;
mod pause;
mod picking;
mod receiving;
mod start;
mod volumes;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use apertrust_base::folders::{Folders, Given};
use apertrust_engine::gpu::SubmitGate;
use apertrust_engine::session::library::Volume;
use apertrust_ui::components::{CaptionStyle, FileManager};
use eframe::egui;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::{ActiveEventLoop, EventLoopBuilder};
use egui_winit::winit::window::{Window, WindowAttributes};

use crate::App;
use crate::dialog_host::{Form, Parent};
use crate::dialogs::{Answer, Pick};
use crate::instance::Token;
use crate::pointers::Sharp;

pub(crate) use super::drawn_menus::NativeMenus;
pub(crate) use super::no_hand_off as channel;
#[cfg(test)]
pub(crate) use super::unix::odd_name;
pub(crate) use super::unix::{owner, window_menu};
pub(crate) use machine::give_machine_id;
use pause::Pausing;
pub(crate) use picking::say_refused;
pub(crate) use start::command_line_given as command_line;

/// Android gives the app one process, so it takes no lock and serves no hand-off
/// (decision 122).
pub(crate) const ONE_PROCESS: bool = true;

/// The APK's kind is an asset of the APK, which nothing reads yet, so an Android app with
/// no kind offers no update check meanwhile (`package`).
pub(crate) const KIND_UNREAD: bool = true;

/// The window is placed from the builder.
pub(crate) const PLACE_AFTER_CREATION: bool = false;

/// The window maximises and settings restore it.
pub(crate) const MAXIMISES: bool = true;

/// The system draws the window's title bar, if any.
pub(crate) const OWN_TITLE_BAR: bool = false;

/// The Toolbar draws no caption buttons.
pub(crate) const CAPTION_BUTTONS: bool = false;

/// The style of the caption buttons the app would draw ([`CAPTION_BUTTONS`]).
pub(crate) const CAPTION_STYLE: CaptionStyle = CaptionStyle::Windows;

/// The file manager, whatever it is, called Files.
pub(crate) const FILE_MANAGER: FileManager = FileManager::Files;

/// Windows are placed in pixels, kept on the monitor they overlap most.
pub(crate) const PLACED_IN_POINTS: bool = false;

/// The window is made at the size it was saved at.
pub(crate) const CAPPED_TO_SCREEN: bool = false;

/// The popup service stays the design system's, which draws them.
pub(crate) const NATIVE_POPUPS: bool = false;

/// The dialogs and alerts are drawn inside the main window, which keeps its input for them,
/// their backdrop taking the presses meant for what is under it (decision 122).
pub(crate) const DIALOGS_INSIDE: bool = true;

/// Whether the app may read the person's files: once All files access is allowed
/// (decision 122, step 3).
pub(crate) fn files_allowed() -> bool {
    files::allowed()
}

/// Opens the system's screen where the person allows the app All files access.
pub(crate) fn ask_files() {
    files::ask();
}

/// The system sizes the window: the app never does, as the Guide's screenshot layout would.
pub(crate) const SIZES_WINDOW: bool = false;

/// Import's sources are the volumes Android reports ([`listed_volumes`]), since the
/// library's mounts there are the system's own (decision 122).
pub(crate) const REPORTS_VOLUMES: bool = true;

/// The volumes Android reports, read on a thread of their own.
pub(crate) fn listed_volumes() -> Option<Receiver<Vec<Volume>>> {
    Some(volumes::listed())
}

/// The part of the root `ui` within the system bars the window is drawn under, the
/// window's ground painted under them.
pub(crate) fn within_bars(ui: &mut egui::Ui) -> Option<egui::Ui> {
    Some(insets::within_bars(ui))
}

/// The desktop Linux runs: none on Android.
pub(crate) fn linux_desktop() -> Option<String> {
    None
}

/// Nothing: there is no frameless window to shadow.
pub(crate) fn frame_shadow(window: &Window) {
    let _ = window;
}

/// The window's icon as a PNG: the Linux icon, on its night plate in a development build
/// (`nightly`).
pub(crate) fn icon_png(nightly: bool) -> &'static [u8] {
    if nightly {
        include_bytes!(
            "../../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.Nightly.png"
        )
    } else {
        include_bytes!(
            "../../assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.png"
        )
    }
}

/// The program and arguments that open `url` in the system's browser: none, egui's
/// `open_url` opens it.
pub(crate) fn url_command(url: &str) -> Option<(&'static str, Vec<std::ffi::OsString>)> {
    let _ = url;
    None
}

/// Nothing: the pointer's art is the Mac's alone.
pub(crate) fn sharp_pointer(frame: &eframe::Frame, sharp: &Sharp) {
    let _ = (frame, sharp);
}

/// `attributes` as they are: dialogs have no window of their own here.
pub(crate) fn frameless(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

/// `attributes` as they are.
pub(crate) fn as_modal(attributes: WindowAttributes, main: &Window) -> WindowAttributes {
    let _ = main;
    attributes
}

/// Nothing: dialogs have no window of their own here.
pub(crate) fn made(window: &Window, form: Form, parent: &Window) {
    let _ = (window, form, parent);
}

/// Nothing: only Windows disables a dialog's owner.
pub(crate) fn set_owner_enabled(owner: &Window, enabled: bool) {
    let _ = (owner, enabled);
}

/// Never Wayland.
pub(crate) fn wayland(window: &Window) -> bool {
    let _ = window;
    false
}

/// The system's picker for `pick` on Android, which starts where it last was (decision
/// 122).
pub(crate) fn asked(
    _: &dyn Parent,
    _: &egui::Context,
    pick: &Pick,
    _: Option<&Path>,
) -> Answer<Vec<PathBuf>> {
    picking::asked(pick)
}

/// No save dialog on Android: a cancel, the system's creating a document with no path to
/// write to (decision 122).
pub(crate) fn save_asked(_: &egui::Context, _: &str, _: Option<&Path>) -> Answer<PathBuf> {
    Box::pin(std::future::ready(None))
}

/// The app's own folders, which no flag or variable changes (decision 122): none, with a
/// warning, where Android gives no files folder. `user_data` and `cache` are refused by
/// `android_main`.
pub(crate) fn find_folders(
    user_data: Option<Given>,
    cache: Option<Given>,
    dev: bool,
) -> Result<Option<Folders>, apertrust_base::folders::Error> {
    let _ = (user_data, cache, dev);
    Ok(folders::folders())
}

/// Gives `builder` the activity android-activity started the app with (decision 122).
pub(crate) fn event_loop(builder: &mut EventLoopBuilder<eframe::UserEvent>) {
    start::with_android_app(builder);
}

/// Nothing: the second start's activation token is Wayland's and X11's.
pub(crate) fn activate_with_token(window: Option<&Window>, token: &Token) {
    let _ = (window, token);
}

/// What the event loop's handler does as the app's life changes on Android: the app
/// shared with it, so that it can pause the app as winit reports `Suspended`
/// (decision 122).
#[derive(Clone, Default)]
pub(crate) struct Lifecycle(Pausing);

impl Lifecycle {
    /// Gives the main window's context `ctx` the soft keyboard's text, its layout within
    /// the system bars and Font size.
    pub(crate) fn install(&self, ctx: &egui::Context) {
        start::install(ctx);
    }

    /// `app`, as eframe runs it, shared with this.
    pub(crate) fn share(&self, app: App, ctx: &egui::Context) -> Box<dyn eframe::App> {
        self.0.share(app, ctx)
    }

    /// Back from the system's screen for All files access, say: read again.
    pub(crate) fn resumed(&self) {
        files::check();
    }

    /// Android's configuration changed, which winit 0.30 reports only as a scale factor
    /// change: Font size read again. winit sends it on every `ConfigChanged` because it
    /// compares the scale factor with itself; a winit update needs this checked again.
    pub(crate) fn window_event(&self, event: &WindowEvent) {
        if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
            font_size::changed();
        }
    }

    /// The soft keyboard's text, which winit drops, asks for a frame itself.
    pub(crate) fn about_to_wait(&self) {
        keyboard::changed();
    }

    /// The app paused: a gesture under way ended, what it keeps written and the session's
    /// memory freed with `gate` held, then, without it, so the engine can render the change
    /// the gesture completed, a wait for the session to report it saved.
    pub(crate) fn suspended(
        &self,
        app: &mut eframe::EframeWinitApplication<'_>,
        event_loop: &ActiveEventLoop,
        gate: &SubmitGate,
    ) {
        let held = gate.hold();
        self.0.pause(app, event_loop);
        drop(held);
        self.0.wait_saved();
    }

    /// As Android warns of low memory: the session frees it.
    pub(crate) fn memory_warning(&self) {
        self.0.low_memory();
    }
}

/// Where the package kind's file is for the executable `exe`: `share/<name>/package-kind`
/// of the prefix the executable's `bin` is in, the name the executable's own (`package`).
pub(crate) fn kind_file(exe: &Path) -> Option<PathBuf> {
    Some(
        exe.parent()?
            .join("../share")
            .join(exe.file_name()?)
            .join(crate::package::FILE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_file_is_in_the_prefix_s_share_folder() {
        let file = kind_file(Path::new("/x/bin/apertrust-nightly")).unwrap();
        assert!(file.ends_with("bin/../share/apertrust-nightly/package-kind"));
    }
}
