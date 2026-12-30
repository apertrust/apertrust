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

//! Driving darktable-cli to render reference images.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

pub mod lensfun;
use lensfun::{
    LENSFUN_FOLDERS, LENSFUN_VARIABLE, SANDBOX_EXEC, lensfun_folder, lensfun_sandbox,
    same_lensfun_database, unsandboxed_lensfun,
};

/// The darktable release every reference is rendered with: the reference release, which is
/// darktable's latest stable release (decision 3), 5.6.2 today. The harness and the tools
/// read its number here; each operation's manifest records the release its port was written
/// from. Moving to a new release changes the references: follow standards/darktable.md's steps and
/// re-check every module's tolerance.
pub const REFERENCE_VERSION: &str = "5.6.2";

/// The commit of darktable's master that the operations moved ahead of the reference
/// release are ported from (decision 27): White balance's `temperature` and Colour
/// calibration's `channelmixerrgb`, with what colorin and highlight reconstruction read of
/// White balance. Their cases render with darktable's official nightly build of it,
/// whose darktable-cli reports [`MASTER_VERSION`]; moving the commit renders them again.
pub const MASTER_COMMIT: &str = "19b8bd7bcdd8cb3547fb06415c540f1d32babf01";

/// The version the nightly build of [`MASTER_COMMIT`] reports, which the harness checks
/// and keys those cases' renders by, as it does [`REFERENCE_VERSION`].
pub const MASTER_VERSION: &str = "5.7.0+2603~g19b8bd7bcd";

/// The release after the reference release that Lens correction is ported from
/// (decision 166), and that Rotate and perspective follows (decision 3), ahead of the
/// rest of the project: their cases render with darktable's official package of it, as
/// does the raw stage's `raw-run` where asked, until the whole project moves to it and
/// its references become the reference release's.
pub const NEXT_VERSION: &str = "5.8.0";

/// Which darktable a reference is rendered with (decisions 27 and 166): the reference
/// release, the nightly build of [`MASTER_COMMIT`] for the operations ported from it, or
/// the next release, [`NEXT_VERSION`], for Lens correction, Rotate and perspective and,
/// where `raw-run` names it, the raw stage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Reference {
    /// The reference release, [`REFERENCE_VERSION`], found as [`DarktableCli::locate`]
    /// says.
    #[default]
    Release,
    /// The nightly build of [`MASTER_COMMIT`], [`MASTER_VERSION`], named by
    /// `DARKTABLE_MASTER_CLI` alone.
    Master,
    /// darktable's official package of [`NEXT_VERSION`], named by `DARKTABLE_NEXT_CLI`
    /// alone (decision 166).
    Next,
}

impl Reference {
    /// The version its darktable-cli must report.
    pub const fn version(self) -> &'static str {
        match self {
            Reference::Release => REFERENCE_VERSION,
            Reference::Master => MASTER_VERSION,
            Reference::Next => NEXT_VERSION,
        }
    }

    /// Fails unless `version`, as a darktable-cli reports it, is this reference's.
    pub fn check(self, version: &str) -> Result<()> {
        let name = match self {
            Reference::Release => "the reference release",
            Reference::Master => "the master commit",
            Reference::Next => "the next release",
        };
        let wanted = self.version();
        ensure!(
            version == wanted,
            "darktable-cli is darktable {version}; {name}'s references need {wanted}"
        );
        Ok(())
    }
}

/// The references `raw-run` names on its command line: the release, master, and the next
/// release for a raw-stage change that follows it ahead of the project's move (decision
/// 166).
impl std::str::FromStr for Reference {
    type Err = anyhow::Error;

    fn from_str(name: &str) -> Result<Self> {
        match name {
            "release" => Ok(Reference::Release),
            "master" => Ok(Reference::Master),
            "next" => Ok(Reference::Next),
            _ => bail!("no reference {name:?}: release, master or next"),
        }
    }
}

/// darktable-cli's size options for an export at a size (decision 56): `--width`,
/// `--height`, `--hq` and `--upscale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    pub high_quality: bool,
    pub upscale: bool,
}

