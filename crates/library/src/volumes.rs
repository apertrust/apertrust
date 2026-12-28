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

//! The volumes mounted, for Import's Source and its preview (decision 85): the cards and
//! drives a person imports from, each by the name the system's file manager shows, and a
//! path's volume with its free space.
//!
//! The mounts come from `sysinfo`'s disk part ([`mounts`]); what is told of them is pure
//! and tested on every system against the mounts each system reports ([`shown`], [`name`],
//! [`volume_for`]): the system's own volumes, the boot volume and its system parts,
//! recovery, snapshots and virtual file systems, are left out. The boot volume's folders
//! are Pictures and Home in Import's Places. A card is the card rule's
//! ([`crate::import::source::card_at`]); which cards came in or went between two reads is
//! [`card_changes`]'s, pure too. Nothing is written on any volume.
//!
//! A network share can stop answering: a hard NFS or CIFS mount whose server is down blocks
//! every call into it, forever. On Linux `sysinfo` leaves those mounts out, as it would
//! ask them for their space as it lists them; they are read here from the system's mount
//! table ([`network_mounts`]) and asked after the local volumes, each on a thread of its
//! own with a bound (`bounded`), so a share that does not answer is left out of this
//! read and a card is shown at once. A path's free space on one ([`free_space`]) is asked
//! the same way, unknown where the share does not answer in time. On macOS and Windows
//! `sysinfo` asks every volume it lists, a share among them, so the whole list
//! ([`mounts`]) is read that way too: where it does not come in time it is not read, no
//! free space is told and Import's Source lists no volume, and the card watch keeps the
//! cards it knows until a read comes. Only work past the wait is taken for hung and not
//! started again; another call's work still running for less, merely slow so far, holds
//! no call back, so a read in progress never leaves another caller without the volumes.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use apertrust_base::settings::Platform;
use serde::{Deserialize, Serialize};

/// A volume a person would import from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volume {
    /// Its name as the system's file manager shows it: its label, such as `EOS_DIGITAL`.
    pub name: String,
    pub mount_point: PathBuf,
    /// Whether it holds a `DCIM` folder at its top ([`crate::import::source::card_at`]).
    pub card: bool,
    /// Whether the system takes it for removable, a card in a reader or a USB drive.
    pub removable: bool,
    /// Its free and its whole space, in bytes.
    pub available: u64,
    pub total: u64,
    /// Its identity as the system gives it ([`Mount::id`]), which tells two cards of one
    /// name and size apart; `None` where the system gives none.
    #[serde(default)]
    pub id: Option<u64>,
}

/// A path's volume and its free space, for Import's preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeSpace {
    /// The volume's name, as [`Volume::name`].
    pub volume: String,
    /// Its free and its whole space, in bytes.
    pub available: u64,
    pub total: u64,
}

/// A mount as the system reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// The name the system gives it: the volume's label on macOS and Windows, the device's
    /// on Linux.
    pub name: String,
    pub mount_point: PathBuf,
    /// Its file system's name, as the system reports it (`apfs`, `ext4`, `NTFS`).
    pub file_system: String,
    pub removable: bool,
    /// Its free and its whole space, in bytes; 0 for a network mount until [`volumes`] has
    /// asked it.
    pub available: u64,
    pub total: u64,
    /// Its identity, `sysinfo`'s: the volume's serial number on Windows, its file system's
    /// device number elsewhere, which a card put in the reader another had just left may
    /// be given again. `None` where the system gives none.
    pub id: Option<u64>,
}

/// The systems whose mounts are told apart, each by its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    MacOs,
    Linux,
    Windows,
}

impl System {
    /// The system this build runs on; Linux's rules on Android.
    pub const THIS: System = match Platform::THIS {
        Platform::Mac => System::MacOs,
        Platform::Windows => System::Windows,
        Platform::Linux | Platform::Android => System::Linux,
    };

    /// The mount point of the volume the system starts from, never a drive Import lists:
    /// `/` on macOS and Linux, and on Windows the top of its [`system_drive`].
    pub fn boot(self) -> PathBuf {
        match self {
            System::MacOs | System::Linux => PathBuf::from("/"),
            System::Windows => PathBuf::from(format!("{}\\", system_drive())),
        }
    }
}

/// The drive that holds Windows, `%SystemDrive%`, `C:` where it is not set.
pub fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned())
}

/// File systems that hold no one's files: the kernel's own, memory, snapshots and the
/// automounter's.
const VIRTUAL: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fusectl",
    "fuse.portal",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "nullfs",
    "overlay",
    "proc",
    "pstore",
    "ramfs",
    "securityfs",
    "squashfs",
    "sysfs",
    "tmpfs",
    "tracefs",
    "fuse.gvfsd-fuse",
];

