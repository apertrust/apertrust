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

//! What the engine's tests share across its modules (decision 119): `Hold`, which holds a
//! job's step until the test lets it go; a photo's folder of a test's own, `scratch` and
//! `remove`; and an export's path, `path_in`, and a photo's title in its sidecar,
//! darktable's or its own (`darktable_title`, `sidecar_title`); a sidecar problem's
//! name, `problem_kind`; and a camera card in a folder of its own, `Card`. These are
//! for its unit tests alone. The ΔE2000 between two frames, [`delta_e`], serves its
//! integration tests too, through the `testing` feature.

pub mod delta_e;

#[cfg(test)]
use std::io;
#[cfg(test)]
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(test)]
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(test)]
use std::time::{Duration, Instant};

#[cfg(test)]
use crate::gpu::{GpuContext, GpuOptions};
#[cfg(test)]
use crate::sidecar;

/// Holds the first step of an export's render, on the engine thread, as a long step
/// would: it tells the test it has begun, then waits for the test's permit, or for the
/// permit's sender to drop. Or, made by [`Hold::refusing`], holds nothing and has the
/// GPU refuse every render that reads a tile back. Made [`Hold::telling_strips`], it
/// also tells the strip each photo's operations before the tiles were planned with.
#[derive(Debug, Clone)]
#[cfg(test)]
pub struct Hold {
    began: Sender<()>,
    permit: Arc<Mutex<Receiver<()>>>,
    refuse: bool,
    strips: Option<Sender<Option<u64>>>,
    last_chunk: bool,
}

#[cfg(test)]
impl PartialEq for Hold {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.permit, &other.permit)
    }
}

#[cfg(test)]
impl Hold {
    /// The hold, what it tells as it begins, and its permit.
    pub fn new() -> (Hold, Receiver<()>, Sender<()>) {
        let (began, begun) = mpsc::channel();
        let (permit, permits) = mpsc::channel();
        let permit_lock = Arc::new(Mutex::new(permits));
        let hold = Hold {
            began,
            permit: permit_lock,
            refuse: false,
            strips: None,
            last_chunk: false,
        };
        (hold, begun, permit)
    }

    /// This hold, given to a folder's reading, holding it once its last chunk or its
    /// failure is claimed, before it is sent, in place of before it begins.
    pub fn holding_last_chunk(self) -> Hold {
        Hold {
            last_chunk: true,
            ..self
        }
    }

    pub(crate) fn holds_last_chunk(&self) -> bool {
        self.last_chunk
    }

    /// This hold, telling through what it returns, for each photo in turn, the strip
    /// its operations before the tiles were planned with ([`crate::export::Hand::strip`]).
    pub fn telling_strips(self) -> (Hold, Receiver<Option<u64>>) {
        let (strips, told) = mpsc::channel();
        let strips = Some(strips);
        (Hold { strips, ..self }, told)
    }

    pub(crate) fn chose(&self, strip: Option<u64>) {
        if let Some(strips) = &self.strips {
            let _ = strips.send(strip);
        }
    }

    /// A hold that refuses every render reading a tile back
    /// ([`crate::export_job::testing::Refused`]).
    pub fn refusing() -> Hold {
        let (hold, _, _) = Hold::new();
        Hold {
            refuse: true,
            ..hold
        }
    }

    pub(crate) fn refuses(&self) -> bool {
        self.refuse
    }

    pub(crate) fn wait(&self) {
        let _ = self.began.send(());
        let _ = self
            .permit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
    }

    /// [`Hold::wait`], ending early once `cancelled` answers true, as a job's cancel
    /// ends a wait: false then.
    pub(crate) fn wait_unless(&self, cancelled: impl Fn() -> bool) -> bool {
        let _ = self.began.send(());
        let permit = self.permit.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if cancelled() {
                return false;
            }
            match permit.recv_timeout(std::time::Duration::from_millis(5)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => return true,
            }
        }
    }
}

/// A photo's path in a folder of the test's own, emptied first.
#[cfg(test)]
pub fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("apertrust-session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory.join("synthetic.ARW")
}

/// Removes `path`'s folder, trying again for a while should a write still under way,
/// the edit writer's temporary file beside the edit, land in it meanwhile.
#[cfg(test)]
pub fn remove(path: &Path) {
    let folder = path.parent().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => return,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("removing {}: {error}", folder.display()),
        }
    }
}

/// A camera card made in a folder of the test's own: a volume called `name` with
/// `DCIM/100CANON` at its top, taken for a mount point (`apertrust_library::testing::mount`)
/// until it drops, which unmounts it and removes the folder.
#[cfg(test)]
pub struct Card {
    /// The volume's mount point, the folder it is made in.
    pub mount: PathBuf,
    /// A folder of the card's `DCIM`, where its photos are.
    pub photos: PathBuf,
    /// A path in the folder it is made in, `mount`'s parent, which [`remove`] clears.
    anchor: PathBuf,
}

