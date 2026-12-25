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

//! The operating system's services as the base reaches them (decision 164): a folder's
//! write bits and a new file's mode, the long form of a path, the rename Windows refuses
//! for a moment, the read and the sync past the system's cache, the case of the platform
//! folder's name, the package's resources folder, the flags that hide a folder or keep a
//! file's data elsewhere, the Mac's packages, a file's device and its volume's mount
//! point, whether volumes fold a name's case, a folder for its owner alone, a link or a
//! copy, the platform's name, Linux's mount table and a network mount's space, the
//! system's machine id, and for `process` the file manager's command, a program's console
//! window, an argument's length and a text's bytes as the system has them, and whether the
//! file manager starts a program once per file; for `testing`, a file's mode set and read,
//! a link, a name that is not text, a file hidden by the system's flag and the variable a
//! home is found by; and for the base's own tests, what they expect of each platform.
//!
//! Code for one platform lives here only: `macos.rs`, `windows.rs`, `linux.rs` and
//! `android.rs`, each giving the same constants and functions, `unix.rs` for what macOS,
//! Linux and Android share, and `linux_kernel.rs` for what Linux and Android share, since
//! Android's kernel is Linux's. This file holds the only cfg lines, choosing the file, and
//! re-exports what the chosen one gives, so a caller has none. The steps around them, the
//! safe write's, the uncached read's and a path made absolute for the file manager, stay
//! in `fs` and `process`, which every platform's tests run.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux_kernel;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "android")]
use android as native;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;
#[cfg(target_os = "windows")]
use windows as native;

pub(crate) use native::*;