/// The file systems of network mounts that block every call into them where their server
/// does not answer.
const NETWORK: &[&str] = &["cifs", "nfs", "nfs4"];

/// How long one read of the volumes waits for the system's list and for the network mounts
/// it asks.
const NETWORK_WAIT: Duration = Duration::from_secs(2);

/// The key the system's list of the volumes is read by in [`RUNNING`]: a relative path, so
/// never a mount point.
const LIST: &str = "the volumes' list";

/// The system's own folders at the top of a Linux file system, a mount under which is the
/// system's: boot and EFI partitions, snaps, run-time and virtual file systems.
const LINUX_SYSTEM: &[&str] = &[
    "boot", "dev", "efi", "etc", "home", "nix", "opt", "proc", "root", "run", "snap", "sys", "tmp",
    "usr", "var",
];

/// Whether a person would import from `mount` on `system`, whose boot volume is mounted
/// at `boot` ([`System::boot`]): not a virtual file system nor the boot volume, and on
/// macOS one under `/Volumes`, a Time Machine snapshot left out; on Linux one outside the
/// system's own folders, removable media under `/run/media` and `/media` among them; on
/// Windows a drive or a volume mounted in a folder.
pub fn shown(mount: &Mount, system: System, boot: &Path) -> bool {
    if VIRTUAL.contains(&mount.file_system.as_str()) {
        return false;
    }
    let point = &mount.mount_point;
    let is_boot = match system {
        // A drive's letter is either case.
        System::Windows => point.as_os_str().eq_ignore_ascii_case(boot),
        System::MacOs | System::Linux => point == boot,
    };
    if is_boot {
        return false;
    }
    match system {
        System::MacOs => {
            point.parent() == Some(Path::new("/Volumes"))
                && !(point.file_name()).is_some_and(|name| {
                    name.to_string_lossy().starts_with("com.apple.")
                        || name.to_string_lossy().starts_with(".timemachine")
                })
        }
        System::Linux => {
            let mut parts = point.components().skip(1).map(Component::as_os_str);
            match parts.next() {
                None => false,
                Some(top) if top == OsStr::new("run") => {
                    parts.next() == Some(OsStr::new("media")) && parts.next().is_some()
                }
                Some(top) => !LINUX_SYSTEM.iter().any(|system| top == OsStr::new(system)),
            }
        }
        System::Windows => !point.as_os_str().is_empty(),
    }
}

/// The name the system's file manager shows `mount` by on `system`: its label; on Linux,
/// where the system gives the device's name, and for a volume with no label, the mount
/// point's last part, which the desktop's automounter names by the label: a Windows drive's
/// letter, `D:`, and `/` for the root. Told from the mount point's text, so each system's
/// are tested on every system.
pub fn name(mount: &Mount, system: System) -> String {
    if system != System::Linux && !mount.name.is_empty() {
        return mount.name.clone();
    }
    let point = mount.mount_point.to_string_lossy();
    let separator = |c: char| c == '/' || (system == System::Windows && c == '\\');
    let last = point.split(separator).rfind(|part| !part.is_empty());
    last.map_or_else(|| point.clone().into_owned(), str::to_owned)
}

/// The mount `path` lies on: the one whose mount point is its longest prefix, by whole
/// parts of the path.
pub fn volume_for<'a>(path: &Path, mounts: &'a [Mount]) -> Option<&'a Mount> {
    (mounts.iter())
        .filter(|mount| path.starts_with(&mount.mount_point))
        .max_by_key(|mount| mount.mount_point.components().count())
}

/// The mounts the system reports, through `sysinfo`'s disk part, and on Linux the network
/// mounts of its mount table ([`network_mounts`]), whose space is not asked yet; none where
/// it cannot list them, which is logged. A blocking call: the list is read on a thread of
/// its own (`bounded`) and waited for `NETWORK_WAIT` at most: `None`, not read, where it
/// does not come in time or an earlier read has run past the wait without answering,
/// which is logged once while it still has not come.
pub fn mounts() -> Option<Vec<Mount>> {
    mounts_waiting(NETWORK_WAIT)
}

/// [`mounts`], waiting `wait` for the system's list.
fn mounts_waiting(wait: Duration) -> Option<Vec<Mount>> {
    list_waiting(Path::new(LIST), listed, wait)
}

