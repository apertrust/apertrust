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

//! What the engine's tests share across its modules (decision 119): [`Hold`], which holds a
//! job's step until the test lets it go, and a photo's folder of a test's own, [`scratch`]
//! and [`remove`].

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Holds the first step of an export's render, on the engine thread, as a long step
/// would: it tells the test it has begun, then waits for the test's permit, or for the
/// permit's sender to drop. Or, made by [`Hold::refusing`], holds nothing and has the
/// GPU refuse every render that reads a tile back. Made [`Hold::telling_strips`], it
/// also tells the strip each photo's operations before the tiles were planned with.
#[derive(Debug, Clone)]
pub struct Hold {
    began: Sender<()>,
    permit: Arc<Mutex<Receiver<()>>>,
    refuse: bool,
    strips: Option<Sender<Option<u64>>>,
    last_chunk: bool,
}

impl PartialEq for Hold {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.permit, &other.permit)
    }
}

impl Hold {
    /// The hold, what it tells as it begins, and its permit.
    pub fn new() -> (Hold, Receiver<()>, Sender<()>) {
        let (began, begun) = mpsc::channel();
        let (permit, permits) = mpsc::channel();
        let permit_lock = Arc::new(Mutex::new(permits));
        let hold = Hold {
            began,
            permit: permit_lock,
            refuse: false,
            strips: None,
            last_chunk: false,
        };
        (hold, begun, permit)
    }

    /// This hold, given to a folder's reading, holding it once its last chunk or its
    /// failure is claimed, before it is sent, in place of before it begins.
    pub fn holding_last_chunk(self) -> Hold {
        Hold {
            last_chunk: true,
            ..self
        }
    }

    pub(crate) fn holds_last_chunk(&self) -> bool {
        self.last_chunk
    }

    /// This hold, telling through what it returns, for each photo in turn, the strip
    /// its operations before the tiles were planned with ([`crate::export::Hand::strip`]).
    pub fn telling_strips(self) -> (Hold, Receiver<Option<u64>>) {
        let (strips, told) = mpsc::channel();
        let strips = Some(strips);
        (Hold { strips, ..self }, told)
    }

    pub(crate) fn chose(&self, strip: Option<u64>) {
        if let Some(strips) = &self.strips {
            let _ = strips.send(strip);
        }
    }

    /// A hold that refuses every render reading a tile back
    /// ([`crate::export_job::testing::Refused`]).
    pub fn refusing() -> Hold {
        let (hold, _, _) = Hold::new();
        Hold {
            refuse: true,
            ..hold
        }
    }

    pub(crate) fn refuses(&self) -> bool {
        self.refuse
    }

    pub(crate) fn wait(&self) {
        let _ = self.began.send(());
        let _ = self
            .permit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
    }

    /// [`Hold::wait`], ending early once `cancelled` answers true, as a job's cancel
    /// ends a wait: false then.
    pub(crate) fn wait_unless(&self, cancelled: impl Fn() -> bool) -> bool {
        let _ = self.began.send(());
        let permit = self.permit.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if cancelled() {
                return false;
            }
            match permit.recv_timeout(std::time::Duration::from_millis(5)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => return true,
            }
        }
    }
}

/// A photo's path in a folder of the test's own, emptied first.
pub fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("apertrust-session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory.join("synthetic.ARW")
}

/// Removes `path`'s folder, trying again for a while should a write still under way,
/// the edit writer's temporary file beside the edit, land in it meanwhile.
pub fn remove(path: &Path) {
    let folder = path.parent().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => return,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("removing {}: {error}", folder.display()),
        }
    }
}