#[cfg(test)]
impl Card {
    /// The card `name`, its folder made under the scratch folder `test`.
    pub fn new(test: &str, name: &str) -> Self {
        let anchor = scratch(test);
        let mount = anchor.parent().expect("a folder").join(name);
        let photos = mount.join("DCIM").join("100CANON");
        std::fs::create_dir_all(&photos).expect("the card's folders");
        apertrust_library::testing::mount(&mount);
        Self {
            mount,
            photos,
            anchor,
        }
    }
}

#[cfg(test)]
impl Drop for Card {
    fn drop(&mut self) {
        apertrust_library::testing::unmount(&self.mount);
        remove(&self.anchor);
    }
}

/// An export's path of `rest` in `folder`, its folders written with `/`: a path reads
/// `\` as an escape, so Windows' own separator would vanish, as in darktable.
#[cfg(test)]
pub fn path_in(folder: &Path, rest: &str) -> String {
    format!("{}/{rest}", folder.to_string_lossy().replace('\\', "/"))
}

/// A darktable sidecar beside `photo` holding the title `title`.
#[cfg(test)]
pub fn darktable_title(photo: &Path, title: &str) {
    let xmp = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF
        xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description
        xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title><rdf:Alt>
        <rdf:li xml:lang="x-default">{title}</rdf:li></rdf:Alt></dc:title>
        </rdf:Description></rdf:RDF></x:xmpmeta>"#
    );
    std::fs::write(apertrust_library::darktable::path_for(photo), xmp).unwrap();
}

/// An `.apxmp` beside `photo` of `copies` copies with no edit, its first titled
/// `title`.
#[cfg(test)]
pub fn sidecar_title(photo: &Path, title: &str, copies: usize) {
    use apertrust_library::clock::{Clock, MachineId};
    use apertrust_library::fields::{self, FieldValue};
    let path = sidecar::path_for(photo);
    let edit = crate::edit::Edit::default();
    let operations = apertrust_operations::OPERATIONS;
    sidecar::write(&path, &edit, operations, &[], "0.4.0").unwrap();
    let xml = std::fs::read_to_string(&path).unwrap();
    let mut file = sidecar::Edits::parse(&xml, 0).unwrap();
    let alt = FieldValue::LangAlt(vec![("x-default".to_owned(), title.to_owned())]);
    let clock = Clock::at(1_000, None, MachineId::UNKNOWN);
    fields::set_in(&mut file.copies[0], "dc:title", Some(alt), clock);
    for number in 1..copies {
        let mut copy = file.copies[0].clone();
        copy.id = format!("{number:08x}");
        copy.number = number.to_string();
        file.copies.push(copy);
    }
    std::fs::write(&path, file.to_xml()).unwrap();
}

/// What each sidecar [`Problem`](sidecar::Problem) is, by name, as the sidecar's and the
/// session's tests name it: a new kind of problem fails to compile here, so it is added to
/// the sidecar's `every_problem_opens_the_edit_for_viewing_only`.
#[cfg(test)]
pub(crate) fn problem_kind(problem: &sidecar::Problem) -> &'static str {
    match problem {
        sidecar::Problem::StepClock { .. } => "step clock",
        sidecar::Problem::VectorClock { .. } => "vector clock",
        sidecar::Problem::TwoNotes { .. } => "two notes",
        sidecar::Problem::ArgumentsWithoutMessage { .. } => "arguments without a message",
        sidecar::Problem::NoteArguments { .. } => "note arguments",
        sidecar::Problem::UnreadableNote { .. } => "unreadable note",
        sidecar::Problem::StepId { .. } => "step id",
        sidecar::Problem::Batch { .. } => "batch",
        sidecar::Problem::Source { .. } => "source",
        sidecar::Problem::End { .. } => "end",
        sidecar::Problem::UnknownField { .. } => "unknown field",
        sidecar::Problem::DuplicateStep { .. } => "duplicate step",
        sidecar::Problem::ClockPastVector { .. } => "clock past vector",
        sidecar::Problem::AppliedStyle { .. } => "applied style",
        sidecar::Problem::Field { .. } => "field",
    }
}

/// The tests' GPU, hardware or software.
#[cfg(test)]
pub(crate) fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// A quarter turn clockwise, as Orientation's button turns the photo, for the session's
/// tests that need a turned photo.
#[cfg(test)]
pub(crate) fn quarter_turn() -> crate::session::Command {
    let bits =
        apertrust_tools::processing::orientation::turn("rotate_90_clockwise", 0).expect("a turn");
    crate::session::Command::SetControl {
        tool: apertrust_tools::processing::orientation::ORIENTATION.to_owned(),
        control: apertrust_tools::processing::orientation::TRANSFORM.to_owned(),
        value: crate::session::ControlValue::Choice(u32::from(bits) + 1),
        done: true,
    }
}