/// The mounts `list` gives, the system's ([`listed`]) or a test's own in its place, read
/// as [`mounts`] reads them, by `key` in [`RUNNING`] ([`LIST`] for the system's), waiting
/// `wait`.
fn list_waiting(key: &Path, list: fn() -> Vec<Mount>, wait: Duration) -> Option<Vec<Mount>> {
    let still = hung(
        &RUNNING.lock().unwrap_or_else(PoisonError::into_inner),
        key,
        wait,
    );
    let work: Work<Vec<Mount>> = Box::new(list);
    let listed = bounded(vec![(key.to_owned(), work)], wait).pop().flatten();
    if listed.is_none() && !still {
        tracing::warn!("the volumes did not answer within {wait:?}: not read");
    }
    listed
}

/// The mounts the system reports, as [`mounts`] tells them. A blocking call that never
/// returns where a share does not answer on macOS and Windows, where `sysinfo` asks each
/// mount for its space as it lists them: made by [`bounded`].
fn listed() -> Vec<Mount> {
    let disks = match sysinfo::Disks::new_with_refreshed_list() {
        Ok(disks) => disks,
        Err(error) => {
            tracing::warn!("the volumes cannot be listed: {error}");
            return Vec::new();
        }
    };
    let mut mounts: Vec<Mount> = (disks.iter())
        .map(|disk| Mount {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_owned(),
            file_system: disk.file_system().to_string_lossy().into_owned(),
            removable: disk.is_removable(),
            available: disk.available_space(),
            total: disk.total_space(),
            id: disk.id(),
        })
        .collect();
    match apertrust_base::fs::mount_table() {
        Some(Ok(table)) => mounts.extend(network_mounts(&table)),
        Some(Err(error)) => tracing::warn!("the network mounts cannot be listed: {error}"),
        None => {}
    }
    mounts
}

/// The network mounts (`NETWORK`) of a Linux mount table, `/proc/self/mountinfo`'s text,
/// in its order, with no space asked: a mount's line is its numbers, its root, its mount
/// point (a space, tab, newline or backslash in it written as the octal `\040`, `\011`,
/// `\012`, `\134`), its options, then ` - `, its file system and its source.
pub fn network_mounts(table: &str) -> Vec<Mount> {
    (table.lines())
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            let mut after = after.split(' ');
            let (file_system, source) = (after.next()?, after.next()?);
            if !NETWORK.contains(&file_system) {
                return None;
            }
            Some(Mount {
                name: unescaped(source),
                mount_point: PathBuf::from(unescaped(before.split(' ').nth(4)?)),
                file_system: file_system.to_owned(),
                removable: false,
                available: 0,
                total: 0,
                id: None,
            })
        })
        .collect()
}

