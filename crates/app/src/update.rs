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

//! Check for Updates… (decision 149; `docs/gui.md`, Help): the channel's signed version
//! list looked up now, whatever `updates.check` says, and the answer told in an alert.
//!
//! - **The check** runs on a thread of its own, never the interface's ([`Check::start`]),
//!   through base's `update::check` with the downloader, the channel this build is on
//!   ([`channel`]), that channel's trusted keys ([`keys`]) and the running install: its
//!   version, its package's kind and its architecture. A later frame takes its answer
//!   ([`Check::looked`]).
//! - **The answer** is an [`Outcome`], told in an alert ([`request`]): a newer version, with
//!   a link to its notes and how to get it by package kind ([`way`]); the newest version;
//!   or why the check could not be made ([`Failure`]).
//! - **How to get a newer version** is the download page for the packages with no package
//!   manager of their own, the package manager for the `.deb` and `.rpm`, and
//!   `tools/install.sh` for the tarball. The macOS app and the Windows installer show the
//!   download page too, until their installers are built and Update and Restart takes the
//!   page's place for them ([`way`] is the one place that changes).
//!
//! - **The automatic check** ([`Check::start_automatic`], when [`schedule::Schedule`] says it
//!   is due) is the same check on the same thread: it never opens an alert, and finds only
//!   an update that waits ([`Check::waiting`]), which the Toolbar's Update button shows
//!   ([`Check::button`]) until Later ([`Check::later`]) hides it, until a newer version. A
//!   failure is silent, logged at `-d control`.
//!
//! The app's side is `App::check_for_updates` and the steps after it (`app/updates.rs`).

pub mod schedule;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_base::download::Downloader;
use apertrust_base::update::{self, Channel, Install, Update};
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{tr, translator};
use eframe::egui;

use crate::package::{self, PackageKind};

/// The public keys Apertrust Nightly trusts, minisign's, in base64 (`RW…`). Empty until the
/// channels' keys are added with the workflows that sign the lists (#2033): with none, the
/// check says it could not be made ([`Failure::NoKeys`]).
const KEYS_NIGHTLY: &[&str] = &[];
/// The public keys Apertrust trusts, as [`KEYS_NIGHTLY`] holds the nightly's. Each channel
/// trusts its own alone (decision 149).
const KEYS_RELEASE: &[&str] = &[];

/// The channel a build checks: Apertrust Nightly, a development build, the `nightly`
/// release's; Apertrust the latest release's.
pub fn channel(dev: bool) -> Channel {
    if dev {
        Channel::Nightly
    } else {
        Channel::Release
    }
}

/// The keys `channel` trusts.
fn keys(channel: Channel) -> &'static [&'static str] {
    match channel {
        Channel::Nightly => KEYS_NIGHTLY,
        Channel::Release => KEYS_RELEASE,
    }
}

/// How a person gets a newer version of a package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the download page, which picks the package.
    Page,
    /// Through the package manager that installed it.
    Manager,
    /// By running `tools/install.sh` again.
    Script,
}

/// How a person gets a newer version of a package of `kind` (decision 149's table).
pub fn way(kind: PackageKind) -> Way {
    match kind {
        // The macOS app and the Windows installer take Update and Restart here once their
        // installers are built; until then, the page.
        PackageKind::App | PackageKind::Installer => Way::Page,
        PackageKind::Zip | PackageKind::AppImage | PackageKind::Apk => Way::Page,
        PackageKind::Deb | PackageKind::Rpm => Way::Manager,
        PackageKind::Tarball => Way::Script,
        // Never asked: a snap has no check, its store updates it.
        PackageKind::Snap => Way::Manager,
    }
}

/// Why a check could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// This build is in no package (`cargo run`): nothing says which package to look for.
    NoPackage,
    /// This build trusts no key of its channel, so no list could be believed.
    NoKeys,
    /// The list could not be fetched, believed or read, in the check's own words.
    Check(String),
}

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A version newer than the running one, and how to get it.
    Newer {
        update: Update,
        way: Way,
    },
    /// The running version is the newest.
    Newest,
    Failed(Failure),
}

