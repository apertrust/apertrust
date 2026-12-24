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

//! What the tests of several crates share, behind the `testing` feature: [`gpu_lock`], and
//! the file system's cases a test makes the same way on every platform (decision 164):
//! permission bits set and read ([`set_mode`], [`mode`]), a symbolic link ([`symlink`]), a
//! name that is not text ([`not_text`]), a file hidden by the system's flag ([`hide`]),
//! folders deep enough for a path past Windows' 260 characters ([`deep_folder`]), and
//! where a program finds its home and the person's folders ([`HOME_VARIABLE`],
//! [`FOLDERS_FOLLOW_HOME`]). Each says where the platform cannot make its case, so a test
//! tells what it expects there with no platform cfg of its own.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use crate::platform;

/// The lock a test holds while it makes a GPU instance, lists its adapters and opens a
/// device, one process-wide for every crate's: the engine's `GpuContext::new` and the
/// design system's `testing::harness` take it, both in the app's tests. Tests run on
/// several threads at once, and Vulkan's loader crashed where two threads made instances
/// together, or where one listed a new instance's adapters, which unloads the drivers that
/// found no device, while another called into the loader. A plain lock, holding nothing of
/// the GPU.
pub fn gpu_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives `path`, a file or a folder, the permission bits `mode`, and says whether what they
/// take away from its owner, reading or writing, is refused now. False where it is not: for
/// a process that passes the bits, as root does, and on Windows, which keeps none, so a
/// test of a refusal has nothing to test. `mode` 0o755 or 0o644 gives the usual ones back.
///
/// # Panics
///
/// Where the bits cannot be set on a system that keeps them.
pub fn set_mode(path: &Path, mode: u32) -> bool {
    match platform::set_mode(path, mode) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::Unsupported => return false,
        Err(error) => panic!("mode {mode:o} for {}: {error}", path.display()),
    }
    let (no_reads, no_writes) = (mode & 0o400 == 0, mode & 0o200 == 0);
    let (read, written) = if path.is_dir() {
        let probe = path.join(".apertrust-mode-probe");
        let written = File::create(&probe).is_ok();
        if written {
            let _ = fs::remove_file(&probe);
        }
        (fs::read_dir(path).is_ok(), written)
    } else {
        let write = OpenOptions::new().write(true).open(path);
        (File::open(path).is_ok(), write.is_ok())
    };
    !(no_reads && read) && !(no_writes && written)
}

/// The read, write and execute bits of `path`, links followed; None on Windows, which
/// keeps none.
///
/// # Panics
///
/// Where `path` cannot be read.
pub fn mode(path: &Path) -> Option<u32> {
    platform::mode(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A symbolic link to `original` at `link`, to a folder or a file as `original` is one; on
/// Windows only with Developer Mode on or as an administrator.
///
/// # Errors
///
/// Where the link cannot be made.
pub fn symlink(original: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    platform::symlink(original.as_ref(), link.as_ref())
}

/// Whether this process can make symbolic links: on Unix always, on Windows only with
/// Developer Mode on or as an administrator. Where it cannot, a test of links has nothing
/// to test.
///
/// # Panics
///
/// Where a link fails for another reason than the rights it needs.
pub fn links_allowed() -> bool {
    static ALLOWED: OnceLock<bool> = OnceLock::new();
    *ALLOWED.get_or_init(|| {
        let probe = std::env::temp_dir().join(format!("apertrust-link-probe-{}", process::id()));
        match platform::symlink(Path::new("nowhere"), &probe) {
            Ok(()) => {
                let _ = fs::remove_file(&probe);
                true
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => false,
            Err(error) => panic!("a link at {}: {error}", probe.display()),
        }
    })
}

/// A name that is not text, as the system keeps names: `before`, one unit no text holds,
/// a byte on Unix and a lone surrogate on Windows, and `after`. Read lossily, that unit is
/// U+FFFD. macOS's APFS refuses such a name on disk.
pub fn not_text(before: &str, after: &str) -> OsString {
    platform::not_text(before, after)
}

/// Hides `path` as the system's file manager reads it, by Finder's `hidden` flag on macOS
/// and the hidden attribute on Windows; true where it did. False, and nothing done, where
/// the system has no such flag, as on Linux, where a dot name alone hides a file.
///
/// # Errors
///
/// Where the flag cannot be set.
pub fn hide(path: &Path) -> io::Result<bool> {
    platform::hide(path)
}

/// Makes folders under `root`, one in another, until the last's path is more than `length`
/// characters, and returns it: a path past the 260 characters Windows takes without its
/// `\\?\` prefix, which std's own calls add and other calls may not.
///
/// # Panics
///
/// Where the folders cannot be made.
pub fn deep_folder(root: &Path, length: usize) -> PathBuf {
    let mut folder = root.to_owned();
    while folder.as_os_str().len() <= length {
        folder.push("a-folder-deep-in-folders-for-a-long-path");
    }
    fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    folder
}

/// The variable that names a program's home folder, which [`crate::fs::home_dir`] and a
/// leading `~` read: `HOME`, or `USERPROFILE` on Windows. A test gives a program a home of
/// its own through it.
pub const HOME_VARIABLE: &str = platform::HOME_VARIABLE;

/// Whether the person's folders, Pictures and the platform's folders for settings and
/// caches, follow `HOME` (and the XDG variables on Linux), so a test can give a program
/// folders of its own: not on Windows, whose Known Folders no variable moves.
pub const FOLDERS_FOLLOW_HOME: bool = platform::FOLDERS_FOLLOW_HOME;