#[derive(Debug, Clone)]
pub struct DarktableCli {
    path: PathBuf,
    reference: Reference,
    /// Whether its renders read its package's Lensfun database alone
    /// ([`DarktableCli::pinning_lensfun`]).
    lensfun_pinned: bool,
    /// Whether they run under [`SANDBOX_EXEC`] to keep [`LENSFUN_FOLDERS`] out.
    lensfun_sandbox: bool,
}

impl DarktableCli {
    /// Finds darktable-cli: `DARKTABLE_CLI`, then `PATH`, then the official package's
    /// install location on macOS and Windows. Never `/opt/darktable`, where darktable's
    /// `build.sh` installs a build for the local CPU (decision 103).
    pub fn locate() -> Result<Self> {
        let release = |path| Self {
            path,
            reference: Reference::Release,
            lensfun_pinned: false,
            lensfun_sandbox: false,
        };
        if let Some(path) = std::env::var_os("DARKTABLE_CLI") {
            return Ok(release(path.into()));
        }
        let exe = format!("darktable-cli{}", std::env::consts::EXE_SUFFIX);
        let on_path = std::env::var_os("PATH")
            .into_iter()
            .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
            .map(|dir| dir.join(&exe));
        let defaults = [
            "/Applications/darktable.app/Contents/MacOS/darktable-cli",
            r"C:\Program Files\darktable\bin\darktable-cli.exe",
        ]
        .map(PathBuf::from);
        on_path
            .chain(defaults)
            .find(|path| path.is_file())
            .map(release)
            .context("darktable-cli not found: install darktable or set DARKTABLE_CLI")
    }

    /// Finds the darktable-cli of the nightly build of [`MASTER_COMMIT`]: only where
    /// `DARKTABLE_MASTER_CLI` names it, installed apart from the reference release's
    /// (decision 27), never on `PATH` or at an install location, where the reference
    /// release's is.
    pub fn locate_master() -> Result<Self> {
        let path = std::env::var_os("DARKTABLE_MASTER_CLI").context(
            "set DARKTABLE_MASTER_CLI to darktable-cli of darktable's nightly build of the \
             master commit the moved operations are ported from",
        )?;
        Ok(Self {
            path: path.into(),
            reference: Reference::Master,
            lensfun_pinned: false,
            lensfun_sandbox: false,
        })
    }

    /// Finds the darktable-cli of darktable's official package of [`NEXT_VERSION`]: only
    /// where `DARKTABLE_NEXT_CLI` names it (decision 166), never on `PATH` or at an
    /// install location, which may hold either release.
    pub fn locate_next() -> Result<Self> {
        let path = std::env::var_os("DARKTABLE_NEXT_CLI").with_context(|| {
            format!(
                "set DARKTABLE_NEXT_CLI to darktable-cli of darktable's official {NEXT_VERSION} \
                 package, which Lens correction is ported from"
            )
        })?;
        Ok(Self {
            path: path.into(),
            reference: Reference::Next,
            lensfun_pinned: false,
            lensfun_sandbox: false,
        })
    }

    /// The darktable-cli of `reference`.
    pub fn locate_for(reference: Reference) -> Result<Self> {
        match reference {
            Reference::Release => Self::locate(),
            Reference::Master => Self::locate_master(),
            Reference::Next => Self::locate_next(),
        }
    }

