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
pub(crate) fn launcher_with(pid: u32, old: &Path, new: &Path, open: &Path) -> Launcher {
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
