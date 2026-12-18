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

//! `apertrust-mcp`: an MCP server over stdio, which an agent's MCP client launches
//! (decision 108). stdout carries JSON-RPC alone; the log and the debug domains, `-d`, go
//! to stderr, as every binary's do.
//!
//! `--headless` is required: it runs a session of its own in this process, holding the
//! user data folder's `instance.lock` while it runs, so the app refuses to start on that
//! folder meanwhile, and it is refused on a folder the app, or another headless run, holds.
//! Joining the running app's session is not built yet. It reads the engine's settings,
//! `[engine]`, from `settings.toml` in its user data folder, `--conf` over them, and never
//! writes them.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, anyhow};
use apertrust_base::folders::instance::{LOCK, Lock, try_lock};
use apertrust_base::folders::{self, Folders, Given};
use apertrust_base::settings::{Declared, FileStorage, Overrides, Store};
use apertrust_engine::gpu;
use apertrust_engine::settings::{self as engine, Flags};
use apertrust_mcp::server::Server;
use apertrust_mcp::{Adapter, Headless, Level};
use clap::Parser;
use rmcp::ServiceExt as _;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Apertrust's MCP server: an agent edits a photo with Apertrust over stdio"
)]
struct Cli {
    /// Run a session of its own, in this process, rather than joining the running app's,
    /// which is not built yet: required. It holds the user data folder while it runs, so
    /// the app cannot start on it meanwhile.
    #[arg(long)]
    headless: bool,
    /// The access the agent is granted: view, reading the photo, its edit and its
    /// renders; or edit, changing the open photo's edit too and undoing its own changes.
    #[arg(long, value_enum, default_value = "view")]
    access: Level,
    /// Switch on a debug domain, as darktable's -d, on stderr: gpu, raw, pipe, perf,
    /// memory or settings; `all` for every one, `verbose` for more detail. Repeat for more.
    /// With a domain on, a banner naming the build comes first.
    #[arg(short = 'd', long = "debug", value_name = "DOMAIN")]
    debug: Vec<String>,
    /// The user data folder, whose settings.toml gives the engine's settings, read and
    /// never written, and whose instance.lock it holds. In place of
    /// APERTRUST_USER_DATA_DIR's, else the platform's. A leading ~ is the home folder. The
    /// last given counts.
    #[arg(
        long,
        value_name = "DIR",
        visible_aliases = ["config-dir", "configdir"],
        overrides_with = "user_data_dir"
    )]
    user_data_dir: Option<PathBuf>,
    /// The cache folder, in place of APERTRUST_CACHE_DIR's, else the user data folder's
    /// cache when that is given, else the platform's. Nothing is written there yet. The last
    /// given counts.
    #[arg(
        long,
        value_name = "DIR",
        visible_alias = "cachedir",
        overrides_with = "cache_dir"
    )]
    cache_dir: Option<PathBuf>,
    /// Set an engine setting for this run only, as darktable's --conf, never written: KEY
    /// is its id in settings.toml, such as engine.memory_budget, and VALUE as the file
    /// holds it. Repeat for more; the last for one key counts.
    #[arg(long, value_name = "KEY=VALUE")]
    conf: Vec<String>,
}

/// What the banner and `--version` list this binary as built with.
fn build(program: &apertrust_base::log::Program) -> Vec<apertrust_base::log::Item> {
    vec![
        apertrust_base::log::wgpu(program, gpu::backends()),
        apertrust_base::log::rawler(program),
        apertrust_base::log::kernels(program),
    ]
}

fn main() -> ExitCode {
    if apertrust_base::log::version_asked() {
        let program = apertrust_base::program!();
        apertrust_base::log::print_version(program, &build(&program));
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("apertrust-mcp: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let _logging = apertrust_base::log::init(&cli.debug)?;
    apertrust_base::log::starting(apertrust_base::program!(), build);
    // `--conf`'s values, checked against the engine's settings before anything is read: one
    // it cannot take stops it, as a usage error, with clap's exit status, 2 (decision 43).
    let registry: Vec<&'static dyn Declared> = engine::registry::ALL.to_vec();
    let overrides = match Overrides::read(&cli.conf, &registry) {
        Ok(overrides) => overrides,
        Err(error) => {
            eprintln!("apertrust-mcp: {error}");
            return Ok(ExitCode::from(2));
        }
    };
    if !cli.headless {
        eprintln!(
            "apertrust-mcp: joining the running Apertrust is not built yet; start it with \
             --headless for a session of its own"
        );
        return Ok(ExitCode::from(2));
    }
    let given = cli.user_data_dir.clone().map(|folder| Given {
        flag: folders::flag_named(&folders::FLAGS, std::env::args_os()),
        folder,
    });
    let cache = cli.cache_dir.clone().map(|folder| Given {
        flag: folders::flag_named(&folders::CACHE_FLAGS, std::env::args_os()),
        folder,
    });
    let folders =
        Folders::find(given, cache, apertrust_base::program!().dev).map_err(|e| anyhow!("{e}"))?;
    // Held for the whole run; the system lets it go as the process ends.
    let _lock = match folders.as_ref().map(Folders::user_data) {
        Some(user_data) => {
            let canonical = std::fs::canonicalize(user_data)
                .map_err(|e| anyhow!("{}: {e}", user_data.display()))?;
            match try_lock(&canonical.join(LOCK)) {
                Lock::Taken(lock) => Some(lock),
                Lock::Held => {
                    eprintln!(
                        "apertrust-mcp: Apertrust or an assistant has the user data folder {} \
                         open; close it, or give apertrust-mcp a --user-data-dir of its own",
                        canonical.display()
                    );
                    return Ok(ExitCode::FAILURE);
                }
                Lock::Unusable(why) => {
                    tracing::warn!(target: "settings", "no instance lock, the app may start beside this run: {why}");
                    None
                }
            }
        }
        None => None,
    };
    let store = match &folders {
        Some(folders) => Store::read_only(&FileStorage::new(folders.settings()), &registry),
        None => Store::nowhere(&registry),
    }
    .with_overrides(&overrides);
    let options = engine::Options::read(&store, &Flags::default());
    let version = apertrust_base::program!().version;
    let headless = Headless::start(&options, version)?;
    let server = Server::new(Adapter::new(headless, cli.access), version);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let running = server
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| anyhow!("{e}"))?;
        running.waiting().await.map_err(|e| anyhow!("{e}"))?;
        Ok::<_, anyhow::Error>(())
    })?;
    Ok(ExitCode::SUCCESS)
}