    /// The reference it renders: the version it must report, which keys its renders.
    pub fn reference(&self) -> Reference {
        self.reference
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The version darktable-cli reports, for example the constant below.
    pub fn version(&self) -> Result<String> {
        let output = Command::new(&self.path)
            .arg("--version")
            .output()
            .with_context(|| format!("running {}", self.path.display()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.lines()
            .next()
            .and_then(|line| line.strip_prefix("darktable "))
            .map(|v| v.trim().to_owned())
            .with_context(|| format!("unexpected darktable-cli --version output: {text:?}"))
    }

    /// Fails unless this is the darktable its reference is pinned to: the reference
    /// release, the nightly build of the master commit, or the next release.
    pub fn ensure_version(&self) -> Result<()> {
        let version = self.version()?;
        self.reference
            .check(&version)
            .with_context(|| self.path.display().to_string())
    }

    /// This darktable-cli, its renders reading its package's Lensfun database alone, once it
    /// is checked to be the one Apertrust's build reads (`docs/ports/lens-lensfun.md`, Test
    /// plan): every XML file of the database folder, which [`lensfun_folder`] finds from
    /// [`LENSFUN_VARIABLE`], beside the program or under `APPDIR`, equal byte for byte to
    /// the resources folder's file of the same name, the files the build holds the hashes of
    /// (`apertrust_op_lens::lensfun::FILES`), none more and none fewer, and their
    /// `timestamp.txt` the same.
    ///
    /// lensfun 0.3.4's `Load()` reads, before the package's folder darktable names, the
    /// newest of its compiled-in folder and the system's and the person's update folders,
    /// and the person's own folder: each render sets `XDG_DATA_HOME` to an empty folder of
    /// its own, which moves the person's two, and runs under `sandbox-exec` with
    /// [`lensfun_sandbox`], which denies reading [`LENSFUN_FOLDERS`], where `sandbox-exec`
    /// is there, as on macOS. Where it is not, a folder of [`LENSFUN_FOLDERS`] that exists
    /// refuses the render, naming it, since nothing then keeps darktable from reading it.
    ///
    /// # Errors
    ///
    /// No package database, one that differs from the build's, or a folder of
    /// [`LENSFUN_FOLDERS`] that no sandbox keeps out.
    pub fn pinning_lensfun(&self) -> Result<Self> {
        let variable = std::env::var_os(LENSFUN_VARIABLE).map(PathBuf::from);
        let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
        let package = lensfun_folder(&self.path, variable.as_deref(), appdir.as_deref())?;
        let resources = apertrust_base::folders::resources()?;
        let ours = resources.join(apertrust_operations::lens::lensfun::FOLDER);
        let names = apertrust_operations::lens::lensfun::FILES
            .iter()
            .map(|&(name, _)| name);
        same_lensfun_database(&package, &ours, names)?;
        let sandbox = Path::new(SANDBOX_EXEC).is_file();
        if !sandbox {
            unsandboxed_lensfun(LENSFUN_FOLDERS.iter().map(Path::new))?;
        }
        Ok(Self {
            lensfun_pinned: true,
            lensfun_sandbox: sandbox,
            ..self.clone()
        })
    }

    /// The command that runs darktable-cli, with [`DarktableCli::pinning_lensfun`]'s
    /// environment for a render whose darktable settings are in `config_dir`.
    fn command(&self, config_dir: &Path) -> Result<Command> {
        if !self.lensfun_pinned {
            return Ok(Command::new(&self.path));
        }
        let mut command = if self.lensfun_sandbox {
            let mut command = Command::new(SANDBOX_EXEC);
            command.args(["-p", &lensfun_sandbox()]).arg(&self.path);
            command
        } else {
            Command::new(&self.path)
        };
        let mut data = config_dir.as_os_str().to_owned();
        data.push("-data");
        let data = PathBuf::from(data);
        std::fs::create_dir_all(&data).with_context(|| format!("creating {}", data.display()))?;
        command.env("XDG_DATA_HOME", data);
        Ok(command)
    }

    /// Renders `image` with the history in `xmp` to a file in the output profile
    /// `icc_type` (darktable's name, such as `LIN_REC2020` or `SRGB`), its format from
    /// `output`'s extension: at full resolution, or at `size`.
    ///
    /// Options mirror darktable's integration tests (CPU path, fixed memory and thread
    /// settings, no auto-applied presets), except that the output is resized only to a
    /// `size` given. `conf` adds darktable settings, `key=value`.
    #[allow(
        clippy::too_many_arguments,
        reason = "darktable-cli's command line, one part each"
    )]
    pub fn render(
        &self,
        image: &Path,
        xmp: &Path,
        output: &Path,
        config_dir: &Path,
        icc_type: &str,
        conf: &[&str],
        size: Option<Size>,
    ) -> Result<()> {
        let name = |path: &Path| {
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into())
        };
        tracing::debug!(target: "golden", "darktable-cli: rendering {}, xmp: {}", name(image), name(xmp));
        tracing::trace!(target: "golden", "xmp: {}", xmp.display());
        let start = std::time::Instant::now();
        let size = size.unwrap_or(Size {
            width: 0,
            height: 0,
            high_quality: true,
            upscale: false,
        });
        let result = self
            .render_command(image, xmp, output, config_dir, icc_type, conf, size)?
            .output()
            .with_context(|| format!("running {}", self.path.display()))?;

        tracing::debug!(
            target: "perf",
            "darktable-cli rendered {} in {:.1} s",
            name(image),
            start.elapsed().as_secs_f64()
        );
        if !result.status.success() || !output.is_file() {
            let log = format!(
                "{}\n{}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
            if let Some(line) = loader_rejection(&log, &name(image)) {
                return Err(LoaderRejected(line.to_owned()).into());
            }
            bail!(
                "darktable-cli failed to render {} with {}:\n{log}",
                image.display(),
                xmp.display()
            );
        }
        Ok(())
    }

    /// The darktable-cli command [`DarktableCli::render`] runs, its arguments in order:
    /// the raw, the history, the output with `/` between its parts ([`slashed`]), then
    /// the options.
    #[expect(
        clippy::too_many_arguments,
        reason = "darktable-cli's command line, one part each"
    )]
    fn render_command(
        &self,
        image: &Path,
        xmp: &Path,
        output: &Path,
        config_dir: &Path,
        icc_type: &str,
        conf: &[&str],
        size: Size,
    ) -> Result<Command> {
        let flag = |on: bool| if on { "true" } else { "false" };
        let mut command = self.command(config_dir)?;
        command
            .arg(image)
            .arg(xmp)
            .arg(slashed(output))
            .args(["--apply-custom-presets", "false"])
            .args(["--width", &size.width.to_string()])
            .args(["--height", &size.height.to_string()])
            .args([
                "--hq",
                flag(size.high_quality),
                "--upscale",
                flag(size.upscale),
            ])
            .args(["--icc-type", icc_type])
            .arg("--core")
            .arg("--disable-opencl")
            .arg("--configdir")
            .arg(config_dir)
            .args(["-t", "4"])
            .args(
                [
                    "host_memory_limit=8192",
                    "resourcelevel=reference",
                    "worker_threads=4",
                    "plugins/lighttable/export/force_lcms2=FALSE",
                    "plugins/lighttable/export/iccintent=0",
                ]
                .iter()
                .chain(conf)
                .flat_map(|conf| ["--conf", conf]),
            )
            .env("OMP_THREAD_LIMIT", "4");
        Ok(command)
    }
}

