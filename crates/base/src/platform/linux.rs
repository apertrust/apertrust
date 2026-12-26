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

//! Linux's part of the base's platform module: what it shares with Android
//! (`linux_kernel.rs`), its name, the network mounts of its mount table, asked with
//! `statvfs`, and its machine id.

#[cfg(any(feature = "fs", test))]
use std::fs;
#[cfg(any(feature = "fs", test))]
use std::io;

pub(crate) use super::linux_kernel::*;
#[cfg(any(feature = "fs", test))]
use crate::fs::{MountFacts, Space};
use crate::settings::Platform;

/// Linux.
pub(crate) const PLATFORM: Platform = Platform::Linux;

/// The system's machine id, through `machine-uid`.
#[cfg(any(feature = "machine", test))]
pub(crate) fn machine_id() -> Result<String, Box<dyn std::error::Error>> {
    machine_uid::get()
}

/// The folder the package keeps its resources in for the executable `exe`, beside its
/// kind's file (`folders::package_resources`): `share/<name>/` of the prefix whose `bin`
/// holds it, `<name>` the package's, the app's executable name (the CLI's and the MCP
/// server's less their `-cli` or `-mcp`), as the AppImage's `usr/`, the `.deb`'s and the
/// `.rpm`'s `/usr`, the tarball's prefix and the snap's are laid out. The tarball's
/// installer puts `share/` in `XDG_DATA_HOME` where that is another folder
/// (`tools/install.sh`, `data_dir`), with its binaries in `~/.local/bin`, so for an
/// executable there its `<name>/` is taken where the prefix's holds no kind's file and it
/// holds one. Any other executable, a build or a test's, never reaches an installed
/// tarball's folder.
#[cfg(any(feature = "folders", test))]
pub(crate) fn package_resources(exe: &std::path::Path) -> Result<std::path::PathBuf, &'static str> {
    let data_home = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from);
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    resources_for(exe, data_home.as_deref(), home.as_deref())
}

/// [`package_resources`] with `XDG_DATA_HOME`'s value, `data_home`, read only where it is
/// an absolute path, as the installer and the XDG specification read it, and the home
/// folder, `home`, whose `.local/bin` the installer puts the binaries in, compared with
/// the executable's folder after links are resolved, as the installer resolves it.
#[cfg(any(feature = "folders", test))]
fn resources_for(
    exe: &std::path::Path,
    data_home: Option<&std::path::Path>,
    home: Option<&std::path::Path>,
) -> Result<std::path::PathBuf, &'static str> {
    let folder = exe.parent().ok_or("the program is in no folder")?;
    let name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the program's path has no name")?;
    let package = ["-cli", "-mcp"]
        .iter()
        .find_map(|tool| name.strip_suffix(tool))
        .unwrap_or(name);
    let prefix = folder.join("../share").join(package);
    let kind = crate::folders::PACKAGE_KIND;
    let resolved = |path: &std::path::Path| std::fs::canonicalize(path).ok();
    let installed_bin = home
        .and_then(|home| resolved(&home.join(".local/bin")))
        .is_some_and(|bin| resolved(folder) == Some(bin));
    let installed = data_home
        .filter(|data| installed_bin && data.is_absolute())
        .map(|data| data.join(package))
        .filter(|there| !prefix.join(kind).is_file() && there.join(kind).is_file());
    Ok(installed.unwrap_or(prefix))
}

/// `/proc/self/mountinfo`, read: the network mounts `sysinfo`'s list leaves out.
#[cfg(any(feature = "fs", test))]
pub(crate) fn mount_table() -> Option<io::Result<String>> {
    Some(fs::read_to_string("/proc/self/mountinfo"))
}

/// `statvfs` of `point`, its fragment size times its blocks and its blocks free to anyone,
/// and its device, each where it can be read.
#[cfg(any(feature = "fs", test))]
pub(crate) fn ask_mount(point: &std::path::Path) -> MountFacts {
    let space = rustix::fs::statvfs(point).ok().map(|stat| Space {
        total: stat.f_frsize.saturating_mul(stat.f_blocks),
        available: stat.f_frsize.saturating_mul(stat.f_bavail),
    });
    MountFacts {
        space,
        device: device(point),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_package_s_resources_are_in_the_prefix_s_share_folder() {
        // The app, the CLI and the MCP server of each package find the same folder.
        for (exe, package) in [
            ("apertrust", "apertrust"),
            ("apertrust-cli", "apertrust"),
            ("apertrust-mcp", "apertrust"),
            ("apertrust-nightly", "apertrust-nightly"),
            ("apertrust-nightly-cli", "apertrust-nightly"),
            ("apertrust-nightly-mcp", "apertrust-nightly"),
        ] {
            let exe = Path::new("/x/bin").join(exe);
            let folder = super::resources_for(&exe, None, None).unwrap();
            assert!(
                folder.ends_with(Path::new("bin/../share").join(package)),
                "{}: {}",
                exe.display(),
                folder.display()
            );
        }
    }

    /// A tarball installed with another `XDG_DATA_HOME` keeps `share/` there, its
    /// binaries in `~/.local/bin`: for an executable there, its folder is taken where it
    /// holds the kind's file and the prefix's does not. An executable anywhere else, a
    /// build's or a test's, keeps its own prefix's, so it never reads or writes the
    /// installed one.
    #[test]
    fn a_tarball_s_resources_are_found_in_its_data_folder() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let bin = home.join(".local/bin");
        let exe = bin.join("apertrust-cli");
        let prefix = bin.join("../share/apertrust");
        let data = root.path().join("data");
        let installed = data.join("apertrust");
        let kind = crate::folders::PACKAGE_KIND;
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&installed).unwrap();
        let found =
            |exe: &Path, data: Option<&Path>| super::resources_for(exe, data, Some(&home)).unwrap();
        // Nothing installed in the data folder: the prefix's, as before.
        assert_eq!(found(&exe, Some(&data)), prefix);
        std::fs::write(installed.join(kind), "tarball\n").unwrap();
        assert_eq!(found(&exe, Some(&data)), installed);
        assert_eq!(found(&exe, None), prefix);
        // Another executable: its own prefix's, even with the installed one there.
        let build = root.path().join("target/debug");
        std::fs::create_dir_all(&build).unwrap();
        let other = build.join("apertrust");
        assert_eq!(found(&other, Some(&data)), build.join("../share/apertrust"));
        // ~/.local/bin reached through a link is the same folder.
        let link = root.path().join("bin-link");
        std::os::unix::fs::symlink(&bin, &link).unwrap();
        assert_eq!(found(&link.join("apertrust"), Some(&data)), installed);
        // A prefix that holds the kind's file wins.
        std::fs::create_dir_all(&prefix).unwrap();
        std::fs::write(prefix.join(kind), "tarball\n").unwrap();
        assert_eq!(found(&exe, Some(&data)), prefix);
    }
}
