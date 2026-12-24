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

//! `android_main`, the app's entry on Android, and what it hands the desktop's `main`: the
//! command line read from the intent and the activity for the event loop.

use std::ffi::OsString;
use std::sync::OnceLock;

use apertrust_ui::alert::{Request, Role};
use apertrust_ui::components::AlertBody;
use apertrust_ui::{Locale, Theme};
use eframe::egui;
use egui_winit::winit::event_loop::EventLoopBuilder;
use egui_winit::winit::platform::android::EventLoopBuilderExtAndroid;
use egui_winit::winit::platform::android::activity::AndroidApp;

use crate::platform::android_logic::{self, Device, Refusal};

/// The activity and the command line `android_main` read, which `main` takes.
static STARTED: OnceLock<(AndroidApp, Vec<OsString>)> = OnceLock::new();

/// The app's entry on Android, which android-activity calls on a thread of its own once
/// the activity is created: the command line from the intent, the check at start, then the
/// desktop's `main` on the activity's event loop. The process ends with it, as the app's
/// does on the desktop.
#[unsafe(no_mangle)]
#[expect(
    unsafe_code,
    reason = "android-activity finds the entry by its unmangled name, the one way it has"
)]
#[cfg_attr(
    not(test),
    expect(
        clippy::main_recursion,
        reason = "on Android `main` is the start this entry hands over to, never the entry"
    )
)]
fn android_main(app: AndroidApp) {
    let args = match apertrust_display::android::intent_args(&app) {
        Ok(args) => android_logic::command_line(&args.unwrap_or_default()),
        Err(e) => {
            eprintln!("apertrust: the intent's args not read: {e}");
            Vec::new()
        }
    };
    if let Some(flag) = android_logic::folder_flag(&args) {
        eprintln!("apertrust: {flag}: Android's folders are the app's own");
        std::process::exit(2);
    }
    // A picker's result and a new intent come back through the activity's native methods.
    if let Err(e) = apertrust_display::android::receive_from_activity(&app) {
        eprintln!("apertrust: the pickers' results and new intents cannot come back: {e}");
    }
    let device = Device {
        smallest_width_dp: app.config().smallest_screen_width_dp(),
        memory: apertrust_display::android::total_memory(),
    };
    if let Err(refusal) = android_logic::check(device) {
        eprintln!("apertrust: this device is not supported: {device:?}");
        refuse(app, refusal);
        std::process::exit(1);
    }
    // The banner's `[starting] as:` and `--version` read it as the desktop's.
    let mut named = vec![OsString::from(apertrust_base::program!().name)];
    named.extend(args.iter().cloned());
    apertrust_base::log::given_command_line(named);
    let _ = STARTED.set((app, args));
    let code = match crate::main() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("apertrust: {e}");
            1
        }
    };
    std::process::exit(code);
}

/// The command line `android_main` read from the intent, after the program's name.
pub(crate) fn command_line_given() -> Vec<OsString> {
    STARTED
        .get()
        .map(|(_, args)| args.clone())
        .unwrap_or_default()
}

/// The activity android-activity started the app with, once `android_main` has run.
pub(super) fn activity() -> Option<&'static AndroidApp> {
    STARTED.get().map(|(app, _)| app)
}

/// Gives `builder` the activity, which winit's Android backend runs its loop on.
pub(crate) fn with_android_app<T>(builder: &mut EventLoopBuilder<T>) {
    if let Some((app, _)) = STARTED.get() {
        builder.with_android_app(app.clone());
    }
}

/// Gives the main window's context `ctx` the soft keyboard's text, lays it out within the
/// system bars and has its type follow Font size; reads whether the app has All files
/// access, before the app opens anything, then takes what another app opened with it.
pub(crate) fn install(ctx: &egui::Context) {
    super::files::check();
    if let Some((app, _)) = STARTED.get() {
        super::keyboard::install(ctx, app.clone());
        super::insets::install(ctx, app.clone());
        super::font_size::install(ctx, app.clone());
        super::receiving::receive(app, ctx);
    }
}

/// Shows the alert saying the device is not supported, and why, with the requirements, in a
/// window of its own until it is answered: the main window never opens.
fn refuse(app: AndroidApp, refusal: Refusal) {
    let options = eframe::NativeOptions {
        android_app: Some(app.clone()),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let wanted = [app.config().language(), app.config().country()];
    let locale = match wanted {
        [Some(language), Some(country)] => {
            Locale::negotiate([format!("{language}-{country}")].iter().map(String::as_str))
        }
        [Some(language), None] => Locale::negotiate([language.as_str()]),
        _ => Locale::default(),
    };
    let result = eframe::run_native(
        crate::window::APP_NAME,
        options,
        Box::new(move |cc| {
            apertrust_ui::install(&cc.egui_ctx, Theme::default());
            apertrust_ui::set_locale(&cc.egui_ctx, locale);
            Ok(Box::new(Unsupported {
                request: request(&cc.egui_ctx, refusal),
            }))
        }),
    );
    if let Err(e) = result {
        eprintln!("apertrust: the alert could not be shown: {e}");
    }
}

/// The alert: what is wrong, the requirements, and Close.
fn request(ctx: &egui::Context, refusal: Refusal) -> Request {
    let why = match refusal {
        Refusal::Narrow => "android-unsupported-narrow",
        Refusal::Memory => "android-unsupported-memory",
    };
    let message = format!(
        "{}\n\n{}",
        apertrust_ui::tr(ctx, why),
        apertrust_ui::tr(ctx, "android-unsupported-needs")
    );
    Request::new(apertrust_ui::tr(ctx, "android-unsupported-title"), message).button(
        apertrust_ui::tr(ctx, "android-unsupported-close"),
        Role::Cancel,
    )
}

/// The window that shows only the alert.
struct Unsupported {
    request: Request,
}

impl eframe::App for Unsupported {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let t = apertrust_ui::theme(ui.ctx());
        let mut ticked = false;
        let answered = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.colors.panel))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() / 3.0);
                    AlertBody::new(&self.request, &mut ticked).show(ui)
                })
                .inner
            })
            .inner;
        if answered.is_some() {
            std::process::exit(1);
        }
    }
}
