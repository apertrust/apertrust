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
//!   ([`channel`]), that channel's trusted keys (`Channel::keys`, from
//!   `data/update-keys.toml`) and the running install: its version, its package's kind and
//!   its architecture. A later frame takes its answer ([`Check::looked`]).
//! - **The answer** is an [`Outcome`], told in an alert ([`request`]): a newer version, with
//!   a link to its notes and how to get it by package kind ([`way`]); the newest version;
//!   or why the check could not be made ([`Failure`]). Once an update is ready and the quit
//!   after it declined, a newer version is told as the one ready, with Restart: installed on
//!   the macOS app, downloaded to install at the restart on the Windows installer
//!   ([`installed_request`]).
//! - **How to get a newer version** ([`way`]) is:
//!   - Update and Restart where the list names a package for the install and the app can
//!     update it ([`Target`], [`installing`]): on the macOS app, which replaces its bundle
//!     itself ([`install`]), and on the Windows installer, whose installer runs once the
//!     app has quit ([`installer`]); where it cannot, the download page, saying why
//!     ([`Way::Blocked`]);
//!   - the download page for the other packages with no package manager of their own;
//!   - the package manager for the `.deb` and `.rpm`;
//!   - `tools/install.sh` for the tarball.
//!
//! - **The automatic check** ([`Check::start_automatic`], when [`schedule::Schedule`] says it
//!   is due) is the same check on the same thread: it never opens an alert, and finds only
//!   an update that waits ([`Check::waiting`]), which the Toolbar's Update button shows
//!   ([`Check::button`]) until Later ([`Check::later`]) hides it, until a newer version. A
//!   failure is silent, logged at `-d control`.
//!
//! The app's side is `App::check_for_updates` and the steps after it (`app/updates.rs`).

pub mod helper;
pub mod install;
pub mod installer;
pub mod installing;
pub mod schedule;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_base::download::Downloader;
use apertrust_base::log::Program;
use apertrust_base::update::{self, Channel, Install, Update};
use apertrust_ui::alert::{Request, Role};
use apertrust_ui::i18n::Args;
use apertrust_ui::{tr, translator};
use eframe::egui;

use crate::package::{self, PackageKind};
use crate::restart::Updated;
use install::{Blocked, Bundle};
use installer::Setup;

/// The channel a build checks: Apertrust Nightly, a development build, the `nightly`
/// release's; Apertrust the latest release's.
pub fn channel(dev: bool) -> Channel {
    if dev {
        Channel::Nightly
    } else {
        Channel::Release
    }
}

/// What Update and Restart updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The macOS app's bundle, which the app replaces before it quits ([`install`]).
    Bundle(Bundle),
    /// The Windows installer's install, which its installer updates once the app has quit
    /// ([`installer`]).
    Installer(Setup),
}

impl Target {
    /// Where the package is downloaded to.
    pub fn package(&self) -> PathBuf {
        match self {
            Target::Bundle(bundle) => bundle.package(),
            Target::Installer(setup) => setup.package(),
        }
    }

    /// The helpers that finish the update once the process `pid`, this one, has ended.
    pub fn helpers(&self, pid: u32) -> Updated {
        match self {
            Target::Bundle(bundle) => helper::launchers(pid, bundle),
            Target::Installer(setup) => installer::launchers(pid, setup),
        }
    }

    /// The message that says how Update and Restart gets the update, in the alert.
    fn message(&self) -> &'static str {
        match self {
            Target::Bundle(_) => "alert-update-way-install",
            Target::Installer(_) => "alert-update-way-installer",
        }
    }

    /// The title and the message of the alert that tells of the update made ready, the quit
    /// after it declined: the bundle is in place, the installer waits for the restart.
    fn ready(&self) -> (&'static str, &'static str) {
        match self {
            Target::Bundle(_) => ("alert-update-installed-title", "alert-update-installed"),
            Target::Installer(_) => ("alert-update-downloaded-title", "alert-update-downloaded"),
        }
    }
}

