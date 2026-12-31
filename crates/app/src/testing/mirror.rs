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

//! The mirror the app starts with, the photo and values the session tells it, and a real
//! session feeding one, for the tests of every module that reads the mirror.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use apertrust_engine::session::{ControlValue, Photo, Values};

use crate::jobs;
use crate::mirror::{Mirror, Shown};
use crate::testing::paths::rooted;

pub(crate) fn photo(open: u64) -> Photo {
    Photo {
        path: rooted("/photos/a.ARW"),
        open,
        camera: String::new(),
        width: 84,
        height: 62,
        view_only: None,
        exposure_time: None,
        aperture: None,
        focal_length: None,
        exif: Box::default(),
        format: "ARW".to_owned(),
        file_size: 0,
        sensor: [0, 0],
        // A colour raw with a colour matrix, as the session opens one, so White Balance's
        // auto adjust can search its light (decision 156).
        image: Box::new(apertrust_tools::testing::image()),
    }
}

/// The exposure tool with Exposure at `exposure`, reported after `through` commands.
pub(crate) fn report(exposure: f32, through: u64) -> Values {
    use apertrust_engine::session::{ControlState, ToolState};
    Values {
        tools: vec![ToolState {
            tool: "exposure",
            always_on: false,
            off: false,
            enabled: true,
            edited: exposure != 0.0,
            hidden: false,
            view: None,
            controls: vec![ControlState {
                control: "exposure",
                value: ControlValue::Number(exposure),
                default: ControlValue::Number(0.0),
                mark: None,
                available: true,
                options: Vec::new(),
                range: None,
                visible: true,
                label_value: None,
            }],
            presets: Vec::new(),
            views: Vec::new(),
            computed: Vec::new(),
            readouts: Vec::new(),
            actions: Vec::new(),
            warnings: Vec::new(),
            turned: false,
            stage: None,
            worked: Vec::new(),
            unavailable: Vec::new(),
            notes: Vec::new(),
        }],
        settings: Vec::new(),
        edited: exposure != 0.0,
        through,
        extent: [84, 62],
        live: true,
        styles: Vec::new(),
    }
}

pub(crate) fn mirror() -> Mirror {
    Mirror::new(apertrust_tools::TOOLS, jobs::Mirror::new(None))
}

/// A real session on the test's GPU, its raws synthetic (`session::testing`), whose
/// events the mirror takes in as the app does; `None` with no adapter.
pub(crate) struct Live {
    pub(crate) session: apertrust_engine::session::Session,
    /// The session's device, which draws its frames as the window does.
    pub(crate) gpu: apertrust_engine::gpu::GpuContext,
    wakes: std::sync::mpsc::Receiver<()>,
    pub(crate) mirror: Mirror,
    /// What the Tools panel showed, whether a picture, and the photo's path, after each
    /// event, a state shown again left out.
    pub(crate) seen: Vec<(Shown, bool, Option<PathBuf>)>,
}

impl Live {
    pub(crate) fn start() -> Option<Live> {
        use apertrust_engine::gpu::{GpuContext, GpuOptions};
        let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
            eprintln!("no GPU adapter: a session needs one");
            return None;
        };
        let (woken, wakes) = std::sync::mpsc::channel();
        let session = apertrust_engine::session::testing::start(
            gpu.clone(),
            apertrust_operations::OPERATIONS,
            apertrust_tools::TOOLS,
            "0.4.0+12~g1a2b3c4",
            move || {
                let _ = woken.send(());
            },
        );
        session.send(apertrust_engine::session::Command::Resize {
            width: 64,
            height: 48,
        });
        Some(Live {
            session,
            gpu,
            wakes,
            mirror: mirror(),
            seen: Vec::new(),
        })
    }

    /// Asks for the photo at `path`, as the app does.
    pub(crate) fn open(&mut self, path: &Path) -> u64 {
        let command = apertrust_engine::session::Command::Open(path.to_owned());
        let open = self.session.send(command);
        self.mirror.opening(path.to_owned(), open, Instant::now());
        open
    }

    /// Takes in the session's events until the photo is live with its first frame.
    pub(crate) fn until_live(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(600);
        while !(self.mirror.live() && self.mirror.frame.is_some()) {
            assert!(Instant::now() < deadline, "live in time: {:?}", self.seen);
            let _ = self.wakes.recv_timeout(Duration::from_millis(50));
            for event in self.session.events() {
                self.mirror.apply(event);
                let m = &self.mirror;
                let state = (
                    m.shown(),
                    m.picture().is_some(),
                    m.photo.path().map(Path::to_owned),
                );
                if self.seen.last() != Some(&state) {
                    self.seen.push(state);
                }
            }
        }
    }

    /// Takes in the session's events until `done` holds of the mirror.
    pub(crate) fn until(&mut self, done: impl Fn(&Mirror) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(600);
        while !done(&self.mirror) {
            assert!(
                Instant::now() < deadline,
                "in time: {:?}",
                self.mirror.history
            );
            let _ = self.wakes.recv_timeout(Duration::from_millis(50));
            for event in self.session.events() {
                self.mirror.apply(event);
            }
        }
    }

    /// Exposure's `control` as the session last reported it.
    pub(crate) fn exposure(&self, control: &str) -> Option<ControlValue> {
        let state = (self.mirror.values.tools.iter()).find(|m| m.tool == "exposure")?;
        let shown = state.controls.iter().find(|c| c.control == control)?;
        Some(shown.value.clone())
    }
}

/// A folder of the test's own, emptied first.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("apertrust-mirror-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
