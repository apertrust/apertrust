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

//! The downloader (decision 129), behind the `download` feature: every file Apertrust
//! downloads, a [`Pinned`] file the build names by its URL, size and SHA-256, and the short
//! answers it reads, over HTTPS with rustls on ring and Mozilla's certificates, built in.
//!
//! - [`Downloader`], one per program, made with its version, which its `User-Agent`
//!   names; blocking, so it runs on its caller's thread, a job's
//!   (decision 57).
//! - [`Downloader::fetch`] writes a pinned file to its destination through a partial file
//!   beside it, `NAME.HHHHHHHHHHHH.part` with the SHA-256's first 12 hex digits, resumed
//!   with a range request where the server answers one (206), else started again. The size
//!   is checked as the bytes arrive, more than pinned refused at once, the SHA-256 at the
//!   end; a wrong one deletes the partial file. The file is then synced and renamed into
//!   place ([`crate::fs`]). It reports its progress and asks its `cancel` between reads; a
//!   cancel keeps the partial file for the next fetch. A partial file of the destination
//!   under another SHA-256, a file published again since, is removed first.
//! - [`Downloader::read`] reads a short answer whole, such as a release's `SHA256SUMS`, up
//!   to a limit; [`Downloader::size`] asks a file's size with a `HEAD`, its
//!   `Content-Length` after any redirect.
//! - Connect and read timeouts; a few tries more with a growing pause after a 5xx, 408 or
//!   429, a timeout or a dropped connection, never after another 4xx.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::http::{StatusCode, header};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::fs::Retry;

/// How long a connection may take, its TLS handshake included.
const CONNECT: Duration = Duration::from_secs(15);
/// How long a read may wait for the server, the answer's headers or each read of its body.
const READ: Duration = Duration::from_secs(30);
/// Tries after the first, where the server or the connection failed for a moment.
const RETRIES: u32 = 3;
/// The pause before the first try again, doubled before each next; short in the tests.
const BACKOFF: Duration = if cfg!(test) {
    Duration::from_millis(5)
} else {
    Duration::from_secs(1)
};
/// How much of the body is read, written and hashed at a time.
const CHUNK: usize = 64 * 1024;

/// A file the build names: where it is, fixed to a release or a commit, never "latest" or a
/// branch, its size in bytes and its SHA-256, 64 hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pinned<'a> {
    pub url: &'a str,
    pub size: u64,
    pub sha256: &'a str,
}

/// Why a download or a read failed, as a person needs to be told.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The pin's SHA-256 is not 64 hex digits: a mistake in the build or its caller.
    #[error("{sha256:?} is not a SHA-256 of 64 hex digits")]
    Pin { sha256: String },
    /// No connection to the server: its name not found, the connection refused, dropped or
    /// timed out, or TLS failed, after the tries again where they help.
    #[error("cannot reach {url}: {reason}")]
    Connection { url: String, reason: String },
    /// The server answered with something else than the file: not found, refused, or
    /// still failing after the tries again.
    #[error("{url} answered {status}")]
    Status { url: String, status: u16 },
    /// The file is not the size pinned: `received` bytes arrived, more than pinned or
    /// fewer as the server ended it. Its partial file is deleted.
    #[error("{url} is not the {expected} bytes expected: {received} arrived")]
    Size {
        url: String,
        expected: u64,
        received: u64,
    },
    /// The file's SHA-256 is not the one pinned. Its partial file is deleted.
    #[error("{url}'s SHA-256 is {received}, not the {expected} expected")]
    Checksum {
        url: String,
        expected: String,
        received: String,
    },
    /// A short answer was longer than its limit.
    #[error("{url}'s answer is longer than {limit} bytes")]
    TooLong { url: String, limit: u64 },
    /// The server gave no size for the file.
    #[error("{url} gives no size")]
    NoSize { url: String },
    /// The caller cancelled; a fetch's partial file is kept for the next.
    #[error("cancelled")]
    Cancelled,
    /// A file could not be read, written or renamed.
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
}