/// How a person gets a newer version of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// Update and Restart: the app downloads the package and updates the install with it.
    Install(Target),
    /// From the download page, which picks the package.
    Page,
    /// From the download page, where the app installs updates itself but cannot here, and
    /// why.
    Blocked(Blocked),
    /// Through the package manager that installed it.
    Manager,
    /// By running `tools/install.sh` again.
    Script,
}

impl Way {
    /// Whether the way is the download page, which the alert offers as a button.
    pub fn page(&self) -> bool {
        matches!(self, Way::Page | Way::Blocked(_))
    }
}

/// How a person gets a newer version of a package of `kind` (decision 149's table): on the
/// macOS app and the Windows installer, Update and Restart where the list names a package
/// for it (`package`) and the app can update the install, as `here` finds it, asked only
/// then.
pub fn way(
    kind: PackageKind,
    package: bool,
    here: impl FnOnce() -> Result<Target, Blocked>,
) -> Way {
    match kind {
        PackageKind::App | PackageKind::Installer if package => match here() {
            Ok(target) => Way::Install(target),
            Err(blocked) => Way::Blocked(blocked),
        },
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
    /// This build trusts no key of its channel, so no list could be believed. The keys file
    /// holds at least one for each (a test of base's holds it to that), so this is a guard.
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
    let keys: Vec<&str> = channel.keys().iter().map(String::as_str).collect();
    check_with(kind, channel, &keys, version)
}

/// The check of an install of package `kind` on `channel`, which trusts `keys`.
fn check_with(kind: PackageKind, channel: Channel, keys: &[&str], version: &str) -> Outcome {
    if keys.is_empty() {
        return Outcome::Failed(Failure::NoKeys);
    }
    let install = Install {
        version,
        kind: kind.word(),
        arch: std::env::consts::ARCH,
    };
    match update::check(&Downloader::new(version), channel, keys, &install) {
        Ok(Some(update)) => {
            let way = way(kind, update.package.is_some(), || target(kind));
            Outcome::Newer { update, way }
        }
        Ok(None) => Outcome::Newest,
        Err(error) => Outcome::Failed(Failure::Check(error.to_string())),
    }
}

/// The running install Update and Restart updates for a package of `kind`, the Windows
/// installer's or else the macOS app's bundle, where the app can. Blocking: the check's
/// thread's.
fn target(kind: PackageKind) -> Result<Target, Blocked> {
    if kind == PackageKind::Installer {
        installer::here().map(Target::Installer)
    } else {
        install::here().map(Target::Bundle)
    }
}

/// Removes what an interrupted update left, on a thread of its own: beside the running
/// bundle on the macOS app ([`install::clean`]), the staging folder on the Windows installer
/// ([`installer::clean`]). A failure is logged.
pub fn clean_at_start() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let target = match package::kind() {
        Some(PackageKind::App) => match Bundle::of(&exe) {
            Some(bundle) => Target::Bundle(bundle),
            None => return,
        },
        Some(PackageKind::Installer) => Target::Installer(Setup::of(exe, &std::env::temp_dir())),
        _ => return,
    };
    let started = std::thread::Builder::new()
        .name("update leftovers".into())
        .spawn(move || match &target {
            Target::Bundle(bundle) => install::clean(bundle),
            Target::Installer(setup) => installer::clean(setup),
        });
    if let Err(error) = started {
        tracing::warn!(target: "control", "update: leftovers not looked for: no thread: {error}");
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
    /// The update Update and Restart made ready, while this process runs on, its quit
    /// declined.
    installed: Option<Ready>,
    /// The running build, whose version and name the Toolbar's button tells of and whether
    /// it is a development build; a test's stand-in lets one bench be each.
    pub(crate) program: Program,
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
            installed: None,
            program: apertrust_base::program!(),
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
            self.waiting = Some((update.clone(), way.clone()));
        }
        if !std::mem::take(&mut self.automatic) {
            self.answer = Some(outcome);
        } else if let Outcome::Failed(failure) = &outcome {
            tracing::debug!(target: "control", "automatic update check: {failure:?}");
        }
    }

    /// The newer version the Toolbar's Update button tells of: the one a check found, unless
    /// Later hid the button for it. None while a version installed waits for the restart,
    /// whose alert tells of that version, never of a newer one found since.
    pub fn button(&self) -> Option<&Update> {
        if self.installed.is_some() {
            return None;
        }
        let (update, _) = self.waiting.as_ref()?;
        (self.hidden.as_deref() != Some(update.version.as_str())).then_some(update)
    }

    /// Later, pressed on the alert about `update`: the button is hidden until a newer version.
    pub fn later(&mut self, update: &Update) {
        self.hidden = Some(update.version.clone());
    }

    /// The update `version` made ready for `target` by Update and Restart: nothing waits, the
    /// button and an alert about it to come gone, and a later check finding it again shows no
    /// button.
    pub fn installed(&mut self, version: &str, target: &Target) {
        self.waiting = None;
        self.asked = None;
        if matches!(&self.answer, Some(Outcome::Newer { .. })) {
            self.answer = None;
        }
        self.hidden = Some(version.to_owned());
        self.installed = Some(Ready {
            version: version.to_owned(),
            target: target.clone(),
        });
    }

    /// The update Update and Restart made ready, while this process runs on.
    pub fn ready(&self) -> Option<&Ready> {
        self.installed.as_ref()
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

/// The install Update and Restart, the alert's first button, updates where `way` installs.
pub fn installs(way: &Way) -> Option<&Target> {
    match way {
        Way::Install(target) => Some(target),
        Way::Page | Way::Blocked(_) | Way::Manager | Way::Script => None,
    }
}

/// An update Update and Restart made ready, the quit after it declined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// Its version.
    pub version: String,
    /// What it updates: the bundle it put in place, or the install whose installer runs at
    /// the restart.
    pub target: Target,
}

