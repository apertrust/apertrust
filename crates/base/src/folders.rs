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

//! Apertrust's folders (architecture decision 43; `docs/settings.md`, User data
//! folders): [`Folders`], the one place that decides where a program
//! keeps what it keeps, and how each folder was chosen. Never a path built by hand
//! elsewhere.
//!
//! The **user data folder** holds everything the person made or chose: `settings.toml`
//! today, later `state.toml`, `themes/`, styles, presets, the library index and reports.
//! It is chosen in this order:
//!
//! - `--user-data-dir DIR`, or one of its aliases, `--config-dir` and darktable's
//!   `--configdir` ([`FLAGS`]), which each binary reads from its own command line and
//!   hands over as a [`Given`]; given more than once, the last;
//! - then [`VARIABLE`], `APERTRUST_USER_DATA_DIR`, unless it is empty, as XDG's are;
//! - then the platform's folder, where settings have always been, so nothing moves:
//!   `~/Library/Application Support/Apertrust` on macOS, `%APPDATA%\Apertrust\config` on
//!   Windows, and on Linux `$XDG_CONFIG_HOME/apertrust`, by default `~/.config/apertrust`,
//!   one whole folder, never split by XDG's kinds. A development build's is Apertrust
//!   Nightly's instead (`platform_folder`): `Apertrust Nightly` for `Apertrust` on macOS
//!   and Windows, `apertrust-nightly` on Linux (decision 43).
//!
//! A leading `~` is the home folder, as darktable has it: `~` alone or `~/…`, never another
//! user's `~ana`, since the shell leaves it after `=` and in quotes. A relative folder is
//! taken from the current folder. For a program that writes, as the app ([`Folders::find`]),
//! a missing one is created, and one given by flag or variable that cannot be created or
//! written stops the start, naming it ([`Error`]), and never falls back to the platform's,
//! which is what the person asked to keep away from. The platform's, when it cannot be
//! created, is warned of and used all the same, as before: the store then warns of each
//! write that fails. A program that only reads, as the CLI ([`Folders::find_to_read`]),
//! creates and probes nothing: one given that is missing or cannot be read stops it, and
//! a missing platform folder stays missing, its settings the defaults. `-d settings` logs
//! the folder and how it was chosen.
//!
//! Until edits are kept in it (decision 43's edits task), a user data folder other than
//! the platform's separates settings only: edits are still written beside the photos.
//!
//! The **cache folder** holds what Apertrust can compute again (decision 76;
//! `docs/cache.md`, The folder). It is chosen in this order:
//!
//! - `--cache-dir DIR`, or its alias, darktable's `--cachedir` ([`CACHE_FLAGS`]), which
//!   each binary reads from its own command line and hands over as a [`Given`]; given more
//!   than once, the last;
//! - then [`CACHE_VARIABLE`], `APERTRUST_CACHE_DIR`, unless it is empty;
//! - then `cache` in the user data folder, when that was given by flag or variable
//!   ([`Chosen::explicit`]), so that a development build's thumbnails never show in the
//!   person's Apertrust;
//! - then the platform's cache folder: `~/Library/Caches/Apertrust` on macOS,
//!   `%LOCALAPPDATA%\Apertrust\cache` on Windows, and on Linux `$XDG_CACHE_HOME/apertrust`,
//!   by default `~/.cache/apertrust`; Apertrust Nightly's beside it.
//!
//! A leading `~` and a relative folder are taken as for the user data folder. The cache
//! folder is only chosen here, never created or probed: the cache creates what it writes.
//! `-d settings` logs it and how it was chosen, after the user data folder.
//!
//! **The app on Android** takes the app's own folders, which nothing chooses otherwise
//! ([`Folders::android`]; decision 122): the user data folder is its files folder and the
//! cache folder `cache` in its no-backup folder, never Android's cache folder, which the
//! system empties as storage runs low. The CLI run there over `adb` chooses as above.
//!
//! The **resources folder** holds what a package ships beside the program, read at run
//! time: lensfun's database, `lensfun/` (decision 165), the one data folder a package has
//! (decision 45). [`resources`] finds it: the folder the package keeps [`PACKAGE_KIND`]
//! in, where that file is there ([`package_resources`]: `Contents/Resources/` of the macOS
//! bundle, the executable's folder on Windows, `share/<name>/` of the prefix on Linux,
//! or the tarball's `<name>/` in `XDG_DATA_HOME` where its installer puts `share/` there);
//! else, for a build run from the repository, `cargo run`, the tests and the golden harness
//! among them, the repository's `data/` itself. Nothing chooses it otherwise, and nothing
//! of a system's or a person's folder is read. The Android app's are its APK's assets,
//! which are no folder and which nothing reads yet: there it is an error saying so.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