/// What one try ended with: a failure worth another try, or the end.
enum Failed {
    Again(Error),
    Final(Error),
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Failed::Final(error)
    }
}

/// Every download's client: one agent, its connections and settings.
#[derive(Debug, Clone)]
pub struct Downloader {
    agent: Agent,
}

impl Downloader {
    /// A downloader for the program of `version` (`Program::version`), its `User-Agent`
    /// `Apertrust/<version>`.
    #[expect(
        deprecated,
        reason = "ring is decision 129's provider; rustls 0.23.48 deprecates it for its lack \
                  of post-quantum key exchange, so TLS agrees on a classical one"
    )]
    pub fn new(version: &str) -> Self {
        // The one place that sets rustls's cryptography provider: ring (decision 129).
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(format!("Apertrust/{version}"))
            .timeout_connect(Some(CONNECT))
            .timeout_recv_response(Some(READ))
            .timeout_per_read(Some(READ))
            .tls_config(tls)
            .build()
            .new_agent();
        Self { agent }
    }

    /// Downloads `file` to `destination`, in a folder that exists, replacing a file there.
    /// `progress` is given the bytes done and the total as they arrive, `cancel` asked
    /// between reads and pauses.
    pub fn fetch(
        &self,
        file: &Pinned,
        destination: &Path,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        let partial = partial(file, destination)?;
        remove_stale_partials(&partial);
        retrying(file.url, cancel, || {
            self.fetch_once(file, &partial, progress, cancel)
        })?;
        // The checked file, synced, as a temporary of the safe write's, renamed into place,
        // or deleted where the rename fails. Opened to write, which Windows' sync needs.
        let temp = OpenOptions::new()
            .write(true)
            .open(&partial)
            .and_then(|done| crate::fs::sync(&done).map(|()| done))
            .and_then(|done| {
                let path = tempfile::TempPath::try_from_path(&partial)?;
                Ok(tempfile::NamedTempFile::from_parts(done, path))
            })
            .map_err(|source| Error::File {
                path: partial.clone(),
                source,
            })?;
        crate::fs::persist_retrying(temp, destination, Retry::platform(), |temp, path| {
            temp.persist(path)
        })
        .map_err(|failed| Error::File {
            path: destination.to_path_buf(),
            source: failed.error,
        })?;
        Ok(())
    }

    /// One try: the partial file continued or started again, then checked.
    fn fetch_once(
        &self,
        file: &Pinned,
        partial: &Path,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> Result<(), Failed> {
        let file_error = |source| Error::File {
            path: partial.to_path_buf(),
            source,
        };
        let mut have = match fs::metadata(partial) {
            Ok(meta) => meta.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
            Err(error) => return Err(file_error(error).into()),
        };
        if have > file.size {
            fs::remove_file(partial).map_err(file_error)?;
            have = 0;
        }
        let mut hash = Sha256::new();
        if have == file.size {
            // A whole file a stopped fetch left before its rename: only its check is left.
            hash_file(partial, &mut hash).map_err(file_error)?;
            return check(file, partial, hash);
        }

        let mut request = self.agent.get(file.url);
        if have > 0 {
            request = request.header(header::RANGE, format!("bytes={have}-"));
        }
        let response = request.call().map_err(|error| failed(file.url, error))?;
        let status = response.status();
        let mut out = match status {
            StatusCode::PARTIAL_CONTENT if have > 0 => {
                if !range_starts_at(response.headers(), have) {
                    // Another range than asked: started again on the next try.
                    fs::remove_file(partial).map_err(file_error)?;
                    return Err(Failed::Again(Error::Status {
                        url: file.url.to_owned(),
                        status: status.as_u16(),
                    }));
                }
                hash_file(partial, &mut hash).map_err(file_error)?;
                OpenOptions::new()
                    .append(true)
                    .open(partial)
                    .map_err(file_error)?
            }
            StatusCode::OK => {
                have = 0;
                File::create(partial).map_err(file_error)?
            }
            _ => return Err(status_failed(file.url, status)),
        };

        progress(have, file.size);
        let mut body = response.into_body().into_reader();
        let mut buffer = vec![0; CHUNK];
        loop {
            if cancel() {
                return Err(Error::Cancelled.into());
            }
            let read = match body.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(failed(file.url, ureq::Error::from(error))),
            };
            let bytes = &buffer[..read];
            have += read as u64;
            if have > file.size {
                drop(out);
                return Err(wrong_size(file, partial, have).into());
            }
            out.write_all(bytes).map_err(file_error)?;
            hash.update(bytes);
            progress(have, file.size);
        }
        out.flush().map_err(file_error)?;
        drop(out);
        if have != file.size {
            return Err(wrong_size(file, partial, have).into());
        }
        check(file, partial, hash)
    }

    /// Reads the answer at `url` whole, refused where it is longer than `limit` bytes.
    pub fn read(&self, url: &str, limit: u64) -> Result<Vec<u8>, Error> {
        retrying(url, &|| false, || {
            let response = self
                .agent
                .get(url)
                .call()
                .map_err(|error| failed(url, error))?;
            let status = response.status();
            if status != StatusCode::OK {
                return Err(status_failed(url, status));
            }
            let mut bytes = Vec::new();
            response
                .into_body()
                .into_reader()
                .take(limit.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|error| failed(url, ureq::Error::from(error)))?;
            if bytes.len() as u64 > limit {
                return Err(Error::TooLong {
                    url: url.to_owned(),
                    limit,
                }
                .into());
            }
            Ok(bytes)
        })
    }

    /// The size in bytes of the file at `url`, its `Content-Length` as a `HEAD` answers,
    /// after any redirect; an answer with none is an error, as is one that is no number,
    /// which ureq refuses as a connection's.
    pub fn size(&self, url: &str) -> Result<u64, Error> {
        retrying(url, &|| false, || {
            let response = self
                .agent
                .head(url)
                .call()
                .map_err(|error| failed(url, error))?;
            let status = response.status();
            if status != StatusCode::OK {
                return Err(status_failed(url, status));
            }
            let size = response
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|length| length.to_str().ok())
                .and_then(|length| length.parse().ok());
            size.ok_or_else(|| {
                Error::NoSize {
                    url: url.to_owned(),
                }
                .into()
            })
        })
    }
}

