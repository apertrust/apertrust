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

//! The Apertrust Guide's screenshots (`docs/gui.md`, Testing), rendered by the app's own
//! frame rather than taken by hand, so they follow the app: run on demand, never with the
//! tests,
//!
//! ```sh
//! APERTRUST_GUIDE_SHOTS=OUT APERTRUST_SAMPLE_PHOTOS=FOLDER \
//!     cargo test --release -p apertrust guide_screenshots -- --ignored
//! ```
//!
//! Both are absolute paths: the tests run in `crates/app`, which a relative one would be
//! read from, so the run refuses one.
//!
//! The sample photos' folder is copied into a folder of the run's own and opened there, as
//! `apertrust FOLDER` opens it, by a real session on the GPU, so the Browser shows their
//! thumbnails and the Viewer the bread, `DSC3697.NEF`, rendered; nothing is written beside
//! the photos given. Each shot is drawn in the default dark theme at 2x, on Linux's frame,
//! in a window of a laptop's size, cut to the part of the window its page explains, an
//! accessibility node's rectangle, and written as `OUT/<name>.png`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

use apertrust_engine::gpu::{GpuContext, SubmitGate};
use apertrust_engine::session::{Session, ViewOptions};

use super::*;
use crate::folder::Folder;

/// The variables naming the folder to write the shots into and the sample photos' folder.
const SHOTS_FOLDER: &str = "APERTRUST_GUIDE_SHOTS";
const SAMPLES_FOLDER: &str = "APERTRUST_SAMPLE_PHOTOS";

/// The photo the Viewer shows: the set's main photo, the bread.
const PHOTO: &str = "DSC3697.NEF";

/// The window, in points, a laptop's, at two pixels a point.
const SIZE: egui::Vec2 = egui::vec2(1440.0, 900.0);
const SCALE: f32 = 2.0;

/// How long the run waits for one thing the session does: the folder listed, or the photo
/// rendered with every thumbnail in sight.
const WAIT: Duration = Duration::from_secs(300);

/// The frames in a row the scene must stay settled for, with no event, before a shot is
/// taken: two seconds of the harness's clock, past any fade.
const QUIET: usize = 8;

