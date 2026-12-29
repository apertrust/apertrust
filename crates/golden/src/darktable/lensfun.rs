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

//! Pinning darktable-cli to its own Lensfun database in a golden run, so a reference is
//! rendered from the database Apertrust's build reads (`docs/ports/lens-lensfun.md`, Test
//! plan).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

/// macOS's sandbox runner, with which a render keeps lensfun's other folders out
/// ([`DarktableCli::pinning_lensfun`](super::DarktableCli::pinning_lensfun)).
pub(super) const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// The variable that names the Lensfun database folder of the darktable-cli of
/// `DARKTABLE_NEXT_CLI`, its `version_1` folder, for a package that has none beside the
/// program, as an AppImage run through a wrapper script (`docs/testing.md`).
pub const LENSFUN_VARIABLE: &str = "DARKTABLE_NEXT_LENSFUN";

/// The folders lensfun 0.3.4's `Load()` reads beside the one darktable names, besides the
/// person's, which `XDG_DATA_HOME` moves: a library's compiled-in database folder,
/// Homebrew's on Apple silicon and on Intel (darktable's macOS package bundles Homebrew's
/// library, `/opt/homebrew/Cellar/lensfun/0.3.4/share/lensfun` compiled in), a Linux
/// distribution's, and lensfun's system update folder, `SYSTEM_DB_UPDATE_PATH`; and, for
/// the Windows package, built in MSYS2's UCRT64 shell, that shell's lensfun data folder
/// under its prefix `C:/msys64/ucrt64`, inferred from the MSYS2 package, not read from
/// darktable's installer. The folders of another platform do not exist where the render
/// runs, and the sandbox profile names them harmlessly.
pub const LENSFUN_FOLDERS: [&str; 7] = [
    "/opt/homebrew/Cellar/lensfun",
    "/opt/homebrew/share/lensfun",
    "/usr/local/Cellar/lensfun",
    "/usr/local/share/lensfun",
    "/usr/share/lensfun",
    "/var/lib/lensfun-updates",
    "C:/msys64/ucrt64/share/lensfun",
];

/// The sandbox profile a render with Lensfun pinned runs under: everything allowed but
/// reading [`LENSFUN_FOLDERS`].
pub fn lensfun_sandbox() -> String {
    let denied: String = LENSFUN_FOLDERS
        .iter()
        .map(|folder| format!(" (subpath \"{folder}\")"))
        .collect();
    format!("(version 1) (allow default) (deny file-read*{denied})")
}

/// The Lensfun database folder of the darktable-cli at `cli`, the first that is a
/// folder of:
///
/// 1. `variable`, [`LENSFUN_VARIABLE`]'s value: it wins, and a value that is not a folder
///    is refused, naming the variable, never passed over;
/// 2. its package's `share/lensfun/version_1`, in a macOS app's `Contents/Resources`
///    beside its `Contents/MacOS`, else beside the program's own folder, as an AppImage's
///    `usr/bin` and the Windows installer's `bin` have it;
/// 3. `appdir`'s `usr/share/lensfun/version_1`, `APPDIR` being the mounted or unpacked
///    AppImage's root, which a wrapper script exposes only if it is exported to the
///    harness.
///
/// # Errors
///
/// None of them is a folder.
pub fn lensfun_folder(
    cli: &Path,
    variable: Option<&Path>,
    appdir: Option<&Path>,
) -> Result<PathBuf> {
    if let Some(folder) = variable {
        ensure!(
            folder.is_dir(),
            "{LENSFUN_VARIABLE} names {}, which is not a folder",
            folder.display()
        );
        return Ok(folder.to_owned());
    }
    let program = cli.parent().unwrap_or(Path::new(""));
    let above = program.parent().unwrap_or(Path::new(""));
    let database = |base: &Path| base.join("share").join("lensfun").join("version_1");
    let beside = [above.join("Resources"), above.to_owned()].map(|base| database(&base));
    let in_appdir = appdir.map(|root| database(&root.join("usr")));
    beside
        .iter()
        .chain(&in_appdir)
        .find(|folder| folder.is_dir())
        .cloned()
        .with_context(|| {
            let appdir = in_appdir.as_ref().map_or_else(
                || "APPDIR is not set".to_owned(),
                |folder| format!("in APPDIR's {}", folder.display()),
            );
            format!(
                "no Lensfun database beside {}: looked in {} and {}, and {appdir}; set \
                 {LENSFUN_VARIABLE} to the package's share/lensfun/version_1 folder, for an \
                 AppImage its unpacked squashfs-root/usr/share/lensfun/version_1",
                cli.display(),
                beside[0].display(),
                beside[1].display()
            )
        })
}

/// Fails unless `package`'s XML files are exactly `names`, each equal byte for byte to
/// `ours`' file of the name, and their `timestamp.txt` files are equal: so darktable reads
/// the database Apertrust's build reads. Names the first file that differs.
pub fn same_lensfun_database<'a>(
    package: &Path,
    ours: &Path,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    let names: std::collections::BTreeSet<&str> = names.into_iter().collect();
    let mut found = std::collections::BTreeSet::new();
    for entry in
        std::fs::read_dir(package).with_context(|| format!("reading {}", package.display()))?
    {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "xml")
        {
            found.insert(name);
        }
    }
    for name in &found {
        ensure!(
            names.contains(name.as_str()),
            "darktable's Lensfun database {} holds {name}, which Apertrust's build does not read",
            package.display()
        );
    }
    for &name in &names {
        ensure!(
            found.contains(name),
            "darktable's Lensfun database {} has no {name}, which Apertrust's build reads",
            package.display()
        );
    }
    for name in names.iter().copied().chain(["timestamp.txt"]) {
        let read = |folder: &Path| {
            let path = folder.join(name);
            std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
        };
        ensure!(
            read(package)? == read(ours)?,
            "darktable's Lensfun database {} differs from Apertrust's {} in {name}",
            package.display(),
            ours.display()
        );
    }
    Ok(())
}

/// Fails on the first of `folders` that exists, where no sandbox keeps darktable-cli from
/// reading it.
pub fn unsandboxed_lensfun<'a>(folders: impl IntoIterator<Item = &'a Path>) -> Result<()> {
    for folder in folders {
        ensure!(
            !folder.exists(),
            "{} holds a Lensfun database darktable-cli would read beside its package's, and \
             nothing here keeps it out: move it away to render a Lensfun case",
            folder.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
