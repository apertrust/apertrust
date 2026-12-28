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

use super::*;

/// A folder of a test's own, empty, removed when the test ends: never the user's.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!(
            "apertrust-base-folders-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Folder(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A current folder no test with an absolute folder may ask for.
fn unasked() -> io::Result<PathBuf> {
    panic!("the current folder asked for an absolute folder")
}

/// What the system gives: the user data folder's variable, a platform folder whose
/// cache folder is beside it, `<platform>.cache`, and the home folder; no cache
/// variable.
fn system(variable: Option<OsString>, platform: Option<PathBuf>, home: Option<PathBuf>) -> System {
    let platform = platform.map(|user_data| Platform {
        cache: user_data.with_extension("cache"),
        user_data,
    });
    System {
        variable,
        cache_variable: None,
        platform,
        home,
    }
}

/// The folders a program that writes chooses ([`Folders::find`]), with no cache folder
/// named.
fn choose(
    given: Option<Given>,
    variable: Option<OsString>,
    platform: Option<PathBuf>,
    home: Option<PathBuf>,
    current: impl Fn() -> io::Result<PathBuf>,
) -> Result<Option<Folders>, Error> {
    let system = system(variable, platform, home);
    super::choose(given, None, system, current, true)
}

/// The folders a program that only reads chooses ([`Folders::find_to_read`]), with no
/// cache folder named.
fn read(
    given: Option<Given>,
    variable: Option<OsString>,
    platform: Option<PathBuf>,
    home: Option<PathBuf>,
    current: impl Fn() -> io::Result<PathBuf>,
) -> Result<Option<Folders>, Error> {
    let system = system(variable, platform, home);
    super::choose(given, None, system, current, false)
}

fn given(flag: &'static str, folder: impl Into<PathBuf>) -> Option<Given> {
    let folder = folder.into();
    Some(Given { flag, folder })
}

fn found(chosen: Result<Option<Folders>, Error>) -> Folders {
    chosen.expect("usable").expect("a folder")
}

/// A development build's platform folder is Apertrust Nightly's, beside Apertrust's,
/// and Apertrust's stays where settings have always been.
#[test]
fn a_development_build_has_a_platform_folder_of_its_own() {
    let config = Folders::platform_user_data;
    let stable = ProjectDirs::from("", "", "Apertrust").map(|d| d.config_dir().to_owned());
    assert_eq!(config(false), stable, "Apertrust's, as before");
    let (Some(stable), Some(dev)) = (config(false), config(true)) else {
        return; // a system with no home folder
    };
    assert_ne!(dev, stable);
    let wanted = crate::platform::NIGHTLY_FOLDER;
    let named = |path: &Path, name| path.components().any(|part| part.as_os_str() == name);
    assert!(named(&dev, wanted), "{}", dev.display());
    // Its cache folder is its own too, each where the platform keeps caches.
    let cache = |dev| {
        let dirs = ProjectDirs::from_path(platform_folder(dev).into());
        dirs.map(|dirs| dirs.cache_dir().to_owned())
    };
    let (Some(stable), Some(dev)) = (cache(false), cache(true)) else {
        return;
    };
    let ends = crate::platform::CACHE_ENDS;
    assert!(stable.ends_with(ends), "{}", stable.display());
    assert!(named(&dev, wanted) && dev != stable, "{}", dev.display());
}

#[test]
fn a_flag_comes_first_each_alias_as_the_flag_then_the_variable_then_the_platform_s() {
    let folder = Folder::new("order");
    let [flagged, variable, platform] = ["flag", "variable", "platform"].map(|n| folder.join(n));
    for flag in FLAGS {
        let chosen = choose(
            given(flag, &flagged),
            Some(variable.clone().into()),
            Some(platform.clone()),
            None,
            unasked,
        );
        let chosen = found(chosen);
        assert_eq!(chosen.user_data(), flagged);
        assert_eq!(chosen.chosen(), Chosen::Flag(flag));
        assert!(chosen.chosen().explicit());
    }
    // Neither the variable's folder nor the platform's was touched.
    assert!(!variable.exists() && !platform.exists());

    let chosen = choose(
        None,
        Some(variable.clone().into()),
        Some(platform.clone()),
        None,
        unasked,
    );
    let chosen = found(chosen);
    assert_eq!(
        (chosen.user_data(), chosen.chosen()),
        (variable.as_path(), Chosen::Variable)
    );
    assert!(chosen.chosen().explicit());
    assert!(!platform.exists());

    let chosen = found(choose(None, None, Some(platform.clone()), None, unasked));
    assert_eq!(
        (chosen.user_data(), chosen.chosen()),
        (platform.as_path(), Chosen::Platform)
    );
    assert!(!chosen.chosen().explicit());
    // An empty variable is as none.
    let chosen = choose(None, Some("".into()), Some(platform.clone()), None, unasked);
    assert_eq!(found(chosen).chosen(), Chosen::Platform);
    // Nothing names one and the system gives none: nothing is kept.
    assert_eq!(
        choose(None, None, None, None, unasked).expect("no error"),
        None
    );
}

