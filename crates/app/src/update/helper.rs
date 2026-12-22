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

//! The helper that finishes Update and Restart (decision 149) once the app has quit: a
//! `/bin/sh` that waits for this process to end, deletes the old bundle the install moved
//! aside, and, for a restart, opens the new one with `/usr/bin/open`, passing on the
//! restart's arguments; for a plain Quit, its restart declined, it opens nothing.
//!
//! It is the restart's [`Launcher`]: `launch::run` starts it as its last step, after the
//! event loop has returned and everything is saved (`restart`), so it is the last thing the
//! app does. The process id and the paths are the script's arguments, never written into
//! its text, so no name a person gave a folder is ever read as shell.

use std::path::Path;

use super::install::Bundle;
use crate::restart::{Launcher, Updated};

/// The shell the helper runs in.
const SHELL: &str = "/bin/sh";
/// What opens the new app: the system's `open`, never one found on `PATH`.
pub const OPEN: &str = "/usr/bin/open";

/// The helper's script: `$1` the process to wait for, `$2` the old bundle, `$3` the new
/// one, `$4` what opens it, empty to open nothing, and the arguments after them the app's
/// own.
const SCRIPT: &str = r#"pid=$1 old=$2 new=$3 open=$4
shift 4
while kill -0 "$pid" 2>/dev/null; do sleep 0.1; done
rm -rf -- "$old"
[ -n "$open" ] || exit 0
exec "$open" -n -a "$new" --args "$@""#;

/// The name the script runs under, its `$0`, as `ps` shows it.
const NAME: &str = "apertrust-update";

/// The helpers for the update installed in place of `bundle`, run once the process `pid`,
/// this one, has ended: the restart's, which opens it, and any other end's, which does not.
pub fn launchers(pid: u32, bundle: &Bundle) -> Updated {
    let (old, new) = (bundle.aside(), bundle.path());
    Updated {
        opens: launcher_with(pid, &old, new, Path::new(OPEN)),
        finishes: launcher_with(pid, &old, new, Path::new("")),
    }
}

/// The helper that waits for `pid`, deletes `old` and opens `new` with `open`, or nothing
/// where `open` is empty.
fn launcher_with(pid: u32, old: &Path, new: &Path, open: &Path) -> Launcher {
    Launcher {
        program: SHELL.into(),
        first: vec![
            "-c".into(),
            SCRIPT.into(),
            NAME.into(),
            pid.to_string().into(),
            old.into(),
            new.into(),
            open.into(),
        ],
        answers: false,
        environment: None,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;
    use std::time::Duration;

    use super::*;
    use crate::restart::{self, Relaunch};

    /// The helper waits for the process it names to end, then deletes the old bundle and,
    /// the restart's, opens the new one with the app's arguments, every path passed as it
    /// is, quotes and shell words among them; any other end's opens nothing.
    #[test]
    fn the_helper_waits_for_the_app_then_deletes_the_old_and_opens_the_new_for_a_restart() {
        let bundle = Bundle::at("/Applications/Apertrust.app".into());
        let Updated { opens, finishes } = launchers(1, &bundle);
        assert_eq!(opens.first.last(), Some(&std::ffi::OsString::from(OPEN)));
        assert_eq!(finishes.first.last(), Some(&std::ffi::OsString::new()));
        for restarts in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let old = root.path().join("$(touch pwned) 'old'.app");
            std::fs::create_dir_all(old.join("Contents/MacOS")).unwrap();
            let new = root.path().join("Apertrust; echo.app");
            std::fs::create_dir_all(&new).unwrap();
            // An `open` that writes its arguments, one a line.
            let opened = root.path().join("opened");
            let fake = root.path().join("open");
            let script = format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n",
                opened.display()
            );
            std::fs::write(&fake, script).unwrap();
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            let open = if restarts {
                fake.as_path()
            } else {
                Path::new("")
            };
            let mut app = Command::new("/bin/sleep").arg("0.5").spawn().unwrap();
            let relaunch = Relaunch {
                launcher: launcher_with(app.id(), &old, &new, open),
                arguments: vec!["-d".into(), "control".into(), "--reopen-last".into()],
            };
            let mut helper = restart::command(&relaunch)
                .current_dir(root.path())
                .spawn()
                .unwrap();
            std::thread::sleep(Duration::from_millis(200));
            assert!(
                old.exists(),
                "{restarts}: the old bundle stays while the app runs"
            );
            assert!(
                !opened.exists(),
                "{restarts}: nothing opened while the app runs"
            );
            app.wait().unwrap();
            assert!(helper.wait().unwrap().success(), "{restarts}");
            assert!(!old.exists(), "{restarts}: the old bundle deleted");
            assert!(new.exists(), "{restarts}: the new bundle kept");
            if restarts {
                let said = std::fs::read_to_string(&opened).unwrap();
                let expected = format!(
                    "-n\n-a\n{}\n--args\n-d\ncontrol\n--reopen-last\n",
                    new.display()
                );
                assert_eq!(said, expected);
            } else {
                assert!(!opened.exists(), "nothing opened");
            }
            assert!(!root.path().join("pwned").exists(), "no path read as shell");
        }
    }
}