pub mod instance;

/// The flags that name the user data folder: `--user-data-dir`, as Chromium's, VS Code's
/// and Electron's, then its aliases, `--config-dir` and darktable's `--configdir`, so that
/// darktable users' habit works.
pub const FLAGS: [&str; 3] = ["--user-data-dir", "--config-dir", "--configdir"];

/// The environment variable that names the user data folder where no flag does.
pub const VARIABLE: &str = "APERTRUST_USER_DATA_DIR";

/// The flags that name the cache folder: `--cache-dir`, then its alias, darktable's
/// `--cachedir`, as `--configdir` is the user data folder's.
pub const CACHE_FLAGS: [&str; 2] = ["--cache-dir", "--cachedir"];

/// The environment variable that names the cache folder where no flag does.
pub const CACHE_VARIABLE: &str = "APERTRUST_CACHE_DIR";

/// The flag that named a folder, for the log and errors: the last of `flags`
/// (`folders::FLAGS` or `folders::CACHE_FLAGS`) in `args`, alone or as `FLAG=DIR`, since
/// clap keeps no alias's name; the first of them where none is there.
pub fn flag_named(
    flags: &[&'static str],
    args: impl IntoIterator<Item = OsString>,
) -> &'static str {
    let mut named = flags[0];
    for arg in args {
        if arg == "--" {
            break;
        }
        let bytes = arg.as_encoded_bytes();
        let flag = flags.iter().copied().find(|flag| {
            let rest = bytes.strip_prefix(flag.as_bytes());
            rest.is_some_and(|rest| rest.first().is_none_or(|&b| b == b'='))
        });
        if let Some(flag) = flag {
            named = flag;
        }
    }
    named
}

/// A user data folder or a cache folder named on the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// The flag that named it, one of [`FLAGS`] for the user data folder, of
    /// [`CACHE_FLAGS`] for the cache folder.
    pub flag: &'static str,
    /// The folder as given, relative or not.
    pub folder: PathBuf,
}

/// How the user data folder was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// By a flag on the command line, the one given, one of [`FLAGS`].
    Flag(&'static str),
    /// By [`VARIABLE`].
    Variable,
    /// The platform's, as neither a flag nor the variable named one.
    Platform,
}

impl Chosen {
    /// Whether the folder was given, by flag or variable, rather than the platform's: such
    /// a folder never falls back to the platform's, and will keep its cache inside it.
    pub fn explicit(self) -> bool {
        self != Chosen::Platform
    }
}

impl fmt::Display for Chosen {
    /// As the log and errors name it: the flag, the variable, or the platform.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Chosen::Flag(flag) => flag,
            Chosen::Variable => VARIABLE,
            Chosen::Platform => "the platform",
        })
    }
}

/// How the cache folder was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheChosen {
    /// By a flag on the command line, the one given, one of [`CACHE_FLAGS`].
    Flag(&'static str),
    /// By [`CACHE_VARIABLE`].
    Variable,
    /// In the user data folder, which was given by flag or variable; on Android, the app's
    /// files folder, where its no-backup folder could not be read ([`Folders::android`]).
    UserData,
    /// The platform's, as nothing named one and the user data folder is the platform's.
    Platform,
}