/// The partial file of `file` beside `destination`: its name, a dot, the SHA-256's first
/// 12 hex digits and `.part`. The SHA-256 is checked here, so the name holds no separator.
fn partial(file: &Pinned, destination: &Path) -> Result<PathBuf, Error> {
    let sha256 = file.sha256;
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::Pin {
            sha256: sha256.to_owned(),
        });
    }
    let Some(name) = destination.file_name() else {
        return Err(Error::File {
            path: destination.to_path_buf(),
            source: io::ErrorKind::InvalidInput.into(),
        });
    };
    let mut name = name.to_owned();
    name.push(format!(".{}.part", sha256[..12].to_ascii_lowercase()));
    Ok(destination.with_file_name(name))
}

/// Removes the partial files beside `partial` of its destination under another SHA-256,
/// `NAME.HHHHHHHHHHHH.part` as [`partial`] names them: a file published again since takes
/// another name, so an older one would never be resumed and never go. A file that cannot be
/// removed is warned of and left.
fn remove_stale_partials(partial: &Path) {
    let (Some(folder), Some(ours)) = (partial.parent(), partial.file_name()) else {
        return;
    };
    let Some(ours) = ours.to_str() else {
        return;
    };
    // `NAME.`, the name before the 12 digits and `.part`.
    let Some(prefix) =
        (ours.strip_suffix(".part")).and_then(|named| named.get(..named.len().saturating_sub(12)))
    else {
        return;
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let digits = name
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(".part"));
        let stale = digits.is_some_and(|digits| {
            digits.len() == 12 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
        if stale
            && name != ours
            && let Err(error) = fs::remove_file(entry.path())
        {
            tracing::warn!("download: an older partial file not removed: {error}");
        }
    }
}

/// Runs `once` until it succeeds, fails for good or has had its tries again, pausing
/// before each, twice as long each time, and asking `cancel` while it pauses.
fn retrying<T>(
    url: &str,
    cancel: &dyn Fn() -> bool,
    mut once: impl FnMut() -> Result<T, Failed>,
) -> Result<T, Error> {
    let mut pause = BACKOFF;
    for _ in 0..RETRIES {
        match once() {
            Ok(done) => return Ok(done),
            Err(Failed::Final(error)) => return Err(error),
            Err(Failed::Again(error)) => {
                tracing::debug!("download: {error}; trying {url} again");
            }
        }
        let until = Instant::now() + pause;
        while Instant::now() < until {
            if cancel() {
                return Err(Error::Cancelled);
            }
            std::thread::sleep(pause.min(Duration::from_millis(50)));
        }
        pause *= 2;
    }
    match once() {
        Ok(done) => Ok(done),
        Err(Failed::Again(error) | Failed::Final(error)) => Err(error),
    }
}

/// A status other than the file's: tried again where it is the server's for a moment,
/// 5xx, 408 (timeout) or 429 (too many requests), never another 4xx.
fn status_failed(url: &str, status: StatusCode) -> Failed {
    let error = Error::Status {
        url: url.to_owned(),
        status: status.as_u16(),
    };
    if status.is_server_error()
        || status == StatusCode::REQUEST_TIMEOUT
        || status == StatusCode::TOO_MANY_REQUESTS
    {
        Failed::Again(error)
    } else {
        Failed::Final(error)
    }
}

/// ureq's failure as a connection's: tried again where it timed out or dropped.
fn failed(url: &str, error: ureq::Error) -> Failed {
    let again = match &error {
        ureq::Error::Timeout(_) => true,
        ureq::Error::Io(error) => matches!(
            error.kind(),
            io::ErrorKind::TimedOut
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::BrokenPipe
                | io::ErrorKind::UnexpectedEof
        ),
        _ => false,
    };
    let error = Error::Connection {
        url: url.to_owned(),
        reason: error.to_string(),
    };
    if again {
        Failed::Again(error)
    } else {
        Failed::Final(error)
    }
}

/// Whether a 206's `Content-Range` starts at `start`, the range asked.
fn range_starts_at(headers: &ureq::http::HeaderMap, start: u64) -> bool {
    headers
        .get(header::CONTENT_RANGE)
        .and_then(|range| range.to_str().ok())
        .and_then(|range| range.strip_prefix("bytes "))
        .and_then(|range| range.split_once('-'))
        .is_some_and(|(first, _)| first.trim().parse() == Ok(start))
}

/// The wrong size's error, its partial file deleted.
fn wrong_size(file: &Pinned, partial: &Path, received: u64) -> Error {
    if let Err(source) = remove(partial) {
        return Error::File {
            path: partial.to_path_buf(),
            source,
        };
    }
    Error::Size {
        url: file.url.to_owned(),
        expected: file.size,
        received,
    }
}

/// The whole partial file's SHA-256 against the pin's, deleted where they differ.
fn check(file: &Pinned, partial: &Path, hash: Sha256) -> Result<(), Failed> {
    let received = hex(&hash.finalize());
    if received.eq_ignore_ascii_case(file.sha256) {
        return Ok(());
    }
    remove(partial).map_err(|source| Error::File {
        path: partial.to_path_buf(),
        source,
    })?;
    Err(Error::Checksum {
        url: file.url.to_owned(),
        expected: file.sha256.to_ascii_lowercase(),
        received,
    }
    .into())
}

/// Hashes the file at `path` into `hash`.
fn hash_file(path: &Path, hash: &mut Sha256) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; CHUNK];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => hash.update(&buffer[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// Removes the file at `path`, already gone or not.
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// `bytes` as lowercase hex digits.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests;