/// Looks the newest version up for the install running now. Blocking: a thread's.
fn check_now() -> Outcome {
    let program = apertrust_base::program!();
    check_for(package::kind(), program.dev, program.version)
}

/// The check of an install of package `kind`, `dev` for a development build, at `version`.
fn check_for(kind: Option<PackageKind>, dev: bool, version: &str) -> Outcome {
    let Some(kind) = kind else {
        return Outcome::Failed(Failure::NoPackage);
    };
    let channel = channel(dev);
    let keys = keys(channel);
    if keys.is_empty() {
        return Outcome::Failed(Failure::NoKeys);
    }
    let install = Install {
        version,
        kind: kind.word(),
        arch: std::env::consts::ARCH,
    };
    match update::check(&Downloader::new(version), channel, keys, &install) {
        Ok(Some(update)) => Outcome::Newer {
            update,
            way: way(kind),
        },
        Ok(None) => Outcome::Newest,
        Err(error) => Outcome::Failed(Failure::Check(error.to_string())),
    }
}

/// Check for Updates… between the item and its answer.
pub struct Check {
    /// What looks the version up on the thread: [`check_now`], a test's stand-in.
    pub(crate) source: Arc<dyn Fn() -> Outcome + Send + Sync>,
    /// The check under way.
    running: Option<Receiver<Outcome>>,
    /// The answer taken, waiting for no modal dialog to be up to be told.
    pub(crate) answer: Option<Outcome>,
    /// The newer version the alert up tells of, which its buttons open the links of.
    pub(crate) asked: Option<(Update, Way)>,
    /// Whether the check under way is the automatic one, which tells nothing in an alert.
    automatic: bool,
    /// The newer version the last check found, which the Toolbar's button tells of.
    waiting: Option<(Update, Way)>,
    /// The version Later hid the button for.
    hidden: Option<String>,
}

impl Default for Check {
    fn default() -> Self {
        Check {
            source: Arc::new(check_now),
            running: None,
            answer: None,
            asked: None,
            automatic: false,
            waiting: None,
            hidden: None,
        }
    }
}

impl Check {
    /// Starts the check on a thread of its own, unless one is under way or its answer has
    /// not been told yet; `ctx` is asked for a frame once it has answered.
    pub fn start(&mut self, ctx: &egui::Context) {
        if self.running.is_some() {
            // An automatic check under way is asked for: its answer is told.
            self.automatic = false;
            return;
        }
        if self.answer.is_some() {
            return;
        }
        self.begin(ctx);
    }

    /// Starts the automatic check, which tells nothing in an alert, unless a check is under
    /// way or an answer waits to be told.
    pub fn start_automatic(&mut self, ctx: &egui::Context) {
        if self.running.is_some() || self.answer.is_some() {
            return;
        }
        self.begin(ctx);
        self.automatic = self.running.is_some();
    }

    fn begin(&mut self, ctx: &egui::Context) {
        self.automatic = false;
        let (answer, running) = mpsc::channel();
        let (source, ctx) = (Arc::clone(&self.source), ctx.clone());
        let started = std::thread::Builder::new()
            .name("update check".into())
            .spawn(move || {
                let _ = answer.send(source());
                ctx.request_repaint();
            });
        match started {
            Ok(_) => self.running = Some(running),
            Err(e) => tracing::warn!(target: "control", "updates not checked: no thread: {e}"),
        }
    }