#[test]
fn a_relative_folder_is_taken_from_the_current_folder() {
    let folder = Folder::new("relative");
    let current = folder.join("current");
    std::fs::create_dir_all(&current).expect("the current folder");
    let here = || Ok(current.clone());

    let chosen = found(choose(given(FLAGS[0], "udd/dev"), None, None, None, here));
    assert_eq!(chosen.user_data(), current.join("udd/dev"));
    assert!(chosen.user_data().is_dir());
    let chosen = found(choose(None, Some("variable".into()), None, None, here));
    assert_eq!(chosen.user_data(), current.join("variable"));

    // Without a current folder, a relative one cannot be found, and is refused.
    let platform = folder.join("platform");
    let gone = || Err(io::Error::new(io::ErrorKind::NotFound, "gone"));
    let refused = choose(
        given(FLAGS[2], "udd"),
        None,
        Some(platform.clone()),
        None,
        gone,
    );
    assert!(
        matches!(refused, Err(Error::Relative { ref folder, .. }) if folder == Path::new("udd")),
        "{refused:?}"
    );
    assert!(!platform.exists());
}

#[test]
fn a_leading_tilde_is_the_home_folder_however_it_is_given() {
    let folder = Folder::new("home");
    let home = folder.join("home");
    let current = folder.join("current");
    let here = || Ok(current.clone());
    let at_home = |given: Option<Given>, variable: Option<&str>| {
        let variable = variable.map(OsString::from);
        found(choose(given, variable, None, Some(home.clone()), unasked))
    };
    // `--user-data-dir=~/dev`, which the shell leaves, or `~/dev` quoted: as `~/dev`.
    let chosen = at_home(given(FLAGS[0], "~/dev"), None);
    assert_eq!(chosen.user_data(), home.join("dev"));
    assert!(home.join("dev").is_dir());
    assert_eq!(at_home(given(FLAGS[2], "~"), None).user_data(), home);
    // The variable's too.
    let chosen = at_home(None, Some("~/variable"));
    assert_eq!(
        (chosen.user_data(), chosen.chosen()),
        (home.join("variable").as_path(), Chosen::Variable)
    );
    // Never another user's home, nor a `~` past the start: those are relative.
    for (named, taken) in [("~ana/dev", "~ana/dev"), ("dev/~", "dev/~")] {
        let given = given(FLAGS[0], named);
        let chosen = found(choose(given, None, None, Some(home.clone()), here));
        assert_eq!(chosen.user_data(), current.join(taken));
    }
    // Without a home folder: refused, never a folder named `~`.
    let platform = folder.join("platform");
    let refused = choose(
        given(FLAGS[0], "~/dev"),
        None,
        Some(platform.clone()),
        None,
        here,
    );
    let Err(error @ Error::Home { .. }) = refused else {
        panic!("refused: {refused:?}");
    };
    assert_eq!(
        error.to_string(),
        "cannot find the user data folder ~/dev given by --user-data-dir: no home folder \
         on this system"
    );
    assert!(!current.join("~").exists() && !platform.exists());
}

#[test]
fn a_missing_folder_is_created_and_its_settings_file_is_in_it() {
    let folder = Folder::new("created");
    let nested = folder.join("one/two/udd");
    let chosen = found(choose(given(FLAGS[1], &nested), None, None, None, unasked));
    assert!(nested.is_dir());
    assert_eq!(chosen.settings(), nested.join("settings.toml"));
    assert_eq!(chosen.presets("exposure"), nested.join("presets/exposure"));
    assert_eq!(chosen.styles(), nested.join("styles"));
    // The settings file is the store's to write, and nothing of the write check stays.
    assert_eq!(std::fs::read_dir(&nested).expect("there").count(), 0);
    // An existing one is used as it is.
    std::fs::write(nested.join("settings.toml"), "version = 1\n").expect("written");
    let again = found(choose(given(FLAGS[1], &nested), None, None, None, unasked));
    assert_eq!(again, chosen);
    let kept = std::fs::read_to_string(nested.join("settings.toml")).expect("there");
    assert_eq!(kept, "version = 1\n");
    // The platform's too.
    let platform = folder.join("platform/apertrust");
    let chosen = found(choose(None, None, Some(platform.clone()), None, unasked));
    assert!(platform.is_dir());
    assert_eq!(chosen.user_data(), platform);
}

