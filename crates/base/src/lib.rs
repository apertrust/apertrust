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

//! `apertrust-base`: the foundations below every Apertrust crate (architecture decision
//! 43).
//!
//! Its rule: nothing that decodes images, and nothing of colour, the GPU or the interface:
//! no egui, no wgpu, no engine, so that every client, the design system included, can
//! depend on it.
//!
//! - `log`, behind the `log` feature, which the design system never turns on: darktable's
//!   `-d` domains, short lines and the startup banner (decision 44), and
//!   `program!()`, a binary with its version, which it hands the banner, About and the
//!   edits' `x:xmptk`.
//! - `build`, behind the `build` feature, which only the binaries' build-dependencies turn
//!   on: `build::version()`, which reads the version and the banner's versions in a
//!   binary's own build script for `program!()`, so that a commit rebuilds no library.
//! - `folders`, behind the `folders` feature, which the binaries and lens correction turn
//!   on: `Folders`, the user data folder and how it was chosen, by `--user-data-dir` or its
//!   aliases, by `APERTRUST_USER_DATA_DIR` or as the platform's, and the cache folder, by
//!   `--cache-dir` or `--cachedir`, `APERTRUST_CACHE_DIR`, in a user data folder given or as
//!   the platform's: the one place that decides them; and `resources`, the folder a package
//!   ships beside the program, or the repository's `data/` for a build run from it.
//! - `jobs`, behind the `jobs` feature, which the engine and the library turn on:
//!   darktable's control jobs, its queues, priorities, workers, progress and cancel
//!   (decision 57), knowing nothing of images or the GPU.
//! - `machine`, behind the `machine` feature, which the library turns on (decision 47):
//!   the system's machine id, through `machine-uid`, none on Android.
//! - `download`, behind the `download` feature, which only the crates that download turn
//!   on (decision 129): the downloader, a pinned file fetched by its URL, size and SHA-256,
//!   resumed, tried again and checked, and a short answer read, over HTTPS with rustls on
//!   ring, its one place that sets the cryptography provider.
//! - `update`, behind the `update` feature, which turns on `download`, for the app (decision
//!   149): the channel's version list fetched, its minisign signature verified against the
//!   keys its caller trusts, its version compared with the running one by decision 44's
//!   order and this install's package picked.
//! - `fs`: `fs::file_name`, a file's name or the whole path where it has none, what the
//!   system's own flags say of a file and what it tells of the volume a file is on, for
//!   the library; and, behind the `fs`
//!   feature, which the sidecar, the export and the library turn on (decision 53), the
//!   safe write, a file replaced whole through a hidden temporary and a rename, with the
//!   temporary's naming and the removal of old ones.
//! - `cache`, behind the `cache` feature, which turns on `fs` (decision 76): the disk
//!   cache's kinds, a limited entry's write and read, the walk with each kind's sizes,
//!   eviction to 90% of a limit and clearing a kind, on a folder its caller chose; and
//!   `UnusedAfter`, a cache setting's choice, which the engine turns it on for.
//! - `process`, behind the `process` feature, which the app turns on (decision 164): a
//!   file shown in the platform's file manager, a program started with no console window,
//!   an argument's length on a command line and a text's bytes as the platform keeps them,
//!   for the app's Show in Finder, its restart and its second start.
//! - [`settings`]: the settings schema's types, a setting and its kinds and [`Choice`]
//!   (`settings::Choice`); the [`Store`] (`settings::Store`), which reads and writes
//!   `settings.toml` through a [`Storage`] (`settings::Storage`); and, behind the `codegen`
//!   feature, the generator that each owner's build script runs on the schema,
//!   `data/settings.schema.toml` in the workspace's top-level `data/` (decision 45).
//! - [`wire`]: serde helpers for the session protocol's types (decision 108): ids read
//!   from text, `io::Error`, `io::ErrorKind` and NaN.
//! - `variables`, behind the `variables` feature, which the export and the library turn
//!   on (decision 85): darktable's variables, the patterns' text an export's path and an
//!   import's folders share, and `Places`, the person's folders and name they read.
//!
//! [`Choice`]: settings::Choice
//! [`Store`]: settings::Store
//! [`Storage`]: settings::Storage

#[cfg(any(feature = "build", test))]
pub mod build;
#[cfg(any(feature = "cache", test))]
pub mod cache;
#[cfg(any(feature = "download", test))]
pub mod download;
#[cfg(any(feature = "folders", test))]
pub mod folders;
pub mod fs;
#[cfg(any(feature = "jobs", test))]
pub mod jobs;
#[cfg(feature = "log")]
pub mod log;
#[cfg(any(feature = "machine", test))]
pub mod machine;
mod platform;
#[cfg(any(feature = "process", test))]
pub mod process;
pub mod settings;
#[cfg(any(feature = "testing", test))]
pub mod testing;
#[cfg(any(feature = "update", test))]
pub mod update;
#[cfg(any(feature = "variables", test))]
pub mod variables;
pub mod wire;