/// The alert about a newer version once Update and Restart has made the update `ready` for
/// the app named `app` and the quit after it was declined: that it is installed and a
/// restart uses it, or on the Windows installer that it is downloaded and a restart installs
/// it, with Restart and Later, never Update and Restart again, which would download nothing
/// new and restart into the version ready.
pub fn installed_request(ctx: &egui::Context, app: &str, ready: &Ready) -> Request {
    let (title, says) = ready.target.ready();
    let mut args = Args::new();
    args.set("app", app);
    args.set("version", ready.version.as_str());
    let message = translator(ctx).text_with(says, Some(&args));
    Request::new(tr(ctx, title), message)
        .button(tr(ctx, "alert-update-restart"), Role::Default)
        .button(tr(ctx, "alert-update-later"), Role::Cancel)
}

/// A link the alert about a newer version offers, as a button.
///
/// Update and Restart comes before the links where the app installs the update; the
/// buttons after them are Later, which hides the Toolbar's button, and Close.
#[derive(Debug, PartialEq, Eq)]
pub struct Link<'a> {
    /// The message of the button's words.
    pub label: &'static str,
    pub url: &'a str,
}

/// The links an alert about `update` offers, in the order of its buttons after Update and
/// Restart where it installs ([`installs`]), the download page first where `way` is the
/// page: only addresses of https, which the list's signature does not make safe to hand a
/// browser.
pub fn links<'a>(update: &'a Update, way: &Way) -> Vec<Link<'a>> {
    let page = way.page().then_some(Link {
        label: "alert-update-page",
        url: &update.download_page,
    });
    let notes = Link {
        label: "alert-update-notes",
        url: &update.notes,
    };
    page.into_iter()
        .chain([notes])
        .filter(|link| opens(link.url))
        .collect()
}

/// Whether the app hands `url` to a browser: only addresses of https, which the list's
/// signature does not make safe to open otherwise.
fn opens(url: &str) -> bool {
    url.starts_with("https://")
}

