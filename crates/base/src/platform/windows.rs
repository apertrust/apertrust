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

//! Windows' part of the base's platform module: its attributes, its verbatim paths, the
//! renames it refuses for a moment, `FILE_FLAG_NO_BUFFERING`, a volume's mount point, the
//! platform folder's name, and its processes: their text in UTF-16, `CreateProcess`'s
//! command lines and flags, and File Explorer.

#[cfg(any(feature = "fs", test))]
use std::fs::File;
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
#[cfg(any(feature = "fs", test))]
use std::time::Duration;

#[cfg(any(feature = "fs", test))]
use crate::fs::{MountFacts, Retry};
use crate::settings::Platform;

/// Windows.
pub(crate) const PLATFORM: Platform = Platform::Windows;

/// The system's machine id, through `machine-uid`.
#[cfg(any(feature = "machine", test))]
pub(crate) fn machine_id() -> Result<String, Box<dyn std::error::Error>> {
    machine_uid::get()
}

/// None: the system's list of disks holds every mount.
#[cfg(any(feature = "fs", test))]
pub(crate) fn mount_table() -> Option<io::Result<String>> {
    None
}

/// Nothing: the system's list of disks has asked every mount it gives.
#[cfg(any(feature = "fs", test))]
pub(crate) fn ask_mount(point: &std::path::Path) -> MountFacts {
    let _ = point;
    MountFacts::default()
}

/// Always: a folder's read-only attribute means something else on Windows, so it is not
/// asked.
pub(crate) fn writable(metadata: &fs::Metadata) -> bool {
    let _ = metadata;
    true
}

/// None: Windows gives no device number cheaply, so a folder on another volume is walked
/// as any other.
pub(crate) fn device(path: &Path) -> Option<u64> {
    let _ = path;
    None
}

/// None, as [`device`], with no call.
pub(crate) fn entry_device(entry: &fs::DirEntry) -> Option<u64> {
    let _ = entry;
    None
}

/// The mount point of the volume `path` is on: the nearest folder, walking up from it,
/// that a volume is mounted in, as a card at `C:\Cards\Camera`, else its root, a drive's
/// (`E:\`) or a share's (`\\server\share\`). None for a path with no root.
pub(crate) fn mount_point(path: &Path) -> Option<PathBuf> {
    mount_point_through(path, |folder| fs::read_link(folder).ok())
}

/// [`mount_point`], with `link` reading a folder's link: what a folder a volume is mounted
/// in links to, as std reads the reparse point, is that volume's name ([`names_volume`]).
fn mount_point_through(path: &Path, link: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    use std::path::Component;
    let root: PathBuf = (path.components())
        .take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        .collect();
    if root.as_os_str().is_empty() {
        return None;
    }
    let mounted = (path.ancestors())
        .take_while(|folder| *folder != root)
        .find(|folder| link(folder).is_some_and(|target| names_volume(&target)));
    Some(mounted.map_or(root, Path::to_path_buf))
}