#[test]
fn a_folder_given_that_cannot_be_used_stops_the_start_and_never_falls_back() {
    let folder = Folder::new("refused");
    let file = folder.join("a-file");
    std::fs::write(&file, "").expect("written");
    // Under a file: no folder can be created there, whoever runs the test.
    let under = file.join("udd");
    let platform = folder.join("platform");
    let flagged = choose(
        given(FLAGS[0], &under),
        None,
        Some(platform.clone()),
        None,
        unasked,
    );
    let Err(error @ Error::Create { .. }) = flagged else {
        panic!("refused: {flagged:?}");
    };
    let named = format!(
        "cannot create the user data folder {} given by --user-data-dir: ",
        under.display()
    );
    assert!(error.to_string().starts_with(&named), "{error}");
    let variable = choose(
        None,
        Some(under.clone().into()),
        Some(platform.clone()),
        None,
        unasked,
    );
    let Err(error @ Error::Create { .. }) = variable else {
        panic!("refused: {variable:?}");
    };
    assert!(
        error.to_string().contains("APERTRUST_USER_DATA_DIR"),
        "{error}"
    );
    // A flag that names nothing.
    let empty = choose(
        given(FLAGS[2], ""),
        None,
        Some(platform.clone()),
        None,
        unasked,
    );
    assert_eq!(
        empty.expect_err("refused").to_string(),
        "--configdir names no folder"
    );
    assert!(!platform.exists(), "fell back to the platform's");

    // The platform's own is warned of and used all the same, as before.
    let chosen = found(choose(None, None, Some(under.clone()), None, unasked));
    assert_eq!(chosen.user_data(), under);
}

#[test]
fn a_folder_given_that_cannot_be_written_stops_the_start() {
    let folder = Folder::new("unwritable");
    let locked = folder.join("locked");
    std::fs::create_dir_all(&locked).expect("created");
    let mode = |mode| crate::testing::set_mode(&locked, mode);
    mode(0o555);
    // As root, which writes anywhere, and on Windows, which keeps no permission bits, there
    // is nothing to refuse.
    if writable(&locked).is_err() {
        let platform = folder.join("platform");
        let chosen = choose(
            given(FLAGS[0], &locked),
            None,
            Some(platform.clone()),
            None,
            unasked,
        );
        let Err(error @ Error::Write { .. }) = chosen else {
            panic!("refused: {chosen:?}");
        };
        let named = format!(
            "cannot write to the user data folder {} given by --user-data-dir: ",
            locked.display()
        );
        assert!(error.to_string().starts_with(&named), "{error}");
        assert!(!platform.exists(), "fell back to the platform's");
    }
    mode(0o755);
}