/// The line of darktable-cli's log that shows its loader rejected the raw `file`, a
/// file name, if one does: rawspeed's `Unsupported camera model for {file}` or
/// `{file} corrupt: …`, exactly as darktable prints them
/// (`src/imageio/imageio_rawspeed.cc`). Any other failure shows none: rawspeed's
/// errors that do not stop a decode, a crash, running out of memory or disk, a bad
/// option, or a history darktable cannot open.
///
/// When the line appears but a fallback loader, such as libraw, then loads the file and
/// the export fails for another reason, the log cannot tell this from a rejection. The
/// whole-pipeline test limits that case to the samples it expects to skip.
pub fn loader_rejection<'a>(log: &'a str, file: &str) -> Option<&'a str> {
    let unsupported = format!("[rawspeed] Unsupported camera model for {file}");
    let corrupt = format!("[rawspeed] {file} corrupt: ");
    log.lines().find_map(|line| {
        let rest = line[line.find("[rawspeed]")?..].trim_end();
        (rest == unsupported || rest.starts_with(&corrupt)).then_some(rest)
    })
}

/// darktable-cli's loader rejected the raw: rawspeed does not support the camera or
/// finds the file corrupt. Holds that line of the log.
#[derive(Debug)]
pub struct LoaderRejected(String);

impl std::fmt::Display for LoaderRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoaderRejected {}