/// The notes of `update` for the Toolbar button's tooltip to link to: its `notes` address
/// where it is a version's, none on a development build, whose notes are the nightly
/// release's page, and none that [`opens`] would not open.
pub fn notes_link(update: &Update, dev: bool) -> Option<&str> {
    (!dev && opens(&update.notes)).then_some(update.notes.as_str())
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
                Way::Install(target) => target.message(),
                Way::Page => "alert-update-way-page",
                Way::Blocked(blocked) => blocked.message(),
                Way::Manager => "alert-update-way-manager",
                Way::Script => "alert-update-way-script",
            };
            let message = format!(
                "{}\n\n{}",
                words.text_with("alert-update-available", Some(&args)),
                words.text_with(how, Some(&args))
            );
            let mut request = Request::new(tr(ctx, "alert-update-title"), message);
            if installs(way).is_some() {
                request = request.button(tr(ctx, "alert-update-install"), Role::Default);
            }
            let request = links(update, way).iter().fold(request, |request, link| {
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
    fn no_button_tells_of_a_newer_version_while_an_install_waits_for_its_restart() {
        let mut check = Check::default();
        let setup = Setup::of(PathBuf::from("apertrust.exe"), std::path::Path::new("temp"));
        check.installed("0.0.0+400", &Target::Installer(setup));
        let mut newer = update("https://apertrust.org/download/", "");
        newer.version = "0.0.0+500".into();
        check.automatic = true;
        check.found(Outcome::Newer {
            update: newer,
            way: Way::Page,
        });
        assert!(check.button().is_none());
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
        for channel in [Channel::Nightly, Channel::Release] {
            assert_eq!(
                check_with(PackageKind::Deb, channel, &[], "0.0.0+392"),
                Outcome::Failed(Failure::NoKeys),
                "{channel:?}"
            );
        }
    }

    /// Each kind's way, the macOS app's and the Windows installer's by whether the list
    /// names its package and whether the app can update the install, which is asked of the
    /// disk only then.
    #[test]
    fn each_package_kind_gets_a_newer_version_as_decision_149_says() {
        use PackageKind::*;
        let bundle = Target::Bundle(Bundle::at("/Users/me/Applications/Apertrust.app".into()));
        let app = r"C:\Users\Me\AppData\Local\Programs\Apertrust\apertrust.exe";
        let setup = Target::Installer(Setup::of(app.into(), r"C:\Temp".as_ref()));
        let here = Ok(bundle.clone());
        let ways = [
            (App, true, here.clone(), Way::Install(bundle)),
            (
                App,
                true,
                Err(Blocked::NotOwner),
                Way::Blocked(Blocked::NotOwner),
            ),
            (App, false, here.clone(), Way::Page),
            (
                Installer,
                true,
                Ok(setup.clone()),
                Way::Install(setup.clone()),
            ),
            (
                Installer,
                true,
                Err(Blocked::NotWritable),
                Way::Blocked(Blocked::NotWritable),
            ),
            (Installer, false, Ok(setup), Way::Page),
            (Zip, true, here.clone(), Way::Page),
            (AppImage, true, here.clone(), Way::Page),
            (Apk, true, here.clone(), Way::Page),
            (Deb, true, here.clone(), Way::Manager),
            (Rpm, true, here.clone(), Way::Manager),
            (Tarball, true, here, Way::Script),
        ];
        for (kind, package, found, expected) in ways {
            let asked = std::cell::Cell::new(false);
            let here = || {
                asked.set(true);
                found.clone()
            };
            assert_eq!(way(kind, package, here), expected, "{kind:?} {package}");
            let installs = matches!(kind, App | Installer);
            assert_eq!(asked.get(), installs && package, "{kind:?} {package}");
        }
    }

    #[test]
    fn the_download_page_is_a_link_only_where_it_is_the_way_and_only_over_https() {
        let page = "https://apertrust.org/download/";
        let notes = "https://github.com/apertrust/apertrust/releases/tag/nightly";
        let newer = update(page, notes);
        let urls = |way| {
            links(&newer, &way)
                .iter()
                .map(|l| l.url)
                .collect::<Vec<_>>()
        };
        assert_eq!(urls(Way::Page), [page, notes]);
        assert_eq!(urls(Way::Blocked(Blocked::ReadOnly)), [page, notes]);
        let bundle = Bundle::at("/Applications/Apertrust.app".into());
        assert_eq!(urls(Way::Install(Target::Bundle(bundle))), [notes]);
        assert_eq!(urls(Way::Manager), [notes]);
        assert_eq!(urls(Way::Script), [notes]);
        let unsafe_links = update("file:///etc/passwd", "javascript:alert(1)");
        assert!(links(&unsafe_links, &Way::Page).is_empty());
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