/// A program that only reads, the CLI, creates nothing and probes nothing: a folder
/// given that is missing is refused and stays missing, and the platform's, missing, is
/// chosen all the same, its settings the defaults.
#[test]
fn a_program_that_reads_creates_no_folder() {
    let folder = Folder::new("to-read");
    let missing = folder.join("typo/deep/udd");
    let platform = folder.join("platform/apertrust");
    for (given, variable, chosen) in [
        (given(FLAGS[2], &missing), None, "--configdir"),
        (
            None,
            Some(missing.clone().into()),
            "APERTRUST_USER_DATA_DIR",
        ),
    ] {
        let refused = read(given, variable, Some(platform.clone()), None, unasked);
        let Err(error @ Error::Missing { .. }) = refused else {
            panic!("refused: {refused:?}");
        };
        let named = format!(
            "cannot find the user data folder {} given by {chosen}: no such folder",
            missing.display()
        );
        assert_eq!(error.to_string(), named);
    }
    assert!(!folder.join("typo").exists() && !platform.exists());
    // A file where the folder should be is no folder either.
    let file = folder.join("a-file");
    std::fs::write(&file, "").expect("written");
    let refused = read(given(FLAGS[0], &file), None, None, None, unasked);
    assert!(matches!(refused, Err(Error::Missing { .. })), "{refused:?}");

    let chosen = found(read(None, None, Some(platform.clone()), None, unasked));
    assert_eq!(chosen.user_data(), platform);
    assert_eq!(chosen.chosen(), Chosen::Platform);
    assert!(!platform.exists() && !folder.join("platform").exists());

    // One that is there, by its `~` or relative to the current folder, as for writing.
    let home = folder.join("home");
    std::fs::create_dir_all(home.join("dev")).expect("a folder");
    let chosen = found(read(
        given(FLAGS[0], "~/dev"),
        None,
        None,
        Some(home.clone()),
        unasked,
    ));
    assert_eq!(chosen.user_data(), home.join("dev"));
    let here = || Ok(home.clone());
    let chosen = found(read(None, Some("dev".into()), None, None, here));
    assert_eq!(chosen.user_data(), home.join("dev"));
    assert_eq!(
        std::fs::read_dir(home.join("dev")).expect("there").count(),
        0
    );
}

/// A read-only folder, which a program that writes refuses, is read; one that cannot
/// be read is refused, naming it.
#[test]
fn a_read_only_folder_is_read_and_an_unreadable_one_refused() {
    let folder = Folder::new("read-only");
    let locked = folder.join("locked");
    std::fs::create_dir_all(&locked).expect("created");
    std::fs::write(
        locked.join("settings.toml"),
        "version = 1
",
    )
    .expect("written");
    let mode = |mode| crate::testing::set_mode(&locked, mode);
    mode(0o555);
    let chosen = found(read(given(FLAGS[0], &locked), None, None, None, unasked));
    assert_eq!(chosen.user_data(), locked);
    assert_eq!(chosen.settings(), locked.join("settings.toml"));
    // As root, which reads anywhere, and on Windows, which keeps no permission bits, there
    // is nothing to refuse.
    mode(0o000);
    if std::fs::read_dir(&locked).is_err() {
        let refused = read(given(FLAGS[0], &locked), None, None, None, unasked);
        let Err(error @ Error::Read { .. }) = refused else {
            panic!("refused: {refused:?}");
        };
        let named = format!(
            "cannot read the user data folder {} given by --user-data-dir: ",
            locked.display()
        );
        assert!(error.to_string().starts_with(&named), "{error}");
    }
    mode(0o755);
    let names: Vec<_> = std::fs::read_dir(&locked)
        .expect("there")
        .flatten()
        .collect();
    assert_eq!(names.len(), 1, "only settings.toml: nothing was probed");
}

/// The folders chosen with a cache folder `cache` names, `variable` the cache's
/// variable, for a program that `writes` or not.
fn with_cache(
    given: Option<Given>,
    cache: Option<&Path>,
    variable: Option<&Path>,
    platform: Option<PathBuf>,
    writes: bool,
) -> Result<Option<Folders>, Error> {
    let mut system = system(None, platform, None);
    system.cache_variable = variable.map(|folder| folder.as_os_str().to_owned());
    let cache = cache.and_then(|folder| self::given(CACHE_FLAGS[0], folder));
    super::choose(given, cache, system, unasked, writes)
}