    /// Keeps the answer once the thread has given it, and says whether one waits to be told.
    pub fn looked(&mut self) -> bool {
        if let Some(running) = &self.running {
            match running.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(outcome) => {
                    self.running = None;
                    self.found(outcome);
                }
                Err(TryRecvError::Disconnected) => self.running = None,
            }
        }
        self.answer.is_some()
    }

    /// Takes what a check found: a newer version waits for the button, and is told in an
    /// alert unless the check was the automatic one; the rest is told, or logged when it
    /// was.
    fn found(&mut self, outcome: Outcome) {
        if let Outcome::Newer { update, way } = &outcome {
            self.waiting = Some((update.clone(), *way));
        }
        if !std::mem::take(&mut self.automatic) {
            self.answer = Some(outcome);
        } else if let Outcome::Failed(failure) = &outcome {
            tracing::debug!(target: "control", "automatic update check: {failure:?}");
        }
    }

    /// The newer version the Toolbar's Update button tells of: the one a check found, unless
    /// Later hid the button for it.
    pub fn button(&self) -> Option<&Update> {
        let (update, _) = self.waiting.as_ref()?;
        (self.hidden.as_deref() != Some(update.version.as_str())).then_some(update)
    }

    /// Later, pressed on the alert about `update`: the button is hidden until a newer version.
    pub fn later(&mut self, update: &Update) {
        self.hidden = Some(update.version.clone());
    }

    /// The waiting update as a check's answer, for the alert the button opens.
    pub fn tell_waiting(&mut self) {
        if self.answer.is_none()
            && let Some((update, way)) = self.waiting.clone()
        {
            self.answer = Some(Outcome::Newer { update, way });
        }
    }

    /// Waits until the check under way has answered and its thread has asked for its frame,
    /// so the next frame takes it.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Some(running) = self.running.take() {
            let (answer, again) = mpsc::channel();
            if let Ok(outcome) = running.recv() {
                let _ = answer.send(outcome);
            }
            // The thread's end, its sender dropped, comes after its ask.
            let _ = running.recv();
            self.running = Some(again);
        }
    }
}

/// A link the alert about a newer version offers, as a button.
///
/// The buttons after the links are Later, which hides the Toolbar's button, and Close.
#[derive(Debug, PartialEq, Eq)]
pub struct Link<'a> {
    /// The message of the button's words.
    pub label: &'static str,
    pub url: &'a str,
}

/// The links an alert about `update` offers, in the order of its buttons, the download page
/// first where `way` is the page: only addresses of https, which the list's signature does
/// not make safe to hand a browser.
pub fn links(update: &Update, way: Way) -> Vec<Link<'_>> {
    let page = (way == Way::Page).then_some(Link {
        label: "alert-update-page",
        url: &update.download_page,
    });
    let notes = Link {
        label: "alert-update-notes",
        url: &update.notes,
    };
    page.into_iter()
        .chain([notes])
        .filter(|link| link.url.starts_with("https://"))
        .collect()
}

