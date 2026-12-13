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

use std::ffi::OsString;
use std::path::PathBuf;

/// The person's home folder: where `SNAP_REAL_HOME` names it, the real one inside a strict
/// snap, where `$HOME` is the snap's own per-revision folder (decision 144); else the
/// platform's, `$HOME` on Unix and the profile on Windows. None where the platform has none.
/// The one place the home is read, for the folders, the places of darktable's variables and
/// the machine id.
pub fn home_dir() -> Option<PathBuf> {
    home_from(std::env::var_os("SNAP_REAL_HOME"), std::env::home_dir)
}

/// [`home_dir`] for the value of `SNAP_REAL_HOME`, `snap_real_home`, and the platform's
/// home, `platform`, read only when the variable is unset or empty.
fn home_from(
    snap_real_home: Option<OsString>,
    platform: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    match snap_real_home.filter(|home| !home.is_empty()) {
        Some(home) => Some(home.into()),
        None => platform(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn platform() -> Option<PathBuf> {
        Some(PathBuf::from("/home/ana"))
    }

    #[test]
    fn a_snaps_real_home_wins_over_the_platforms() {
        let home = home_from(Some("/home/ana/real".into()), platform);
        assert_eq!(home.as_deref(), Some(Path::new("/home/ana/real")));
    }

    #[test]
    fn an_unset_or_empty_variable_gives_the_platforms_home() {
        for variable in [None, Some(OsString::new())] {
            assert_eq!(
                home_from(variable, platform).as_deref(),
                Some(Path::new("/home/ana"))
            );
        }
    }

    #[test]
    fn no_platform_home_gives_none() {
        assert_eq!(home_from(None, || None), None);
    }
}