/// `--cache-dir`, then its variable, then the user data folder's `cache` when that was
/// given, then the platform's; for a program that writes or only reads alike, and never
/// created or probed.
#[test]
fn the_cache_folder_is_the_flag_s_the_variable_s_the_user_data_folder_s_or_the_platform_s() {
    let folder = Folder::new("cache-order");
    let [flagged, variable, udd] = ["flag", "variable", "udd"].map(|n| folder.join(n));
    let platform = folder.join("platform/apertrust");
    std::fs::create_dir_all(&udd).expect("the user data folder");
    // Reading first, so the platform's user data folder is still missing then.
    for writes in [false, true] {
        let cache = |given: Option<Given>, flag: Option<&Path>, var: Option<&Path>| {
            let chosen = with_cache(given, flag, var, Some(platform.clone()), writes);
            let chosen = found(chosen);
            (chosen.cache().to_owned(), chosen.cache_chosen())
        };
        let udd_given = || given(FLAGS[0], &udd);
        assert_eq!(
            cache(udd_given(), Some(&flagged), Some(&variable)),
            (flagged.clone(), CacheChosen::Flag("--cache-dir"))
        );
        assert_eq!(
            cache(None, None, Some(&variable)),
            (variable.clone(), CacheChosen::Variable)
        );
        assert_eq!(
            cache(udd_given(), None, None),
            (udd.join("cache"), CacheChosen::UserData)
        );
        // An empty variable is as none.
        assert_eq!(
            cache(udd_given(), None, Some(Path::new(""))),
            (udd.join("cache"), CacheChosen::UserData)
        );
        // The platform's user data folder, missing for a program that reads and created
        // for one that writes, keeps its cache apart.
        assert_eq!(
            cache(None, None, None),
            (platform.with_extension("cache"), CacheChosen::Platform)
        );
        assert_eq!(platform.is_dir(), writes);
        assert!(!flagged.exists() && !variable.exists());
        assert!(!udd.join("cache").exists());
        assert!(!platform.with_extension("cache").exists());
    }
    // By the variable, the user data folder's too.
    let system = system(Some(udd.clone().into()), None, None);
    let chosen = found(super::choose(None, None, system, unasked, true));
    assert_eq!(chosen.cache(), udd.join("cache"));
    assert_eq!(chosen.cache_chosen().to_string(), "the user data folder");
}

/// A cache folder named is taken as a user data folder is, `~` and relative alike, and
/// one that cannot be found stops the start before the user data folder is created.
#[test]
fn a_cache_folder_named_is_found_as_a_user_data_folder_is() {
    let folder = Folder::new("cache-named");
    let home = folder.join("home");
    let current = folder.join("current");
    let udd = folder.join("udd");
    let named_by = |flag, cache: &str, home: Option<PathBuf>| {
        let mut system = system(None, None, home);
        system.cache_variable = Some("~/variable".into());
        let here = || Ok(current.clone());
        let cache = given(flag, cache);
        super::choose(given(FLAGS[0], &udd), cache, system, here, true)
    };
    let named = |cache: &str, home| named_by(CACHE_FLAGS[0], cache, home);
    let chosen = found(named("~/cache", Some(home.clone())));
    assert_eq!(chosen.cache(), home.join("cache"));
    let chosen = found(named("cache", None));
    assert_eq!(chosen.cache(), current.join("cache"));
    // darktable's spelling, named as given.
    let chosen = found(named_by("--cachedir", "cache", None));
    assert_eq!(chosen.cache_chosen(), CacheChosen::Flag("--cachedir"));
    assert_eq!(chosen.cache_chosen().to_string(), "--cachedir");
    std::fs::remove_dir_all(&udd).expect("created");

    let refused = named("~/cache", None);
    let Err(error @ Error::CacheHome { .. }) = refused else {
        panic!("refused: {refused:?}");
    };
    assert_eq!(
        error.to_string(),
        "cannot find the cache folder ~/cache given by --cache-dir: no home folder on \
         this system"
    );
    let refused = named("", None).expect_err("refused");
    assert_eq!(refused.to_string(), "--cache-dir names no folder");
    let refused = named_by("--cachedir", "", None).expect_err("refused");
    assert_eq!(refused.to_string(), "--cachedir names no folder");
    assert!(!udd.exists(), "the user data folder created");

    let mut system = system(None, None, None);
    system.cache_variable = Some("cache".into());
    let gone = || Err(io::Error::new(io::ErrorKind::NotFound, "gone"));
    let refused = super::choose(given(FLAGS[0], &udd), None, system, gone, true);
    let Err(error @ Error::CacheRelative { .. }) = refused else {
        panic!("refused: {refused:?}");
    };
    assert!(
        error.to_string().starts_with(
            "cannot find the cache folder cache given by APERTRUST_CACHE_DIR: the current \
             folder: "
        ),
        "{error}"
    );
}

/// With no user data folder on the system and none named, nothing is kept, and a cache
/// folder named is not used either, which the warning says rather than dropping it
/// unsaid.
#[test]
fn a_cache_folder_named_without_a_user_data_folder_is_said_to_be_unused() {
    let folder = Folder::new("cache-unused");
    let cache = folder.join("cache");
    for writes in [true, false] {
        let chosen = with_cache(None, Some(&cache), None, None, writes);
        assert_eq!(chosen.expect("no error"), None);
    }
    assert!(!cache.exists());
    assert_eq!(
        nothing_kept(None),
        "no user data folder on this system: nothing kept"
    );
    let named = (cache.clone(), CacheChosen::Flag("--cachedir"));
    assert_eq!(
        nothing_kept(Some(&named)),
        format!(
            "no user data folder on this system: nothing kept, and the cache folder {} \
             given by --cachedir is not used either",
            cache.display()
        )
    );
    let named = (cache.clone(), CacheChosen::Variable);
    assert!(
        nothing_kept(Some(&named)).ends_with("given by APERTRUST_CACHE_DIR is not used either")
    );
}

