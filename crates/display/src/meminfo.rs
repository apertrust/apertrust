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

//! `/proc/meminfo` read for Android's check at start (`android::total_memory`), apart so
//! that its test runs on every platform.

/// `MemTotal` in bytes from `/proc/meminfo`'s text, which gives it in KiB.
pub(crate) fn mem_total(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    Some(kib * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_is_mem_total_in_bytes() {
        let meminfo = "MemTotal:       11510544 kB\nMemFree:          301268 kB\n";
        assert_eq!(mem_total(meminfo), Some(11_510_544 * 1024));
        assert_eq!(mem_total("MemFree: 1 kB\n"), None);
    }
}