impl fmt::Display for CacheChosen {
    /// As the log and errors name it: the flag, the variable, the user data folder or the
    /// platform.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CacheChosen::Flag(flag) => flag,
            CacheChosen::Variable => CACHE_VARIABLE,
            CacheChosen::UserData => "the user data folder",
            CacheChosen::Platform => "the platform",
        })
    }
}

/// Why a folder given by flag or variable cannot be used: the start stops.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{flag} names no folder")]
    Empty { flag: &'static str },
    #[error(
        "cannot find the user data folder {} given by {chosen}: no home folder on this system",
        folder.display()
    )]
    Home { folder: PathBuf, chosen: Chosen },
    #[error(
        "cannot find the user data folder {} given by {chosen}: the current folder: {source}",
        folder.display()
    )]
    Relative {
        folder: PathBuf,
        chosen: Chosen,
        source: io::Error,
    },
    #[error("cannot create the user data folder {} given by {chosen}: {source}", folder.display())]
    Create {
        folder: PathBuf,
        chosen: Chosen,
        source: io::Error,
    },
    #[error("cannot write to the user data folder {} given by {chosen}: {source}", folder.display())]
    Write {
        folder: PathBuf,
        chosen: Chosen,
        source: io::Error,
    },
    #[error("cannot find the user data folder {} given by {chosen}: no such folder", folder.display())]
    Missing { folder: PathBuf, chosen: Chosen },
    #[error("cannot read the user data folder {} given by {chosen}: {source}", folder.display())]
    Read {
        folder: PathBuf,
        chosen: Chosen,
        source: io::Error,
    },
    #[error(
        "cannot find the cache folder {} given by {chosen}: no home folder on this system",
        folder.display()
    )]
    CacheHome {
        folder: PathBuf,
        chosen: CacheChosen,
    },
    #[error(
        "cannot find the cache folder {} given by {chosen}: the current folder: {source}",
        folder.display()
    )]
    CacheRelative {
        folder: PathBuf,
        chosen: CacheChosen,
        source: io::Error,
    },
}

/// Apertrust's folders for a run, chosen once as it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    /// The user data folder, absolute, which exists unless the platform's could not be
    /// created or, for a program that only reads, is missing.
    user_data: PathBuf,
    chosen: Chosen,
    /// The cache folder, absolute, which may not exist yet: only the cache creates it.
    cache: PathBuf,
    cache_chosen: CacheChosen,
}

impl Folders {
    /// Chooses the folders: the user data folder `given` names on the command line, else
    /// [`VARIABLE`]'s, else the platform's, Apertrust Nightly's for a `dev` build
    /// (`Program::dev`), created where it is missing; and the cache folder `cache` names,
    /// by one of [`CACHE_FLAGS`], else [`CACHE_VARIABLE`]'s, else the user data folder's or the
    /// platform's, never created here. Logs both under `-d settings`. None, with a warning,
    /// where nothing names a user data folder and the system gives none, as on a system
    /// with no home folder: nothing is kept then.
    pub fn find(
        given: Option<Given>,
        cache: Option<Given>,
        dev: bool,
    ) -> Result<Option<Folders>, Error> {
        Folders::look(given, cache, dev, true)
    }

    /// Chooses the folders as [`find`](Folders::find) does, for a program that reads them
    /// and writes nothing, as the CLI: it creates no folder and writes nothing to see
    /// whether one can be written. One given by flag or variable that is missing or cannot
    /// be read is an [`Error`] naming it; the platform's, when missing, is chosen all the
    /// same and stays missing, so its settings are the defaults.
    pub fn find_to_read(
        given: Option<Given>,
        cache: Option<Given>,
        dev: bool,
    ) -> Result<Option<Folders>, Error> {
        Folders::look(given, cache, dev, false)
    }

