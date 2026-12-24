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

//! A test's hooks, for the library's tests and, through the `testing` feature, its
//! clients': a raw marked as not on the disk ([`evict`]), as a cloud provider leaves a file
//! it has freed, so a test needs no cloud provider; a count of the library's reads of
//! each raw's bytes ([`reads`]): its fingerprint, its embedded picture and its EXIF; and a
//! folder taken for a volume's mount point ([`mount`]), so a temporary tree stands in for
//! a camera card without a mount; a destination's ask with a wait of the test's own
//! ([`ask_folder_waiting`]), so a test of a share that hangs is short; and a server on
//! 127.0.0.1 the sample photos are looked up and downloaded from ([`Server`]), so a test
//! never reaches the Internet, with the zips it serves made here ([`zip_of`], [`sha256`]).

use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// The raws marked as not on the disk.
static EVICTED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Each read of a raw's bytes, by its path.
static READS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The folders taken for volumes' mount points.
static MOUNTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Marks the raw at `path` as not on the disk: [`crate::thumbnails::raw_state`] says so until
/// [`restore`].
pub fn evict(path: &Path) {
    let mut evicted = EVICTED.lock().unwrap_or_else(PoisonError::into_inner);
    evicted.push(path.to_owned());
}

/// Marks the raw at `path` as on the disk again.
pub fn restore(path: &Path) {
    let mut evicted = EVICTED.lock().unwrap_or_else(PoisonError::into_inner);
    evicted.retain(|evicted| evicted != path);
}

/// Whether the raw at `path` is marked as not on the disk.
pub(crate) fn evicted(path: &Path) -> bool {
    let evicted = EVICTED.lock().unwrap_or_else(PoisonError::into_inner);
    evicted.iter().any(|evicted| evicted == path)
}

/// Counts a read of the raw at `path`, made as the library reads it.
pub(crate) fn read(path: &Path) {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads.push(path.to_owned());
}

/// How many times the library has read the raw at `path`, whether the read succeeded or
/// not.
pub fn reads(path: &Path) -> usize {
    let reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads.iter().filter(|read| *read == path).count()
}

/// Takes the folder at `root` for a volume's mount point:
/// [`crate::import::source::mount_point`] gives it for `root` and every path inside it
/// until [`unmount`], so a tree with `DCIM` at `root` is a camera card.
pub fn mount(root: &Path) {
    let mut mounts = MOUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    mounts.push(root.to_owned());
}

/// Takes the folder at `root` for a volume's mount point no more.
pub fn unmount(root: &Path) {
    let mut mounts = MOUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    mounts.retain(|mount| mount != root);
}

/// [`crate::volumes::ask_folder`], waiting `wait` in place of its 2 s.
pub fn ask_folder_waiting<T: Send + 'static>(
    folder: &Path,
    mounts: Option<&[crate::volumes::Mount]>,
    wait: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    crate::volumes::ask_folder_waiting(folder, mounts, wait, work)
}

/// The folder taken for the mount point of the volume `path` is on, the innermost where
/// several hold it; `None` where none does.
pub(crate) fn mount_of(path: &Path) -> Option<PathBuf> {
    let mounts = MOUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    (mounts.iter())
        .filter(|mount| path.starts_with(mount))
        .max_by_key(|mount| mount.components().count())
        .cloned()
}

/// A server on 127.0.0.1 answering each connection with `status` and the next body, a
/// `HEAD` its `Content-Length` alone, then stopping: whatever path is asked, so [`url`]
/// stands in for [`samples::DOWNLOADS`] and for a file's address alike.
///
/// [`url`]: Server::url
/// [`samples::DOWNLOADS`]: crate::samples::DOWNLOADS
pub struct Server {
    pub url: String,
    /// Each request's first line, as `HEAD /file/photos-1/SHA256SUMS HTTP/1.1`.
    thread: JoinHandle<Vec<String>>,
}

impl Server {
    /// A server answering each connection with 200 and the next of `bodies`.
    pub fn start(bodies: Vec<Vec<u8>>) -> Self {
        Self::answering("200 OK", bodies)
    }

    /// A server answering each connection with `status`, as `404 Not Found`, and the next
    /// of `bodies`.
    pub fn answering(status: &'static str, bodies: Vec<Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port on 127.0.0.1");
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for body in bodies {
                let (mut stream, _) = listener.accept().expect("a connection");
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let head = request.starts_with("HEAD ");
                // The client may stop reading: a failed write is fine.
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .and_then(|()| {
                    if head {
                        Ok(())
                    } else {
                        stream.write_all(&body)
                    }
                });
                requests.push(request.trim_end().to_owned());
            }
            requests
        });
        Self { url, thread }
    }

    /// Waits until every body was asked for, and returns each request's first line.
    pub fn done(self) -> Vec<String> {
        self.thread.join().expect("the server's thread")
    }
}