/// `text` with the octal escapes `\nnn` of the mount table read.
fn unescaped(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((&byte, after)) = rest.split_first() {
        let octal = (byte == b'\\')
            .then(|| rest.get(1..4))
            .flatten()
            .and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        if let Some(byte) = octal {
            bytes.push(byte);
            rest = &rest[4..];
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether `mount` is a network mount ([`NETWORK`]).
fn is_network(mount: &Mount) -> bool {
    NETWORK.contains(&mount.file_system.as_str())
}

/// `mount` with its space and identity asked of the system, as `sysinfo` asks a local
/// one's, where the system's list has not ([`apertrust_base::fs::ask_mount`]: on Linux). A
/// blocking call that never returns where the share does not answer: made by [`bounded`].
/// What it cannot ask is left as it is.
fn asked(mut mount: Mount) -> Mount {
    #[cfg(test)]
    crate::listing::stall::wait(&mount.mount_point);
    let facts = apertrust_base::fs::ask_mount(&mount.mount_point);
    if let Some(space) = facts.space {
        mount.total = space.total;
        mount.available = space.available;
    }
    if let Some(device) = facts.device {
        mount.id = Some(device);
    }
    mount
}

/// The work [`bounded`] has running, each by its mount point, or the key it is asked by,
/// and when it began: a share that does not answer holds one thread once it is past the
/// wait, however often it is asked.
static RUNNING: Mutex<Vec<(PathBuf, Instant)>> = Mutex::new(Vec::new());

/// Whether `running` holds work for `point` that has run `wait` or longer, so is taken for
/// hung by a call waiting `wait`.
fn hung(running: &[(PathBuf, Instant)], point: &Path, wait: Duration) -> bool {
    (running.iter()).any(|(at, began)| at == point && began.elapsed() >= wait)
}

/// Takes its work off [`RUNNING`] as it is dropped, a panic included.
struct Running(PathBuf, Instant);

impl Drop for Running {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        let own = (running.iter()).position(|(at, began)| *at == self.0 && *began == self.1);
        if let Some(own) = own {
            running.swap_remove(own);
        }
    }
}

/// What [`bounded`] runs for a mount point.
type Work<T> = Box<dyn FnOnce() -> T + Send>;

/// Runs each of `works`, a mount point and what to ask of it, on a thread of its own, all
/// at once, and waits `wait` for them all together: each answer in the order of `works`,
/// none for one that did not come in time, which goes on running on its thread, or whose
/// mount point has work running from an earlier call for `wait` or longer, hung, which is
/// not started again. Earlier work running for less holds no call back: it is started
/// again beside it.
fn bounded<T: Send + 'static>(works: Vec<(PathBuf, Work<T>)>, wait: Duration) -> Vec<Option<T>> {
    let deadline = Instant::now() + wait;
    let started: Vec<Option<mpsc::Receiver<T>>> = works
        .into_iter()
        .map(|(point, work)| {
            let began = Instant::now();
            {
                let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
                if hung(&running, &point, wait) {
                    tracing::debug!("{}: still not answering", point.display());
                    return None;
                }
                running.push((point.clone(), began));
            }
            let (sent, answer) = mpsc::sync_channel(1);
            let running = Running(point.clone(), began);
            let spawned = thread::Builder::new()
                .name("volume".to_owned())
                .spawn(move || {
                    let _running = running;
                    let _ = sent.send(work());
                });
            if let Err(error) = spawned {
                tracing::warn!("{}: cannot be asked: {error}", point.display());
                return None;
            }
            Some(answer)
        })
        .collect();
    started
        .into_iter()
        .map(|answer| {
            let left = deadline.saturating_duration_since(Instant::now());
            answer?.recv_timeout(left).ok()
        })
        .collect()
}

/// The volumes a person would import from among `mounts` on `system`, in the order the
/// system lists them, each told a card or not; a mount point that cannot be read is left
/// out and logged. A blocking call: it looks at each volume's top, the local ones first,
/// then the network mounts, all at once and for `NETWORK_WAIT` at most; one that does not
/// answer in time is left out of this read.
pub fn volumes(mounts: &[Mount], system: System) -> Vec<Volume> {
    volumes_waiting(mounts, system, NETWORK_WAIT)
}

/// [`volumes`], waiting `wait` for the network mounts.
fn volumes_waiting(mounts: &[Mount], system: System, wait: Duration) -> Vec<Volume> {
    let boot = system.boot();
    let shown: Vec<&Mount> = (mounts.iter())
        .filter(|mount| shown(mount, system, &boot))
        .collect();
    let local: Vec<Option<Volume>> = (shown.iter())
        .map(|mount| {
            if is_network(mount) {
                None
            } else {
                volume_of(mount, system)
            }
        })
        .collect();
    let works = (shown.iter())
        .filter(|mount| is_network(mount))
        .map(|mount| {
            let mount = Mount::clone(mount);
            let point = mount.mount_point.clone();
            let work: Work<Option<Volume>> = Box::new(move || volume_of(&asked(mount), system));
            (point, work)
        })
        .collect();
    let mut network = bounded(works, wait).into_iter();
    (shown.iter().zip(local))
        .filter_map(|(mount, volume)| {
            if is_network(mount) {
                network.next().flatten().flatten()
            } else {
                volume
            }
        })
        .collect()
}

/// `mount` as a volume: none, logged, where its mount point cannot be read.
fn volume_of(mount: &Mount, system: System) -> Option<Volume> {
    if let Err(error) = fs::metadata(&mount.mount_point) {
        let point = mount.mount_point.display();
        tracing::warn!("{point}: left out of the volumes, cannot be read: {error}");
        return None;
    }
    Some(Volume {
        name: name(mount, system),
        mount_point: mount.mount_point.clone(),
        card: crate::import::source::card_at(&mount.mount_point, &mount.mount_point).is_some(),
        removable: mount.removable,
        available: mount.available,
        total: mount.total,
        id: mount.id,
    })
}

/// What changed among the cards between two reads of the volumes (decision 85, A card
/// coming in): the cards come in, and the mount points of those gone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardChanges {
    pub came: Vec<Volume>,
    pub gone: Vec<PathBuf>,
}

impl CardChanges {
    /// Whether no card came or went.
    pub fn is_empty(&self) -> bool {
        self.came.is_empty() && self.gone.is_empty()
    }
}