    /// Chooses the folders for a `dev` build or not, for a program that `writes` them,
    /// or only reads them.
    fn look(
        given: Option<Given>,
        cache: Option<Given>,
        dev: bool,
        writes: bool,
    ) -> Result<Option<Folders>, Error> {
        let platform = ProjectDirs::from_path(platform_folder(dev).into());
        let platform = platform.map(|dirs| Platform {
            user_data: dirs.config_dir().to_owned(),
            cache: dirs.cache_dir().to_owned(),
        });
        let system = System {
            variable: std::env::var_os(VARIABLE),
            cache_variable: std::env::var_os(CACHE_VARIABLE),
            platform,
            home: crate::fs::home_dir(),
        };
        choose(given, cache, system, std::env::current_dir, writes)
    }

    /// The app's folders on Android (decision 122), which no flag or variable changes: the
    /// user data folder its files folder, `files`, and the cache folder `cache` in its
    /// no-backup folder, `no_backup`, never Android's cache folder, which the system empties
    /// as storage runs low. Where the no-backup folder could not be read, `cache` in the files
    /// folder. Android makes both folders for the app; they are logged under `-d settings`
    /// as [`find`](Folders::find)'s are.
    pub fn android(files: PathBuf, no_backup: Option<&Path>) -> Folders {
        log(&files, Chosen::Platform, "");
        let (cache, cache_chosen) = match no_backup {
            Some(no_backup) => (no_backup.join("cache"), CacheChosen::Platform),
            None => (files.join("cache"), CacheChosen::UserData),
        };
        log_cache(&cache, cache_chosen);
        Folders {
            user_data: files,
            chosen: Chosen::Platform,
            cache,
            cache_chosen,
        }
    }

    /// The platform's user data folder for a `dev` build or not, the one used when neither
    /// a flag nor the variable names another, whichever this run uses: None where the
    /// system gives none.
    pub fn platform_user_data(dev: bool) -> Option<PathBuf> {
        let dirs = ProjectDirs::from_path(platform_folder(dev).into())?;
        Some(dirs.config_dir().to_owned())
    }

    /// The user data folder.
    pub fn user_data(&self) -> &Path {
        &self.user_data
    }

    /// How the user data folder was chosen.
    pub fn chosen(&self) -> Chosen {
        self.chosen
    }

    /// The settings file, `settings.toml` in the user data folder, which may not exist
    /// yet.
    pub fn settings(&self) -> PathBuf {
        self.user_data.join("settings.toml")
    }

    /// The state file, `state.toml` in the user data folder, which holds the app's recents
    /// and may not exist yet.
    pub fn state(&self) -> PathBuf {
        self.user_data.join("state.toml")
    }

    /// The workspaces' folder, `workspaces` in the user data folder, which holds one file
    /// per workspace, `<id>.toml` (decision 96), and may not exist yet.
    pub fn workspaces(&self) -> PathBuf {
        self.user_data.join("workspaces")
    }

    /// The folder of one tool's presets, `presets/<tool>` in the user data folder, which
    /// holds one file per preset, `<Name>.appreset` (decision 106), and may not exist yet.
    pub fn presets(&self, tool: &str) -> PathBuf {
        self.user_data.join("presets").join(tool)
    }

    /// The styles' folder, `styles` in the user data folder, which holds one file per
    /// style, `<Name>.apstyle` (decision 106), and may not exist yet.
    pub fn styles(&self) -> PathBuf {
        self.user_data.join("styles")
    }

    /// The app's start marker, `starting.toml` in the user data folder: written before it
    /// opens its graphics device and removed once its window has drawn, so one found there
    /// says the last start did not finish (decision 82).
    pub fn starting(&self) -> PathBuf {
        self.user_data.join("starting.toml")
    }

    /// The cache folder, which may not exist yet.
    pub fn cache(&self) -> &Path {
        &self.cache
    }

    /// How the cache folder was chosen.
    pub fn cache_chosen(&self) -> CacheChosen {
        self.cache_chosen
    }
}

/// The file each package carries in its resources folder, holding the package's kind in
/// one word (decision 149; `docs/packaging.md`, The package's kind), which also marks the
/// folder as a package's.
pub const PACKAGE_KIND: &str = "package-kind";

