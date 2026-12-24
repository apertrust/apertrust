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

//! Drag and drop onto the main window (`docs/gui.md`, The menu bar, File): what is dropped
//! opens as Open Folder… or Open… would open it.
//!
//! - A folder opens as Open Folder… does, the first of several, and raws as Open… does,
//!   every raw dropped together in one photo (`docs/library.md`, One photo), from any
//!   folders, the first active.
//! - An edit, `IMG.ARW.apxmp`, opens its photo, `IMG.ARW` beside it, as the raw would;
//!   one whose photo is not there is refused with a message naming the photo. So do the
//!   edits the system opens with the app, Open With's and a double-click's.
//! - The app's command line is taken as a drop is ([`Drops::look_given`]), each path
//!   resolved first, a refusal's reason also written to stderr.
//! - Anything that is neither a folder nor a raw the decoder reads is refused with a
//!   message, a `Name.aplibrary` among them: no file is a library (decision 101).
//! - Nothing is taken while a modal dialog is up, the open dialog and an alert among them.
//! - Whether a path is a folder is asked of the disk on a thread of its own, never the
//!   interface's, as the recents are checked, so a slow share never holds a frame; what it
//!   opens opens a later frame ([`Drops`]). As with the recents' check, a share that hangs
//!   keeps that thread until it answers; a later drop starts a thread of its own and is
//!   the one taken, the hung one's answer, when it comes, going nowhere.
//! - While something is dragged over the window, the photo and the Browser, where it
//!   opens, are outlined ([`show_target`]).
//!
//! The paths come from egui's input, which egui-winit fills from winit's dropped and
//! hovered files on macOS, Windows and X11; winit 0.30 has no drops on Wayland.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use apertrust_engine::{session, sidecar};
use apertrust_ui::theme;
use eframe::egui;

/// What a dropped path is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    /// A file whose extension the decoder reads.
    Raw,
    /// Anything else, or a path that cannot be asked about.
    Other,
}

/// What a drop opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// A folder, opened as Open Folder… opens one.
    Folder(PathBuf),
    /// Raws, opened together as Open… opens them, in one photo: the first, active, and the
    /// others dropped after it, from any folders, in the order dropped.
    Raws {
        first: PathBuf,
        others: Vec<PathBuf>,
    },
    /// Nothing that opens: the first path dropped, and why.
    Refused { path: PathBuf, why: Refusal },
}

/// Why nothing dropped opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// An edit was among them whose photo, named as a raw, is not beside it.
    NoPhoto,
    /// Nothing was a folder or a raw.
    Unknown,
}

/// Whether `path`'s extension, in any case, is one of `extensions`.
fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let extension = path.extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Whether `path` is named as a raw the decoder reads.
fn named_raw(path: &Path) -> bool {
    has_extension(path, session::raw_extensions())
}

/// What `path` is, asked of the disk: a folder, else a file told by its name.
pub fn kind(path: &Path) -> Kind {
    found(path).unwrap_or(Kind::Other)
}

/// What `path` is, as [`kind`] says, or why the disk cannot say, as for nothing there.
fn found(path: &Path) -> std::io::Result<Kind> {
    let metadata = std::fs::metadata(path)?;
    Ok(if metadata.is_dir() {
        Kind::Folder
    } else {
        file_kind(path)
    })
}

/// What dropping `paths` opens, each asked with `kind` in order until the first that
/// opens, an edit standing for its photo ([`sidecar::photo_for`]): a folder; or a raw,
/// with every raw dropped after it, from any folders, each once, an edit's photo where
/// `kind` finds it a raw; or, where none opens, the first edit without its photo refused,
/// where one was among them, else the first path. None for nothing dropped.
pub fn opens(paths: &[PathBuf], mut kind: impl FnMut(&Path) -> Kind) -> Option<Dropped> {
    let photos: Vec<PathBuf> = paths.iter().map(|path| photo(path)).collect();
    let mut refused = None;
    for (i, (path, photo)) in paths.iter().zip(&photos).enumerate() {
        // A folder named like an edit, `Album.apxmp`, is the folder it is.
        let edit = photo != path && kind(path) != Kind::Folder;
        let photo = if edit { photo } else { path };
        match kind(photo) {
            Kind::Folder if !edit => return Some(Dropped::Folder(path.clone())),
            Kind::Raw => {
                // Each once: a raw dropped with its edit is one photo. A folder, named like
                // a raw or an edit, and an edit whose photo is not there stand for none.
                // A folder named like an edit is asked as itself, never as a raw beside it.
                let mut others: Vec<PathBuf> = Vec::new();
                let later = paths[i + 1..].iter().zip(&photos[i + 1..]);
                for (given, other) in later {
                    let folder = other != given && kind(given) == Kind::Folder;
                    if !folder
                        && other != photo
                        && !others.contains(other)
                        && kind(other) == Kind::Raw
                    {
                        others.push(other.clone());
                    }
                }
                let first = photo.clone();
                return Some(Dropped::Raws { first, others });
            }
            // Named as a raw, yet no raw there: the photo is gone, or was never beside it.
            _ if edit && named_raw(photo) => refused = refused.or(Some((path, Refusal::NoPhoto))),
            _ => {}
        }
    }
    let (path, why) = refused.or_else(|| Some((paths.first()?, Refusal::Unknown)))?;
    let path = path.clone();
    Some(Dropped::Refused { path, why })
}