/// A shot of the Guide's: its file's name, by the Guide's page and part, what is done to
/// the scene before it, and the part of the window it is cut to.
struct Shot {
    name: &'static str,
    scene: fn(&mut Harness<'_, Bench>),
    part: fn(&Harness<'_, Bench>) -> egui::Rect,
}

const SHOTS: [Shot; 1] = [Shot {
    name: "toolbar",
    scene: |_| {},
    part: toolbar::<Bench>,
}];

#[test]
#[ignore = "renders the Guide's screenshots on demand: APERTRUST_GUIDE_SHOTS, APERTRUST_SAMPLE_PHOTOS"]
fn guide_screenshots() {
    let (Some(out), Some(photos)) = (given(SHOTS_FOLDER), given(SAMPLES_FOLDER)) else {
        panic!(
            "the screenshot run needs {SHOTS_FOLDER}, the folder to write the shots into, \
             and {SAMPLES_FOLDER}, the unpacked sample photos' folder"
        );
    };
    let began = Instant::now();
    std::fs::create_dir_all(&out).expect("the shots' folder");
    let own = crate::testing::settings::Folder::new("guide-screenshots");
    let folder = apertrust_library::samples::destination(&own.0);
    copy(&photos, &folder);

    let device = apertrust_ui::testing::render_state_with(apertrust_engine::gpu::device_descriptor);
    let gpu = GpuContext {
        adapter: device.adapter.clone(),
        device: device.device.clone(),
        queue: device.queue.clone(),
        gate: SubmitGate::default(),
    };
    let (woken, wakes) = mpsc::channel();
    let session = Session::start(
        gpu,
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        apertrust_base::program!().version,
        ViewOptions::default(),
        None,
        move || {
            let _ = woken.send(());
        },
    );
    let arrived = Rc::new(Cell::new(0));
    let watched = Watched {
        session,
        arrived: arrived.clone(),
    };
    let mut harness = live_bench(device, Box::new(watched), vec![folder], SIZE, SCALE);
    let waiting = Waiting {
        wakes,
        arrived,
        quiet: 1,
    };
    waiting.until(&mut harness, "the folder listed", |h| cell(h).is_some());
    cell(&harness).expect("the photo's cell").click();
    // The pointer gone once it has clicked, so no shot shows what it hovers.
    harness.event(egui::Event::PointerGone);
    let waiting = Waiting {
        quiet: QUIET,
        ..waiting
    };
    waiting.until(&mut harness, "the photo and the thumbnails", settled);
    eprintln!(
        "guide screenshots: the scene settled in {:?}",
        began.elapsed()
    );

    for shot in SHOTS {
        (shot.scene)(&mut harness);
        waiting.until(&mut harness, shot.name, settled);
        let image = harness.render().expect("the window rendered");
        let part = (shot.part)(&harness) * harness.ctx.pixels_per_point();
        let path = out.join(format!("{}.png", shot.name));
        let size = [image.width(), image.height()];
        write(image.as_raw(), size, part, &path);
        eprintln!("guide screenshots: {}", path.display());
    }
    eprintln!("guide screenshots: done in {:?}", began.elapsed());
}

/// The real session, counting the events the frame drains, so the run sees when it has
/// nothing more to say.
struct Watched {
    session: Session,
    arrived: Rc<Cell<usize>>,
}

impl SessionLink for Watched {
    fn send(&self, command: Command) -> u64 {
        self.session.send(command)
    }

    fn sender(&self) -> crate::task::Sender {
        SessionLink::sender(&self.session)
    }

    fn values_due(&self) -> u64 {
        self.session.values_due()
    }

    fn events(&self) -> Vec<Event> {
        let events = self.session.events();
        self.arrived.set(self.arrived.get() + events.len());
        events
    }
}

/// Frames run until the scene is as wanted, the session quiet.
struct Waiting {
    /// The session's wakes, called as events arrive.
    wakes: Receiver<()>,
    /// The events the frame has drained, from [`Watched`].
    arrived: Rc<Cell<usize>>,
    /// The frames in a row the scene must hold for, with no event.
    quiet: usize,
}

impl Waiting {
    /// Runs frames until `done` has held for [`Waiting::quiet`] frames in a row with no
    /// event, between frames waiting for the session's next wake or a moment for the app's
    /// own threads; fails naming `what` past [`WAIT`].
    fn until(
        &self,
        harness: &mut Harness<'_, Bench>,
        what: &str,
        done: fn(&Harness<'_, Bench>) -> bool,
    ) {
        let deadline = Instant::now() + WAIT;
        let mut held = 0;
        while held < self.quiet {
            self.arrived.set(0);
            harness.step();
            held = if self.arrived.get() == 0 && done(harness) {
                held + 1
            } else {
                0
            };
            assert!(
                Instant::now() < deadline,
                "{what}: not there within {WAIT:?}, the photo {:?}, live {}, the Browser {:?}",
                harness.state().mirror.photo.path(),
                harness.state().mirror.live(),
                browsed(harness),
            );
            let _ = self.wakes.recv_timeout(Duration::from_millis(50));
        }
    }
}

/// The Browser's cell of [`PHOTO`], once the folder lists it.
fn cell<'h>(harness: &'h Harness<'_, Bench>) -> Option<egui_kittest::Node<'h>> {
    harness.query_by_role_and_label(Role::ListItem, PHOTO)
}

/// Whether [`PHOTO`] is shown live, its frame rendered, and every cell the Browser draws
/// has its thumbnail.
fn settled(harness: &Harness<'_, Bench>) -> bool {
    let mirror = &harness.state().mirror;
    let shown = mirror.photo.asked().and_then(Path::file_name) == Some(PHOTO.as_ref())
        && mirror.live()
        && (mirror.frame.as_ref()).is_some_and(|frame| !frame.detail_pending);
    let browsed = browsed(harness);
    shown && browsed.is_some_and(|b| b.listed && b.drawn > 0 && b.without_thumbnail.is_empty())
}

/// What the Browser shows of the open folder.
#[derive(Debug)]
struct Browsed {
    /// Whether the folder is listed whole.
    listed: bool,
    /// How many of its photos' cells are drawn.
    drawn: usize,
    /// The photos whose cells are drawn with no thumbnail yet.
    without_thumbnail: Vec<String>,
}

/// What the Browser shows of the open folder; none with no folder open.
fn browsed(harness: &Harness<'_, Bench>) -> Option<Browsed> {
    let Folder::Open(listing) = &harness.state().mirror.folder.folder else {
        return None;
    };
    let photo = |name: &String| listing.photos.iter().any(|photo| photo.name == *name);
    let drawn: Vec<String> = (harness.query_all_by_role(Role::ListItem))
        .filter_map(|cell| cell.accesskit_node().label())
        .filter(photo)
        .collect();
    let has = |name: &String| listing.thumbnails.keys().any(|(photo, _)| photo == name);
    Some(Browsed {
        listed: listing.done,
        drawn: drawn.len(),
        without_thumbnail: drawn.into_iter().filter(|name| !has(name)).collect(),
    })
}

/// The absolute path the variable `variable` names, if it is set.
fn given(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    assert!(
        path.is_absolute(),
        "{variable} must be an absolute path, not {}: the tests run in crates/app",
        path.display()
    );
    Some(path)
}

/// Copies the folder `from`, with what is inside it, to `to`.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the photos' copy");
    let entries = std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    for entry in entries {
        let entry = entry.expect("an entry");
        let path = entry.path();
        let target = to.join(entry.file_name());
        if entry.file_type().expect("its type").is_dir() {
            copy(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

/// Writes `part`, in pixels, of the RGBA image `pixels`, `size` pixels large, as a PNG at
/// `path`.
fn write(pixels: &[u8], [width, height]: [u32; 2], part: egui::Rect, path: &Path) {
    let clamp = |at: f32, most: u32| (at.max(0.0) as u32).min(most);
    let (left, top) = (
        clamp(part.left().floor(), width),
        clamp(part.top().floor(), height),
    );
    let (right, bottom) = (
        clamp(part.right().ceil(), width),
        clamp(part.bottom().ceil(), height),
    );
    assert!(
        left < right && top < bottom,
        "{part:?} outside {width} × {height}"
    );
    let row = |y: u32| {
        let start = ((y * width + left) * 4) as usize;
        &pixels[start..start + ((right - left) * 4) as usize]
    };
    let cut: Vec<u8> = (top..bottom).flat_map(row).copied().collect();
    let file = std::fs::File::create(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), right - left, bottom - top);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a PNG header");
    writer.write_image_data(&cut).expect("the PNG's pixels");
    writer.finish().expect("the PNG's end");
}