/// Why the resources folder cannot be found: what is read from it is unavailable.
#[derive(Debug, thiserror::Error)]
pub enum ResourcesError {
    #[error("cannot find the resources folder: the program's own path: {0}")]
    Program(io::Error),
    #[error("cannot find the resources folder: {0}")]
    Unread(&'static str),
    #[error(
        "cannot find the resources folder: {} holds no {PACKAGE_KIND}, and the repository's data folder {} is missing",
        package.display(),
        repository.display()
    )]
    Missing {
        package: PathBuf,
        repository: PathBuf,
    },
}

/// The folder the package of the executable `exe` keeps its resources in, beside its
/// [`PACKAGE_KIND`] file, whether or not the executable is in a package:
/// `Contents/Resources/` of the macOS bundle whose `Contents/MacOS` holds it, its own folder
/// on Windows, and on Linux `share/<name>/` of the prefix whose `bin` holds it, `<name>` the
/// executable's own (the AppImage's `usr/share/<name>/`, the `.deb`'s and the `.rpm`'s
/// `/usr/share/<name>/`, the tarball's and the snap's `share/<name>/`), or the tarball's
/// `<name>/` in `XDG_DATA_HOME`, where its installer puts `share/` in another folder.
///
/// # Errors
///
/// The reason where the platform keeps them in no folder, as the Android app's APK, whose
/// assets they are, or where `exe` is in none.
pub fn package_resources(exe: &Path) -> Result<PathBuf, ResourcesError> {
    crate::platform::package_resources(exe).map_err(ResourcesError::Unread)
}

/// The resources folder of this run: the package's ([`package_resources`]) where it holds
/// [`PACKAGE_KIND`], else the repository's `data/`, for a build run from the repository.
/// Logged under `-d settings`. Found again at each call; its caller keeps what it reads.
///
/// # Errors
///
/// Where neither is there, as a program copied out of its package, or the platform keeps
/// its resources in no folder: the reason, naming the folders looked in.
pub fn resources() -> Result<PathBuf, ResourcesError> {
    let exe = std::env::current_exe().map_err(ResourcesError::Program)?;
    let (folder, from) = resources_for(&exe, &repository_data())?;
    let shown = folder.display();
    tracing::debug!(target: "settings", "resources folder: {shown}, from: {from}");
    Ok(folder)
}

/// The repository's `data/`, two folders above this crate's, where it was built.
fn repository_data() -> PathBuf {
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let top = crate_folder.parent().and_then(Path::parent);
    top.unwrap_or(crate_folder).join("data")
}

/// [`resources`] for the executable `exe` and the repository's data folder `repository`,
/// with where it came from, for the log.
fn resources_for(exe: &Path, repository: &Path) -> Result<(PathBuf, &'static str), ResourcesError> {
    let package = package_resources(exe)?;
    if package.join(PACKAGE_KIND).is_file() {
        return Ok((package, "the package"));
    }
    if repository.is_dir() {
        return Ok((repository.to_owned(), "the repository"));
    }
    Err(ResourcesError::Missing {
        package,
        repository: repository.to_owned(),
    })
}

/// A build's platform folders: its user data folder and its cache folder.
struct Platform {
    user_data: PathBuf,
    cache: PathBuf,
}

/// What the system gives the choice: each variable's value, the platform's folders and
/// the home folder.
struct System {
    variable: Option<OsString>,
    cache_variable: Option<OsString>,
    platform: Option<Platform>,
    home: Option<PathBuf>,
}

/// The platform folder's own part, which `directories` puts in the system's place:
/// Apertrust's, or a development build's, Apertrust Nightly's, beside it. Lower case on
/// Linux, with a hyphen for the space, as the stable folder's `apertrust` is.
fn platform_folder(dev: bool) -> &'static str {
    let lower = crate::platform::FOLDER_IN_LOWER_CASE;
    match (dev, lower) {
        (false, false) => "Apertrust",
        (false, true) => "apertrust",
        (true, false) => "Apertrust Nightly",
        (true, true) => "apertrust-nightly",
    }
}