/// The alert that tells `outcome` to the person running `current` of the app named `app`: a
/// newer version with its links, Later and Close, the newest version or why no check could be
/// made, each with one OK.
pub fn request(ctx: &egui::Context, outcome: &Outcome, app: &str, current: &str) -> Request {
    let words = translator(ctx);
    let mut args = Args::new();
    args.set("app", app);
    args.set("current", current);
    let ok = |request: Request| request.button(tr(ctx, "alert-update-ok"), Role::Default);
    match outcome {
        Outcome::Newer { update, way } => {
            args.set("version", update.version.as_str());
            args.set("page", update.download_page.as_str());
            let how = match way {
                Way::Page => "alert-update-way-page",
                Way::Manager => "alert-update-way-manager",
                Way::Script => "alert-update-way-script",
            };
            let message = format!(
                "{}\n\n{}",
                words.text_with("alert-update-available", Some(&args)),
                words.text_with(how, Some(&args))
            );
            let request = Request::new(tr(ctx, "alert-update-title"), message);
            let request = links(update, *way).iter().fold(request, |request, link| {
                request.button(tr(ctx, link.label), Role::Default)
            });
            let request = request.button(tr(ctx, "alert-update-later"), Role::Default);
            request.button(tr(ctx, "alert-update-close"), Role::Cancel)
        }
        Outcome::Newest => ok(Request::new(
            tr(ctx, "alert-update-newest-title"),
            words.text_with("alert-update-newest", Some(&args)),
        )),
        Outcome::Failed(failure) => {
            let message = match failure {
                Failure::NoPackage => words.text("alert-update-failed-no-package"),
                Failure::NoKeys => words.text("alert-update-failed-no-keys"),
                Failure::Check(reason) => {
                    args.set("reason", reason.as_str());
                    words.text_with("alert-update-failed-check", Some(&args))
                }
            };
            ok(Request::new(tr(ctx, "alert-update-failed-title"), message))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(page: &str, notes: &str) -> Update {
        Update {
            version: "0.0.0+400".into(),
            notes: notes.into(),
            download_page: page.into(),
            package: None,
        }
    }

    #[test]
    fn a_development_build_checks_the_nightly_channel_alone() {
        assert_eq!(channel(true), Channel::Nightly);
        assert_eq!(channel(false), Channel::Release);
    }

    #[test]
    fn a_build_in_no_package_cannot_check() {
        assert_eq!(
            check_for(None, true, "0.0.0+392"),
            Outcome::Failed(Failure::NoPackage)
        );
    }

    #[test]
    fn a_channel_with_no_key_cannot_check() {
        for dev in [true, false] {
            assert_eq!(
                check_for(Some(PackageKind::Deb), dev, "0.0.0+392"),
                Outcome::Failed(Failure::NoKeys),
                "dev: {dev}"
            );
        }
    }

    #[test]
    fn each_package_kind_gets_a_newer_version_as_decision_149_says() {
        use PackageKind::*;
        let ways = [
            (App, Way::Page),
            (Installer, Way::Page),
            (Zip, Way::Page),
            (AppImage, Way::Page),
            (Apk, Way::Page),
            (Deb, Way::Manager),
            (Rpm, Way::Manager),
            (Tarball, Way::Script),
        ];
        for (kind, expected) in ways {
            assert_eq!(way(kind), expected, "{kind:?}");
        }
    }

    #[test]
    fn the_download_page_is_a_link_only_where_it_is_the_way_and_only_over_https() {
        let page = "https://apertrust.org/download/";
        let notes = "https://github.com/apertrust/apertrust/releases/tag/nightly";
        let newer = update(page, notes);
        let urls = |way| links(&newer, way).iter().map(|l| l.url).collect::<Vec<_>>();
        assert_eq!(urls(Way::Page), [page, notes]);
        assert_eq!(urls(Way::Manager), [notes]);
        assert_eq!(urls(Way::Script), [notes]);
        let unsafe_links = update("file:///etc/passwd", "javascript:alert(1)");
        assert!(links(&unsafe_links, Way::Page).is_empty());
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        apertrust_ui::install(&ctx, apertrust_ui::Theme::default());
        apertrust_ui::set_locale(&ctx, apertrust_ui::Locale::EnGb);
        ctx
    }

    /// The alert about a newer version, as Linux and Windows draw it, in the dark theme: its
    /// message, then the buttons that open its page and notes, and Close.
    #[test]
    fn the_newer_version_s_alert_is_photographed() {
        use apertrust_ui::components::{AlertBody, ButtonOrder};
        let outcome = Outcome::Newer {
            update: update(
                "https://apertrust.org/download/",
                "https://github.com/apertrust/apertrust/releases/tag/nightly",
            ),
            way: Way::Page,
        };
        let request = request(&context(), &outcome, "Apertrust Nightly", "0.0.0+392");
        let mut ticked = false;
        let mut harness = apertrust_ui::testing::harness()
            .with_size(egui::vec2(380.0, 120.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
            .build_ui(move |ui| {
                AlertBody::new(&request, &mut ticked)
                    .order(ButtonOrder::DefaultLast)
                    .show(ui);
            });
        harness.run();
        harness.snapshot("alert-update-available");
    }
}