/// The cards of `now` not among `before`, and the mount points of those of `before` no
/// longer among `now`, each in its list's order; a volume that is no card
/// ([`Volume::card`]) is left out of both. A card is the same one while its mount point,
/// its name, its size and its identity ([`Volume::id`]) are: another card put in at the
/// same mount point between two reads is one gone and one come in.
pub fn card_changes(before: &[Volume], now: &[Volume]) -> CardChanges {
    let same = |a: &Volume, b: &Volume| {
        a.mount_point == b.mount_point && a.name == b.name && a.total == b.total && a.id == b.id
    };
    let (before, now) = (
        before.iter().filter(|volume| volume.card),
        now.iter().filter(|volume| volume.card),
    );
    CardChanges {
        came: (now.clone())
            .filter(|card| !before.clone().any(|was| same(was, card)))
            .cloned()
            .collect(),
        gone: before
            .filter(|was| !now.clone().any(|card| same(was, card)))
            .map(|was| was.mount_point.clone())
            .collect(),
    }
}

/// The free space of the volume `path` lies on ([`volume_for`]) among the system's mounts,
/// and the volume's name; `None` where no mount holds it or the mounts cannot be read. A
/// blocking call: the system's list ([`mounts`]) and a network mount's space are each asked
/// on a thread of their own (`bounded`), waited for `NETWORK_WAIT` at most together, and
/// `None` where they do not answer in time.
pub fn free_space(path: &Path) -> Option<FreeSpace> {
    free_space_waiting(path, NETWORK_WAIT, mounts_waiting)
}

/// [`free_space`], waiting `wait` for the list `mounts` reads in that time, the system's
/// ([`mounts_waiting`]) or a test's own, and the network mount together.
fn free_space_waiting(
    path: &Path,
    wait: Duration,
    mounts: impl FnOnce(Duration) -> Option<Vec<Mount>>,
) -> Option<FreeSpace> {
    let deadline = Instant::now() + wait;
    let mounts = mounts(wait)?;
    free_space_among(
        path,
        &mounts,
        deadline.saturating_duration_since(Instant::now()),
    )
}

/// [`free_space`] among `mounts`, waiting `wait` for a network mount.
fn free_space_among(path: &Path, mounts: &[Mount], wait: Duration) -> Option<FreeSpace> {
    let mount = volume_for(path, mounts)?;
    // A network mount's space is asked only where the path lies on it.
    let mount = &if is_network(mount) {
        let (point, mount) = (mount.mount_point.clone(), mount.clone());
        let work: Work<Mount> = Box::new(move || asked(mount));
        bounded(vec![(point, work)], wait).pop().flatten()?
    } else {
        mount.clone()
    };
    Some(FreeSpace {
        volume: name(mount, System::THIS),
        available: mount.available,
        total: mount.total,
    })
}

/// The file systems of network mounts beside [`NETWORK`] that a destination's ask takes
/// for one ([`ask_folder`]): macOS's SMB, AFP and WebDAV shares, which block as NFS does
/// where their server does not answer. Only the destination's ask reads them; the volumes'
/// read and free space keep to [`NETWORK`].
const DESTINATION_NETWORK: &[&str] = &["smbfs", "afpfs", "webdav"];

/// What `work` answers of `folder`, a destination, among `mounts`, the system's
/// ([`mounts`]) or `None` where they could not be read in time. Where `folder` lies on a
/// mount known to be local, one found among `mounts` ([`volume_for`]) whose file system is
/// no network one (CIFS and NFS, and macOS's SMB, AFP and WebDAV shares), it is asked here
/// and now, however long it takes, as a disk waking from sleep does. Anywhere else, on a
/// network mount, on no mount found, as a Windows share the system may not list, or with
/// the mounts unknown, it is asked as a network mount's space is ([`free_space`]): on a
/// thread of its own and waited for 2 s at most, `None` where it does not answer in time or
/// an earlier ask of the same folder has run past the wait without answering, which is not
/// started again. The asks running are kept by `destination:` and the folder, a relative
/// path, so never a mount point or the volumes' list's key.
pub fn ask_folder<T: Send + 'static>(
    folder: &Path,
    mounts: Option<&[Mount]>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    ask_folder_waiting(folder, mounts, NETWORK_WAIT, work)
}

/// [`ask_folder`], waiting `wait`.
pub(crate) fn ask_folder_waiting<T: Send + 'static>(
    folder: &Path,
    mounts: Option<&[Mount]>,
    wait: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let network = |mount: &Mount| {
        is_network(mount) || DESTINATION_NETWORK.contains(&mount.file_system.as_str())
    };
    let local =
        mounts.is_some_and(|mounts| volume_for(folder, mounts).is_some_and(|m| !network(m)));
    if local {
        return Some(work());
    }
    let mut key = OsString::from("destination:");
    key.push(folder);
    let work: Work<T> = Box::new(work);
    bounded(vec![(PathBuf::from(key), work)], wait)
        .pop()
        .flatten()
}

#[cfg(test)]
mod tests;