/// [`Folders::find`], or for a program that does not write, [`Folders::find_to_read`], with
/// what it reads handed in: the variables' values, the platform's folders, the home folder
/// and the current folder, asked for only for a relative folder, so that tests give
/// folders of their own. A cache folder named that cannot be found stops the start before
/// the user data folder is created.
fn choose(
    given: Option<Given>,
    cache: Option<Given>,
    system: System,
    current: impl Fn() -> io::Result<PathBuf>,
    writes: bool,
) -> Result<Option<Folders>, Error> {
    let System {
        variable,
        cache_variable,
        platform,
        home,
    } = system;
    let named_cache = match (cache, cache_variable) {
        (Some(Given { flag, folder }), _) if folder.as_os_str().is_empty() => {
            return Err(Error::Empty { flag });
        }
        (Some(Given { flag, folder }), _) => Some((folder, CacheChosen::Flag(flag))),
        (None, Some(folder)) if !folder.is_empty() => Some((folder.into(), CacheChosen::Variable)),
        (None, _) => None,
    };
    let named_cache = match named_cache {
        Some((folder, chosen)) => match resolve(&folder, home.as_deref(), &current) {
            Ok(resolved) => Some((resolved, chosen)),
            Err(Unresolved::Home) => return Err(Error::CacheHome { folder, chosen }),
            Err(Unresolved::Relative(source)) => {
                return Err(Error::CacheRelative {
                    folder,
                    chosen,
                    source,
                });
            }
        },
        None => None,
    };
    let named = match (given, variable) {
        (Some(Given { flag, folder }), _) if folder.as_os_str().is_empty() => {
            return Err(Error::Empty { flag });
        }
        (Some(Given { flag, folder }), _) => Some((folder, Chosen::Flag(flag))),
        (None, Some(folder)) if !folder.is_empty() => Some((folder.into(), Chosen::Variable)),
        (None, _) => None,
    };
    // The platform's cache folder goes with its user data folder alone.
    let (user_data, chosen, platform_cache) = match named {
        Some((folder, chosen)) => {
            let folder = explicit(folder, chosen, home, &current, writes)?;
            (folder, chosen, None)
        }
        None => {
            let Some(Platform { user_data, cache }) = platform else {
                let warning = nothing_kept(named_cache.as_ref());
                tracing::warn!(target: "settings", "{warning}");
                return Ok(None);
            };
            let folder = platform_folder_used(user_data, writes);
            (folder, Chosen::Platform, Some(cache))
        }
    };
    let (cache, cache_chosen) = match (named_cache, platform_cache) {
        (Some(named), _) => named,
        (None, Some(platform)) => (platform, CacheChosen::Platform),
        (None, None) => (user_data.join("cache"), CacheChosen::UserData),
    };
    log_cache(&cache, cache_chosen);
    Ok(Some(Folders {
        user_data,
        chosen,
        cache,
        cache_chosen,
    }))
}

/// The warning where the system gives no user data folder and none is named: nothing is
/// kept, and a cache folder named, `cache`, is not used either.
fn nothing_kept(cache: Option<&(PathBuf, CacheChosen)>) -> String {
    let nothing = "no user data folder on this system: nothing kept";
    match cache {
        Some((folder, chosen)) => format!(
            "{nothing}, and the cache folder {} given by {chosen} is not used either",
            folder.display()
        ),
        None => nothing.to_owned(),
    }
}

/// The platform's user data folder, created where it is missing for a program that
/// `writes`, and warned of where it cannot be, then used all the same.
fn platform_folder_used(folder: PathBuf, writes: bool) -> PathBuf {
    let missing = !folder.is_dir();
    if writes
        && missing
        && let Err(e) = std::fs::create_dir_all(&folder)
    {
        let folder = folder.display();
        tracing::warn!(target: "settings", "cannot create the user data folder {folder}: {e}");
    }
    let note = match (missing, folder.is_dir()) {
        (true, true) => ", created",
        (true, false) if !writes => ", missing",
        _ => "",
    };
    log(&folder, Chosen::Platform, note);
    folder
}