/// What `path` opens as: an edit's photo, `IMG.ARW` for `IMG.ARW.apxmp`, else the path.
fn photo(path: &Path) -> PathBuf {
    sidecar::photo_for(path).unwrap_or_else(|| path.to_owned())
}

/// What Open…'s answer `paths` opens, told by their names alone, the dialog having shown
/// only files: the raws chosen, together, the first active, or the first path refused as
/// a drop of it would be, should a name typed into the dialog be a file that is no raw.
/// None for no path.
pub fn chosen(paths: &[PathBuf]) -> Option<Dropped> {
    opens(paths, file_kind)
}

/// What a file is, told by its name alone.
fn file_kind(path: &Path) -> Kind {
    if named_raw(path) {
        Kind::Raw
    } else {
        Kind::Other
    }
}

/// What the paths the app's command line gave open, as a drop of them would, each
/// [`resolved`] first as `kind` finds it; where nothing opens, the reason is written to
/// stderr too, for a terminal, the alert in the window saying it for a launcher, which
/// has none (`docs/packaging.md`, Opening a raw from the system). Where something opens,
/// each path left out that would open nothing on its own is written there with its reason,
/// as a photo not there among photos that are; the window says nothing of them.
fn given_opens(paths: &[PathBuf], mut kind: impl FnMut(&Path) -> Kind) -> Option<Dropped> {
    let paths: Vec<PathBuf> = paths
        .iter()
        .map(|path| resolved(path, kind(path) == Kind::Folder))
        .collect();
    let dropped = opens(&paths, &mut kind);
    let refused = match &dropped {
        Some(Dropped::Refused { path, why }) => vec![(path.clone(), *why)],
        Some(_) => left_out(&paths, &mut kind),
        None => Vec::new(),
    };
    for (path, why) in refused {
        let missing = std::fs::metadata(&path).err();
        eprintln!("apertrust: {}", refused_line(&path, why, missing.as_ref()));
    }
    dropped
}

/// What hand-offs joined while the app started open (decision 89, `instance::Join`),
/// `groups` each one's paths in the order they came, the command line's first: each opens
/// as [`given_opens`] has it, and they follow one another as they would once the window
/// had shown, but that raws join raws. So raws after raws open with them in one photo,
/// the first active; a folder replaces what opened before it, and raws after a folder
/// replace it, never ignored for it; what opens nothing changes nothing, unless nothing
/// opens at all. None for no path.
fn joined(groups: &[Vec<PathBuf>], mut kind: impl FnMut(&Path) -> Kind) -> Option<Dropped> {
    let mut joined: Option<Dropped> = None;
    for group in groups {
        let Some(next) = given_opens(group, &mut kind) else {
            continue;
        };
        joined = Some(match (joined, next) {
            (
                Some(Dropped::Raws { first, mut others }),
                Dropped::Raws {
                    first: more,
                    others: rest,
                },
            ) => {
                for photo in std::iter::once(more).chain(rest) {
                    if photo != first && !others.contains(&photo) {
                        others.push(photo);
                    }
                }
                Dropped::Raws { first, others }
            }
            (Some(before), Dropped::Refused { .. }) => before,
            (_, next) => next,
        });
    }
    joined
}

/// The paths of `paths` that would open nothing on their own, each with why, as `kind`
/// finds them: what a drop of them all leaves out without a word.
fn left_out(paths: &[PathBuf], mut kind: impl FnMut(&Path) -> Kind) -> Vec<(PathBuf, Refusal)> {
    let alone = |path: &PathBuf, kind: &mut dyn FnMut(&Path) -> Kind| match opens(
        std::slice::from_ref(path),
        kind,
    ) {
        Some(Dropped::Refused { path, why }) => Some((path, why)),
        _ => None,
    };
    paths
        .iter()
        .filter_map(|path| alone(path, &mut kind))
        .collect()
}

/// Why `path`, the command line's, opens nothing, as stderr says it: what the disk said
/// where it could not be asked about, `missing`, as for nothing there; else `why`.
pub fn refused_line(path: &Path, why: Refusal, missing: Option<&std::io::Error>) -> String {
    let given = path.display();
    if let Some(error) = missing {
        return format!("{given}: {error}");
    }
    match why {
        Refusal::NoPhoto => {
            let photo = photo(path);
            let photo = crate::file_name(&photo);
            format!("{given}: its photo, {photo}, is not in the same folder")
        }
        Refusal::Unknown => format!("{given}: only folders and raw photos open"),
    }
}