/// `path` with `/` between its parts, for darktable-cli's output name. darktable expands
/// that name as a pattern, which drops every backslash, so a Windows path written with
/// them names another file. Windows takes `/` as a separator too: a drive's prefix is
/// written `C:`, a share's `//server/share`, a verbatim one's (`\\?\`) as its plain form.
/// Elsewhere the path stays as it was, a backslash inside a file name included.
fn slashed(path: &Path) -> OsString {
    let mut slashed = OsString::new();
    let mut after_part = false;
    for component in path.components() {
        let part = matches!(
            component,
            Component::CurDir | Component::ParentDir | Component::Normal(_)
        );
        if part && after_part {
            slashed.push("/");
        }
        match component {
            Component::Prefix(prefix) => slashed.push(slashed_prefix(prefix.kind())),
            Component::RootDir => slashed.push("/"),
            Component::CurDir | Component::ParentDir | Component::Normal(_) => {
                slashed.push(component.as_os_str());
            }
        }
        after_part = part;
    }
    slashed
}

/// A Windows path's prefix with `/` for its backslashes ([`slashed`]).
fn slashed_prefix(prefix: Prefix<'_>) -> OsString {
    let text = |name: &OsStr| name.to_string_lossy().into_owned();
    OsString::from(match prefix {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => format!("{}:", char::from(drive)),
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            format!("//{}/{}", text(server), text(share))
        }
        Prefix::Verbatim(name) => format!("//?/{}", text(name)),
        Prefix::DeviceNS(name) => format!("//./{}", text(name)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The output path reaches darktable-cli, as the third argument of the command a
    /// render runs, with no backslash where the system's separator is one, naming the same
    /// file: a drive's, a share's and a verbatim path's prefix included. Elsewhere a
    /// backslash is part of a name and stays.
    #[test]
    fn the_output_path_reaches_darktable_cli_with_forward_slashes() {
        let cli = DarktableCli {
            path: PathBuf::from("darktable-cli"),
            reference: Reference::Release,
            lensfun_pinned: false,
            lensfun_sandbox: false,
        };
        let size = Size {
            width: 0,
            height: 0,
            high_quality: true,
            upscale: false,
        };
        let output = |path: &Path| {
            let (image, xmp, config) = (Path::new("a.cr2"), Path::new("a.xmp"), Path::new("c"));
            let command = (cli.render_command(image, xmp, path, config, "LIN_REC2020", &[], size))
                .expect("a command");
            command
                .get_args()
                .nth(2)
                .expect("an output argument")
                .to_owned()
        };
        let backslashed = std::path::MAIN_SEPARATOR == '\\';
        let temporary = std::env::temp_dir().join("golden").join("off.pfm");
        let at = output(&temporary);
        assert!(
            !(backslashed && at.to_string_lossy().contains('\\')),
            "{at:?}"
        );
        assert_eq!(Path::new(&at), temporary);
        // Each path, and what reaches darktable-cli where the separator is a backslash.
        for (path, slashed) in [
            ("/tmp/golden/off.pfm", "/tmp/golden/off.pfm"),
            (r"cases\exposure\off.pfm", "cases/exposure/off.pfm"),
            (r"C:\golden\off.pfm", "C:/golden/off.pfm"),
            (
                r"\\nas\photos\golden\off.pfm",
                "//nas/photos/golden/off.pfm",
            ),
            (r"\\?\C:\golden\off.pfm", "C:/golden/off.pfm"),
            (r"\\?\UNC\nas\photos\off.pfm", "//nas/photos/off.pfm"),
        ] {
            let expected = if backslashed { slashed } else { path };
            assert_eq!(output(Path::new(path)), OsStr::new(expected), "{path}");
        }
    }

    /// Each darktable-cli is refused as another: the reference release's where the master
    /// commit's or the next release's is needed, and each of those where the release's is.
    #[test]
    fn the_version_check_refuses_each_darktable_as_another() {
        let references = [Reference::Release, Reference::Master, Reference::Next];
        for reference in references {
            for other in references {
                let result = reference.check(other.version());
                assert_eq!(
                    result.is_ok(),
                    reference == other,
                    "{reference:?}, {other:?}"
                );
            }
        }
        assert_eq!(Reference::Release.version(), REFERENCE_VERSION);
        assert_eq!(Reference::Next.version(), "5.8.0");
        // Another nightly, a later commit's, is not the master commit's.
        assert!(Reference::Master.check("5.7.0+2610~g0123456789").is_err());
        // Nor is a later or a development build of the next release its package.
        assert!(Reference::Next.check("5.8.1").is_err());
        assert!(Reference::Next.check("5.9.0+12~g0123456789").is_err());
        let hash = MASTER_VERSION.rsplit("~g").next().unwrap();
        assert!(MASTER_COMMIT.starts_with(hash));
        assert_eq!("master".parse::<Reference>().unwrap(), Reference::Master);
        assert_eq!("release".parse::<Reference>().unwrap(), Reference::Release);
        assert!("5.6.2".parse::<Reference>().is_err());
        assert_eq!("next".parse::<Reference>().unwrap(), Reference::Next);
    }

    /// The darktable-cli builds this machine has, each refused as another: needs all three,
    /// `DARKTABLE_MASTER_CLI` naming the master build and `DARKTABLE_NEXT_CLI` the next
    /// release's.
    #[test]
    #[ignore = "needs darktable-cli of the reference release, DARKTABLE_MASTER_CLI and DARKTABLE_NEXT_CLI"]
    fn each_installed_darktable_is_refused_as_another() {
        let installed = [
            DarktableCli::locate().unwrap(),
            DarktableCli::locate_master().unwrap(),
            DarktableCli::locate_next().unwrap(),
        ];
        for cli in &installed {
            cli.ensure_version().unwrap();
            for other in [Reference::Release, Reference::Master, Reference::Next] {
                if other == cli.reference {
                    continue;
                }
                let swapped = DarktableCli {
                    reference: other,
                    ..cli.clone()
                };
                assert!(swapped.ensure_version().is_err(), "{}", cli.path.display());
            }
        }
    }

    #[test]
    fn a_loader_rejection_is_told_from_other_failures() {
        // The X-E4's lossy RAF, as darktable-cli logs it.
        let corrupt = "     2.2108 [xmp_import] creating tag: darktable|exported
     2.2139 [rawspeed] fuji_xe4_32_lossy.RAF corrupt: rawspeed::FujiDecompressor::FujiDecompressor(RawImage, ByteStream), line 854: compressed RAF header check
     2.2176 [imageio_storage_disk] could not export to file: `output.png'!";
        assert_eq!(
            loader_rejection(corrupt, "fuji_xe4_32_lossy.RAF"),
            Some(
                "[rawspeed] fuji_xe4_32_lossy.RAF corrupt: rawspeed::FujiDecompressor::FujiDecompressor(RawImage, ByteStream), line 854: compressed RAF header check"
            )
        );
        // The IIQ.
        let unsupported = "  1.0 [rawspeed] Unsupported camera model for x.IIQ\n";
        assert_eq!(
            loader_rejection(unsupported, "x.IIQ"),
            Some("[rawspeed] Unsupported camera model for x.IIQ")
        );
        // Anything else is a failure: rawspeed's errors that do not stop a decode, a file
        // name with "corrupt" in it, another file's rejection, darktable-cli's own
        // messages, a crash, a full disk, no log at all.
        for (log, file) in [
            (
                "  1.0 [rawspeed] (x.PEF) Data corrupt: v1[0]=13, expected [1..12]\n",
                "x.PEF",
            ),
            (
                "  1.0 [rawspeed] (corrupt.NEF) I/O error: read past end\n",
                "corrupt.NEF",
            ),
            (
                "  1.0 [rawspeed] (x.NEF) I/O error: corrupt.NEF\n",
                "corrupt.NEF",
            ),
            ("  1.0 [rawspeed] y.RAF corrupt: header check\n", "x.RAF"),
            (
                "  1.0 [rawspeed] Unsupported camera model for x.IIQ.bak\n",
                "x.IIQ",
            ),
            ("error: can't open file /raws/x.3FR\n", "x.3FR"),
            ("error: can't open XMP file /work/raw-stage.xmp\n", "x.NEF"),
            ("Segmentation fault: 11\n", "x.NEF"),
            (
                "[imageio_storage_disk] could not export to file: `output.png'!\n",
                "x.NEF",
            ),
            ("", "x.NEF"),
        ] {
            assert_eq!(loader_rejection(log, file), None, "{log}");
        }
    }
}