/// Why a folder given by flag or variable cannot be found.
enum Unresolved {
    /// It starts with `~` on a system with no home folder.
    Home,
    /// It is relative, and the current folder cannot be found.
    Relative(io::Error),
}

/// A folder given by flag or variable as a whole path: a leading `~` the home folder,
/// taken from the current folder if relative.
fn resolve(
    folder: &Path,
    home: Option<&Path>,
    current: &impl Fn() -> io::Result<PathBuf>,
) -> Result<PathBuf, Unresolved> {
    // By component, so `~ana` and `dev/~` stay as they are.
    let folder = match (folder.strip_prefix("~").ok(), home) {
        (None, _) => folder.to_owned(),
        (Some(below), Some(home)) if below.as_os_str().is_empty() => home.to_owned(),
        (Some(below), Some(home)) => home.join(below),
        (Some(_), None) => return Err(Unresolved::Home),
    };
    if folder.is_relative() {
        current()
            .map(|current| current.join(folder))
            .map_err(Unresolved::Relative)
    } else {
        Ok(folder)
    }
}

/// The user data folder given by flag or variable, a leading `~` the home folder, taken
/// from the current folder if relative; for a program that `writes`, created if missing
/// and refused unless it can be written, and otherwise refused unless it is there and can
/// be read.
fn explicit(
    folder: PathBuf,
    chosen: Chosen,
    home: Option<PathBuf>,
    current: &impl Fn() -> io::Result<PathBuf>,
    writes: bool,
) -> Result<PathBuf, Error> {
    let folder = match resolve(&folder, home.as_deref(), current) {
        Ok(folder) => folder,
        Err(Unresolved::Home) => return Err(Error::Home { folder, chosen }),
        Err(Unresolved::Relative(source)) => {
            return Err(Error::Relative {
                folder,
                chosen,
                source,
            });
        }
    };
    if !writes {
        if !folder.is_dir() {
            return Err(Error::Missing { folder, chosen });
        }
        if let Err(source) = std::fs::read_dir(&folder) {
            return Err(Error::Read {
                folder,
                chosen,
                source,
            });
        }
        log(&folder, chosen, "");
        return Ok(folder);
    }
    let missing = !folder.is_dir();
    if let Err(source) = std::fs::create_dir_all(&folder) {
        return Err(Error::Create {
            folder,
            chosen,
            source,
        });
    }
    if let Err(source) = writable(&folder) {
        return Err(Error::Write {
            folder,
            chosen,
            source,
        });
    }
    log(&folder, chosen, if missing { ", created" } else { "" });
    Ok(folder)
}

/// Whether `folder` can be written, as the store will write it: a file of this process's
/// own written in it, then removed. Its permissions alone cannot tell, for a folder
/// another user owns, a read-only volume or an access list.
fn writable(folder: &Path) -> io::Result<()> {
    let probe = tempfile::Builder::new()
        .prefix(".apertrust-write-check-")
        .suffix(".tmp")
        .rand_bytes(12)
        .tempfile_in(folder)?;
    drop(probe);
    Ok(())
}

/// The user data folder chosen, under `-d settings`, with `note` (`, created` or
/// `, missing`): its whole path, as the store's first line has the file's.
fn log(folder: &Path, chosen: Chosen, note: &str) {
    let folder = folder.display();
    tracing::debug!(target: "settings", "user data folder: {folder}, from: {chosen}{note}");
}

/// The cache folder chosen, under `-d settings`, after the user data folder.
fn log_cache(folder: &Path, chosen: CacheChosen) {
    let folder = folder.display();
    tracing::debug!(target: "settings", "cache folder: {folder}, from: {chosen}");
}

#[cfg(test)]
mod tests;