/// `path`, a `folder` or a photo the command line names, as the app keeps it: absolute,
/// from the folder the app starts in, its `.` and `..` and links resolved, a photo's in its
/// folder alone, so a photo that is a link keeps its own name, and its folder is where the
/// link lies. On Windows only made absolute, since a resolved path there is a `\\?\` one
/// the file manager and the dialogs show as it is. One that cannot be resolved is kept
/// absolute.
pub fn resolved(path: &Path, folder: bool) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    if apertrust_base::fs::CANONICAL_IS_VERBATIM {
        return absolute;
    }
    let canonical = |path: &Path| std::fs::canonicalize(path).ok();
    let resolved = if folder {
        canonical(&absolute)
    } else {
        let (parent, name) = (absolute.parent(), absolute.file_name());
        parent
            .zip(name)
            .and_then(|(parent, name)| Some(canonical(parent)?.join(name)))
    };
    resolved.unwrap_or(absolute)
}

/// A drop being looked at, on its thread, until the frame that takes what it opens; or the
/// files the system asked the app to open, Open With's, and the paths its command line
/// gave, which open as a drop of them would.
#[derive(Default)]
pub struct Drops {
    looking: Option<Receiver<Option<Dropped>>>,
    /// The paths of the look under way that [`Drops::look_joining`] started or joined,
    /// which later ones join; none where a drop or the command line's paths started it.
    joining: Vec<PathBuf>,
}

impl Drops {
    /// Takes what was dropped onto the window this frame, unless `modal`, and looks at it
    /// ([`Drops::look`]).
    pub fn take(&mut self, ctx: &egui::Context, modal: bool) {
        let paths: Vec<PathBuf> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|file| file.path().to_owned()).collect()
        });
        if paths.is_empty() || modal {
            return;
        }
        self.look(paths, ctx);
    }

    /// Looks at what `paths` open, on a thread of its own, in place of paths still being
    /// looked at, so a share that hangs never holds a frame; `ctx` is asked for a frame
    /// once they have been.
    pub fn look(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        self.joining.clear();
        self.spawn(vec![paths], false, ctx);
    }

    /// Looks at what `paths` open as [`Drops::look`] does, but joined with the paths of a
    /// look of this kind still under way, each path once, in the order they came, so
    /// files the system hands over in several events open together.
    pub fn look_joining(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if self.looking.is_none() {
            self.joining.clear();
        }
        for path in paths {
            if !self.joining.contains(&path) {
                self.joining.push(path);
            }
        }
        self.spawn(vec![self.joining.clone()], false, ctx);
    }

    /// Looks at the paths the app's command line and the hand-offs joined with it gave,
    /// `groups` each one's, as [`Drops::look`] does, each resolved first, a refusal's
    /// reason also on stderr, a folder never taking the place of raws handed in after it
    /// ([`joined`]).
    pub fn look_given(&mut self, groups: Vec<Vec<PathBuf>>, ctx: &egui::Context) {
        self.joining.clear();
        self.spawn(groups, true, ctx);
    }

    fn spawn(&mut self, groups: Vec<Vec<PathBuf>>, given: bool, ctx: &egui::Context) {
        let (answer, looking) = mpsc::channel();
        let ctx = ctx.clone();
        let looked = std::thread::Builder::new()
            .name("drop".into())
            .spawn(move || {
                let dropped = if given {
                    joined(&groups, kind)
                } else {
                    opens(&groups.concat(), kind)
                };
                let _ = answer.send(dropped);
                ctx.request_repaint();
            });
        match looked {
            Ok(_) => self.looking = Some(looking),
            Err(e) => tracing::warn!(target: "control", "drop not opened: no thread: {e}"),
        }
    }

    /// What the drop opens, once it has been looked at; nothing while it is, nor with none.
    pub fn looked(&mut self) -> Option<Dropped> {
        let answer = self.looking.as_ref()?.try_recv();
        match answer {
            Err(TryRecvError::Empty) => None,
            Ok(dropped) => {
                self.looking = None;
                self.joining.clear();
                dropped
            }
            Err(TryRecvError::Disconnected) => {
                self.looking = None;
                self.joining.clear();
                None
            }
        }
    }

    /// Whether a drop is being looked at.
    pub fn looking(&self) -> bool {
        self.looking.is_some()
    }

    /// Waits until the drop being looked at has been, and its thread has asked for its
    /// frame, so the next frame takes it and no ask comes in the middle of a test's run.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Some(looking) = self.looking.take() {
            let (answer, again) = mpsc::channel();
            let _ = answer.send(looking.recv().ok().flatten());
            // The thread's end, its sender dropped, comes after its ask.
            let _ = looking.recv();
            self.looking = Some(again);
        }
    }
}

/// Whether something is being dragged over the window, with no modal dialog up.
pub fn hovering(ctx: &egui::Context, modal: bool) -> bool {
    !modal && ctx.input(|i| !i.raw.hovered_files.is_empty())
}

/// Outlines `rect`, where a drop opens, inside its edge, in the focus ring's colour and
/// the separators' width, over everything drawn there.
pub fn show_target(ctx: &egui::Context, rect: egui::Rect) {
    let t = theme(ctx);
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop target"));
    let stroke = egui::Stroke::new(t.shape.separator_width, t.colors.focus_ring);
    ctx.layer_painter(layer)
        .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests;