/// A zip of these entries, a name ending `/` a folder, deflated.
///
/// # Panics
///
/// Where the zip cannot be written in memory.
#[must_use]
pub fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        if let Some(folder) = name.strip_suffix('/') {
            zip.add_directory(folder, options).unwrap();
        } else {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

/// `bytes`' SHA-256, in lowercase.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
pub(crate) use fixtures::{Volume, before_1970, folder, preserved};

/// Held by each test that holds the system's list of the volumes' read
/// ([`crate::listing::stall::hold`]) while it counts the reads running, and by every read
/// of the list that is not such a test's ([`crate::volumes::mounts`],
/// [`crate::volumes::free_space`]) while it runs, so no other test's read is among the
/// ones the holder counts, nor stuck behind its hold.
#[cfg(test)]
pub(crate) static LIST_HELD: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// The fixtures two modules' tests share: the operations' and the thumbnails', Import's and
/// its check's, the operations' and the sidecar's.
#[cfg(test)]
mod fixtures {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, UNIX_EPOCH};

    use tempfile::TempDir;

    use crate::sidecar::{self, COPIES_VERSION, Document, Entry};

    fn write_sidecar(dir: &Path, raw: &str, document: &Document) {
        sidecar::write_xml(&sidecar::path_for(&dir.join(raw)), &document.to_xml()).unwrap();
    }

    fn edited() -> Document {
        let mut document = Document::new("test");
        document.entries.push(Entry::Operation {
            operation: "exposure".to_owned(),
            schema: Some(1),
            params: vec![("exposure".to_owned(), "1".to_owned())],
            instance: None,
        });
        document
    }

    /// A folder with a photo of each edit state, two other raws and subfolders.
    pub(crate) fn folder() -> TempDir {
        let dir = TempDir::new().unwrap();
        for raw in ["A.RAF", "B.CR3", "C.NEF", "D.ARW", "E.DNG", "F.ORF"] {
            fs::write(dir.path().join(raw), [0u8; 4]).unwrap();
        }
        write_sidecar(dir.path(), "B.CR3", &edited());
        let mut newer = edited();
        newer.version = COPIES_VERSION + 1;
        write_sidecar(dir.path(), "C.NEF", &newer);
        fs::write(sidecar::path_for(&dir.path().join("D.ARW")), "not xml").unwrap();
        write_sidecar(dir.path(), "E.DNG", &Document::new("test"));
        fs::write(dir.path().join("notes.txt"), "").unwrap();
        for sub in ["Day 10", "day 2", ".hidden", "Archive"] {
            fs::create_dir(dir.path().join(sub)).unwrap();
        }
        dir
    }

    /// A volume standing in for a mount, its mount point `root` taken for one
    /// ([`super::mount`]), with `folders` and a raw, `IMG_0001.CR3`, in each; a camera card
    /// where `DCIM` is among them. Taken for one no more as it is dropped.
    pub(crate) struct Volume {
        _dir: TempDir,
        pub(crate) root: PathBuf,
    }

    impl Volume {
        pub(crate) fn new(name: &str, folders: &[&str]) -> Volume {
            let dir = TempDir::new().unwrap();
            let root = dir.path().join(name);
            for folder in folders {
                fs::create_dir_all(root.join(folder)).unwrap();
                fs::write(root.join(folder).join("IMG_0001.CR3"), [0u8; 4]).unwrap();
            }
            super::mount(&root);
            Volume { _dir: dir, root }
        }
    }

    impl Drop for Volume {
        fn drop(&mut self) {
            super::unmount(&self.root);
        }
    }

    /// Dates the file at `path` a day before 1970.
    pub(crate) fn before_1970(path: &Path) {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(UNIX_EPOCH - Duration::from_secs(86_400))
            .unwrap();
    }

    /// `xmpMM:PreservedFileName`, keeping the camera name `name`, as darktable writes it.
    pub(crate) fn preserved(name: &str) -> crate::xmp::Property {
        let name_of = crate::xmp::Name::new(
            "xmpMM",
            "http://ns.adobe.com/xap/1.0/mm/",
            "PreservedFileName",
        );
        crate::xmp::Property::simple(name_of, name)
    }
}