/// Android's app keeps its settings in its files folder and its cache in its no-backup
/// folder, whatever the variables say: it reads none.
#[test]
fn android_s_folders_are_the_files_folder_and_cache_in_the_no_backup_folder() {
    let files = PathBuf::from("/data/user/0/org.apertrust.Apertrust/files");
    let no_backup = Path::new("/data/user/0/org.apertrust.Apertrust/no_backup");
    let folders = Folders::android(files.clone(), Some(no_backup));
    assert_eq!(folders.user_data(), files);
    assert_eq!(folders.chosen(), Chosen::Platform);
    assert_eq!(folders.settings(), files.join("settings.toml"));
    assert_eq!(folders.state(), files.join("state.toml"));
    assert_eq!(folders.cache(), no_backup.join("cache"));
    assert_eq!(folders.cache_chosen(), CacheChosen::Platform);
    // Where the no-backup folder cannot be read, the files folder's own, never Android's
    // cache folder.
    let folders = Folders::android(files.clone(), None);
    assert_eq!(folders.cache(), files.join("cache"));
    assert_eq!(folders.cache_chosen(), CacheChosen::UserData);
}

#[test]
fn a_write_probe_preserves_existing_files() {
    let folder = tempfile::tempdir().unwrap();
    let probe = folder
        .path()
        .join(format!(".apertrust-write-check-{}.tmp", std::process::id()));
    std::fs::write(&probe, b"keep").unwrap();
    writable(folder.path()).unwrap();
    assert_eq!(std::fs::read(probe).unwrap(), b"keep");
}

/// An install of its own in `root`: the executable's path, and the package's resources
/// folder, holding [`PACKAGE_KIND`] when `kind`.
fn package(root: &Path, kind: bool) -> (PathBuf, PathBuf) {
    let exe = root.join("prefix/bin/apertrust");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    let resources = package_resources(&exe).expect("the package keeps resources in a folder");
    if kind {
        std::fs::create_dir_all(&resources).unwrap();
        std::fs::write(resources.join(PACKAGE_KIND), "tarball\n").unwrap();
    }
    (exe, resources)
}

/// A package's resources folder, the one its kind's file is in, wins over the repository's.
#[test]
fn a_package_reads_its_own_resources_folder() {
    let root = tempfile::tempdir().unwrap();
    let (exe, resources) = package(root.path(), true);
    let repository = root.path().join("data");
    std::fs::create_dir_all(&repository).unwrap();
    let (folder, from) = resources_for(&exe, &repository).unwrap();
    assert_eq!((folder, from), (resources, "the package"));
}

/// A build in no package, as `cargo run` and the tests, reads the repository's `data/`.
#[test]
fn a_build_in_no_package_reads_the_repository_s_data() {
    let root = tempfile::tempdir().unwrap();
    let (exe, _) = package(root.path(), false);
    let repository = root.path().join("data");
    std::fs::create_dir_all(&repository).unwrap();
    let (folder, from) = resources_for(&exe, &repository).unwrap();
    assert_eq!((folder, from), (repository, "the repository"));
    // This build's own is the repository's, with lensfun's database in it.
    let data = repository_data();
    assert!(
        data.ends_with("data") && data.join("lensfun").is_dir(),
        "{}",
        data.display()
    );
    assert_eq!(resources().unwrap(), data);
}

/// Neither a package's folder nor the repository's: an error naming both.
#[test]
fn no_resources_folder_names_where_it_looked() {
    let root = tempfile::tempdir().unwrap();
    let (exe, resources) = package(root.path(), false);
    let repository = root.path().join("data");
    let error = resources_for(&exe, &repository).unwrap_err();
    let message = error.to_string();
    assert!(matches!(error, ResourcesError::Missing { .. }), "{error:?}");
    assert!(
        message.contains(&*resources.to_string_lossy())
            && message.contains(&*repository.to_string_lossy())
            && message.contains(PACKAGE_KIND),
        "{message}"
    );
}