/// Whether a link's target is a volume's own name, `\\?\Volume{GUID}\`, as a folder a
/// volume is mounted in links to; a junction links to another folder instead.
fn names_volume(target: &Path) -> bool {
    let target = target.to_string_lossy();
    let name = (target.strip_prefix(r"\\?\")).or_else(|| target.strip_prefix(r"\??\"));
    name.and_then(|name| name.get(..7))
        .is_some_and(|start| start.eq_ignore_ascii_case("Volume{"))
}

/// NTFS and FAT volumes fold a name's case.
pub(crate) const CASE_INSENSITIVE: bool = true;

/// NTFS and FAT volumes keep a name's Unicode form as it was written.
pub(crate) const FORM_INSENSITIVE: bool = false;

/// `GetFinalPathNameByHandleW`, which `canonicalize` asks, gives a `\\?\` path.
pub(crate) const CANONICAL_IS_VERBATIM: bool = true;

/// The extensions of folders the system's file manager shows as one file: none.
pub(crate) const PACKAGE_EXTENSIONS: &[&str] = &[];

/// `FILE_ATTRIBUTE_HIDDEN` in `winnt.h`.
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;

/// Whether the hidden attribute is set on the folder `entry` names, from the directory
/// listing's own data; a folder whose attributes cannot be read is shown.
pub(crate) fn hidden_by_flag(entry: &fs::DirEntry) -> bool {
    entry
        .metadata()
        .is_ok_and(|meta| meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

/// None: the Mac's file flags are not Windows'.
pub(crate) fn file_flags(metadata: &fs::Metadata) -> Option<u32> {
    let _ = metadata;
    None
}

/// The file's attributes, `dwFileAttributes`.
pub(crate) fn file_attributes(metadata: &fs::Metadata) -> Option<u32> {
    Some(metadata.file_attributes())
}

/// Nothing: a new folder takes its parent's permissions.
pub(crate) fn owner_only(builder: &mut DirBuilder) {
    let _ = builder;
}

/// A copy of `original` at `link`: a symbolic link needs a privilege or developer mode.
pub(crate) fn link_or_copy(original: &Path, link: &Path) -> io::Result<()> {
    fs::copy(original, link).map(|_| ())
}

/// Nothing: Windows has no mode bits to create a file with.
pub(crate) fn create_mode(options: &mut OpenOptions, permissions: &Permissions) {
    let _ = (options, permissions);
}

/// None: a temporary file is made as `tempfile` makes it.
#[cfg(any(feature = "fs", test))]
pub(crate) fn new_file_permissions() -> Option<Permissions> {
    None
}

/// None: Windows has no mode bits for the file that replaces `path` to keep.
#[cfg(any(feature = "fs", test))]
pub(crate) fn replacement_permissions(path: &Path) -> io::Result<Option<Permissions>> {
    let _ = path;
    Ok(None)
}

/// The refusal of a file system that has no exclusive rename and no hard links.
#[cfg(any(feature = "fs", test))]
pub(crate) fn unsupported(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::Unsupported
}

/// `path` made absolute and verbatim, `\\?\C:\…` or `\\?\UNC\server\share\…`; `None` for one
/// that is verbatim already or cannot be made absolute.
#[cfg(any(feature = "fs", test))]
pub(crate) fn verbatim(path: &Path) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Component, Prefix};
    // `absolute` resolves `.`, `..` and `/`, which a verbatim path would take literally.
    let full = std::path::absolute(path).ok()?;
    let Some(Component::Prefix(prefix)) = full.components().next() else {
        return None;
    };
    let wide = full.as_os_str().encode_wide();
    let long: Vec<u16> = match prefix.kind() {
        Prefix::Disk(_) => r"\\?\".encode_utf16().chain(wide).collect(),
        // `\\server\share\…` with its first backslash taken by `UNC`.
        Prefix::UNC(..) => r"\\?\UNC".encode_utf16().chain(wide.skip(1)).collect(),
        _ => return None,
    };
    Some(OsString::from_wide(&long).into())
}

/// Ten more tries 100 ms apart, about a second: an indexer or a virus scanner often holds a
/// file just written for a moment.
#[cfg(any(feature = "fs", test))]
pub(crate) const RENAME_RETRY: Retry = Retry {
    attempts: 10,
    pause: Duration::from_millis(100),
};

/// Has `options` read past the system's buffers: `FILE_FLAG_NO_BUFFERING`, whose reads
/// must be whole sectors into an aligned buffer.
#[cfg(any(feature = "fs", test))]
pub(crate) fn open_unbuffered(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_FLAG_NO_BUFFERING`, from `winbase.h`.
    const NO_BUFFERING: u32 = 0x2000_0000;
    options.custom_flags(NO_BUFFERING);
}

/// Unbuffered, a read shorter than asked is the file's end, and the position after it no
/// longer whole sectors, which the next read would be refused for.
#[cfg(any(feature = "fs", test))]
pub(crate) const SHORT_READ_ENDS: bool = true;

/// The platform folder is named as the app is, `Apertrust`.
#[cfg(any(feature = "folders", test))]
pub(crate) const FOLDER_IN_LOWER_CASE: bool = false;

/// The folder the package keeps its resources in for the executable `exe`, beside its
/// kind's file (`folders::package_resources`): the executable's own, in the installer's
/// folder as in the zip's.
#[cfg(any(feature = "folders", test))]
pub(crate) fn package_resources(exe: &Path) -> Result<PathBuf, &'static str> {
    let folder = exe.parent().ok_or("the program is in no folder")?;
    Ok(folder.to_owned())
}

/// Nothing: the read-back opens the file unbuffered (`open_unbuffered`).
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_writes(file: &File) -> io::Result<()> {
    let _ = file;
    Ok(())
}

/// Nothing: the file was opened unbuffered (`open_unbuffered`).
#[cfg(any(feature = "fs", test))]
pub(crate) fn uncache_reads(file: &File) -> io::Result<()> {
    let _ = file;
    Ok(())
}

/// Puts what was written through `file` on the disk: `FlushFileBuffers`, std's `sync_all`.
#[cfg(any(feature = "fs", test))]
pub(crate) fn sync(file: &File) -> io::Result<()> {
    file.sync_all()
}

/// File Explorer: the folder opened with the file at `path` selected (`/select,`), or the
/// folder at `path` itself.
#[cfg(any(feature = "process", test))]
pub(crate) fn file_manager(path: &Path, select: bool) -> (&'static str, Vec<std::ffi::OsString>) {
    let mut arg = std::ffi::OsString::from(if select { "/select," } else { "" });
    arg.push(path);
    ("explorer", vec![arg])
}

/// Has `command` start its program with no console window of its own: `CREATE_NO_WINDOW`.
#[cfg(any(feature = "process", test))]
pub(crate) fn no_window(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt as _;
    /// `CREATE_NO_WINDOW`, of `CreateProcess`'s creation flags.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

/// `argument`'s UTF-16 units, as `CreateProcess` counts them.
#[cfg(any(feature = "process", test))]
pub(crate) fn argument_length(argument: &std::ffi::OsStr) -> usize {
    use std::os::windows::ffi::OsStrExt as _;
    argument.encode_wide().count()
}

/// `text`'s UTF-16 units, each little-endian.
#[cfg(any(feature = "process", test))]
pub(crate) fn os_bytes(text: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt as _;
    text.encode_wide().flat_map(u16::to_le_bytes).collect()
}

/// The text of `bytes`, UTF-16 units each little-endian: an error for an odd number.
#[cfg(any(feature = "process", test))]
pub(crate) fn os_string(bytes: Vec<u8>) -> io::Result<std::ffi::OsString> {
    use std::os::windows::ffi::OsStringExt as _;
    let (units, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "an odd number of bytes".to_owned(),
        ));
    }
    let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    Ok(std::ffi::OsString::from_wide(&units))
}

/// Explorer starts a program once for each file it opens with it.
#[cfg(any(feature = "process", test))]
pub(crate) const ONE_START_PER_FILE: bool = true;

/// Unsupported: Windows keeps no permission bits, and its read-only attribute does not
/// keep anyone from writing in a folder.
#[cfg(any(feature = "testing", test))]
pub(crate) fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    let _ = (path, mode);
    Err(io::ErrorKind::Unsupported.into())
}

/// None for a file or folder that is there: Windows keeps no permission bits.
#[cfg(any(feature = "testing", test))]
pub(crate) fn mode(path: &Path) -> io::Result<Option<u32>> {
    fs::metadata(path).map(|_| None)
}

/// A symbolic link to `original` at `link`, a folder's or a file's as `original` is one,
/// which needs Developer Mode or an administrator's rights. Without them the error is
/// `PermissionDenied`: Windows says `ERROR_PRIVILEGE_NOT_HELD`, which std leaves
/// uncategorized.
#[cfg(any(feature = "testing", test))]
pub(crate) fn symlink(original: &Path, link: &Path) -> io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    // Its parts joined with `\`, as Windows writes a link's target.
    let original: PathBuf = original.components().collect();
    // A relative target is read from the link's folder, as the link reads it.
    let target = (link.parent()).map_or_else(|| original.clone(), |folder| folder.join(&original));
    let made = if target.is_dir() {
        symlink_dir(original, link)
    } else {
        symlink_file(original, link)
    };
    made.map_err(refused_link)
}

/// `ERROR_PRIVILEGE_NOT_HELD`, the error Windows gives a link made without the right to.
#[cfg(any(feature = "testing", test))]
const PRIVILEGE_NOT_HELD: i32 = 1314;

/// `error` as `PermissionDenied` where it is Windows' refusal of a link for want of the
/// right to make one.
#[cfg(any(feature = "testing", test))]
fn refused_link(error: io::Error) -> io::Error {
    if error.raw_os_error() == Some(PRIVILEGE_NOT_HELD) {
        io::Error::new(io::ErrorKind::PermissionDenied, error)
    } else {
        error
    }
}

/// `before`, a lone surrogate, which no text holds, and `after`, in UTF-16 as Windows
/// keeps names.
#[cfg(any(feature = "testing", test))]
pub(crate) fn not_text(before: &str, after: &str) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt as _;
    /// A high surrogate with no low one after it.
    const LONE_SURROGATE: u16 = 0xd800;
    let units: Vec<u16> = (before.encode_utf16())
        .chain([LONE_SURROGATE])
        .chain(after.encode_utf16())
        .collect();
    std::ffi::OsString::from_wide(&units)
}

/// Gives `path` the hidden attribute, which File Explorer hides by, with `attrib`, and
/// reads it back: `attrib` answers "File not found" to a verbatim path (`\\?\C:\…`, as
/// `canonicalize` gives) and still exits 0, so it is given the path without the prefix.
#[cfg(any(feature = "testing", test))]
pub(crate) fn hide(path: &Path) -> io::Result<bool> {
    let hidden = std::process::Command::new("attrib")
        .arg("+h")
        .arg(without_verbatim_prefix(path))
        .status()?;
    if !hidden.success() {
        return Err(io::Error::other(format!("attrib +h: {hidden}")));
    }
    if fs::symlink_metadata(path)?.file_attributes() & FILE_ATTRIBUTE_HIDDEN == 0 {
        return Err(io::Error::other(format!(
            "attrib +h left {} shown",
            path.display()
        )));
    }
    Ok(true)
}

/// `path` with a verbatim disk or UNC prefix written as a plain one, `\\?\C:\…` as `C:\…`
/// and `\\?\UNC\server\share\…` as `\\server\share\…`, for a program that takes only
/// those; any other path as it is.
#[cfg(any(feature = "testing", test))]
fn without_verbatim_prefix(path: &Path) -> PathBuf {
    use std::path::{Component, Prefix};
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let plain = match prefix.kind() {
        Prefix::VerbatimDisk(disk) => format!("{}:", char::from(disk)),
        Prefix::VerbatimUNC(server, share) => {
            format!(r"\\{}\{}", server.display(), share.display())
        }
        _ => return path.to_path_buf(),
    };
    // The rest starts at the root, which `join` puts after the prefix.
    PathBuf::from(plain).join(components.as_path())
}

/// The variable that names a program's home folder, which `std::env::home_dir` reads.
#[cfg(any(feature = "testing", test))]
pub(crate) const HOME_VARIABLE: &str = "USERPROFILE";

/// The person's folders, Pictures and the platform's folders for settings and caches, are
/// the system's Known Folders, which no variable moves.
#[cfg(any(feature = "testing", test))]
pub(crate) const FOLDERS_FOLLOW_HOME: bool = false;

/// Windows may refuse to rename over a file another thread has open, or to open one it
/// removes, for as long as it is open, which is why a rename is tried again.
#[cfg(test)]
pub(crate) const BUSY_FILES_REFUSED: bool = true;

/// The error std gives where a file system has no exclusive rename.
#[cfg(test)]
pub(crate) fn unsupported_error() -> io::Error {
    io::ErrorKind::Unsupported.into()
}

/// A development build's platform folder, as `directories` names it here.
#[cfg(test)]
pub(crate) const NIGHTLY_FOLDER: &str = "Apertrust Nightly";

/// The end of the stable build's cache folder, where `directories` puts it.
#[cfg(test)]
pub(crate) const CACHE_ENDS: &str = r"Apertrust\cache";

#[cfg(test)]
mod tests;
