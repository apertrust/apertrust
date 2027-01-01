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

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use apertrust_export::png;
use apertrust_export::settings::OnConflict;
use apertrust_operations::OPERATIONS;
use apertrust_tools::ControlValue;
use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
use apertrust_tools::testing::{self as tools, Sample, UNKNOWN_CAMERA_NOTE, UnknownCamera};

use super::*;
use crate::export::export_at;
use crate::jobs::{JobEvent, JobId, Progress, Queue, State};
use crate::session::open::{self, Metadata, Mosaic};
use crate::session::{Command, Session, SessionError, TEST_WAIT, TestCommand, ViewOptions};
use crate::testing::gpu;
use crate::testing::{Card as CameraCard, darktable_title, path_in, sidecar_title};

/// The build the tests' sessions record.
const BUILD: &str = "0.4.0+12~g1a2b3c4";

/// The tools the tests edit with: `Sample`'s brightness moves exposure.
const TOOLS: &[&dyn ProcessingTool] = &[&Sample];

/// The tools a warp's test edits with: Rotate and perspective's rotation warps.
const WARPING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];

/// The tools crate's synthetic photo, whatever the path, as the session's tests load
/// it, or the wide one for a raw called `wide.ARW` ([`photo`]); one called `broken.ARW`
/// cannot be read.
fn synthetic(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    if path.ends_with("broken.ARW") {
        return Err(SessionError::NotAMosaic);
    }
    let (image, size, mosaic) = photo(path);
    Ok(open::testing::photo(image, size, mosaic))
}

/// The synthetic photo the tests' loader gives for `path`, its context, its sensor and
/// its mosaic: the tools crate's, 96 × 72 photosites, or for `wide.ARW` the same
/// gradient on 1100 × 72, its image 1088 × 62, wider than a job's largest tile and
/// small enough for the budget to render whole.
fn photo(path: &Path) -> (ImageContext, [u32; 2], Vec<u16>) {
    if !path.ends_with("wide.ARW") {
        return (tools::image(), [96, 72], tools::mosaic());
    }
    let [width, height] = [1100, 72];
    let mut camera = tools::image().camera.expect("a raw's");
    camera.width = width;
    camera.crop = [2, 2, 1096, 68];
    camera.declared = [6, 4, 1088, 62];
    let image = ImageContext {
        camera: Some(camera),
        ..ImageContext::full(1088, 62)
    };
    let mosaic = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let c = [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize] as f32;
            let level =
                0.1 + 0.6 * x as f32 / width as f32 + 0.1 * c + 0.2 * y as f32 / height as f32;
            (level.min(1.0) * 4000.0).round() as u16
        })
        .collect();
    (image, [width, height], mosaic)
}

/// A folder of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("apertrust-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The names in `folder`, sorted.
fn listed(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The temporary files of exports in `folder`.
fn temporaries(folder: &Path) -> Vec<String> {
    let temporary = |name: &String| name.starts_with(".~") && name.ends_with(".tmp");
    listed(folder).into_iter().filter(temporary).collect()
}

/// An export of `photos` as 8-bit PNGs into `folder`, by name, at full size.
fn export(photos: &[&Path], folder: &Path) -> Command {
    Command::Export {
        photos: photos.iter().map(|p| p.to_path_buf()).collect(),
        settings: ExportSettings {
            path: path_in(folder, "$(FILE.NAME)"),
            on_conflict: OnConflict::CreateUniqueFilename,
            format: Format::Png(png::Options::default()),
            size: Request::default(),
        },
        places: Places::default(),
    }
}

fn brightness(value: f32, done: bool) -> Command {
    Command::SetControl {
        tool: "sample".to_owned(),
        control: "brightness".to_owned(),
        value: ControlValue::Number(value),
        done,
    }
}

/// The synthetic photo's edit with `Sample`'s brightness at `value`.
fn edit_at(value: Option<f32>) -> Edit {
    let mut edit = Edit::default();
    if let Some(value) = value {
        let number = ControlValue::Number(value);
        let image = tools::image();
        edit.set_control(
            &Sample,
            "brightness",
            number,
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
    }
    edit
}

/// The PNG an export of the synthetic photo with brightness at `value` writes: rendered
/// as an export alone renders it and encoded in memory, so the same process stamps the
/// same profile.
fn expected(gpu: &GpuContext, value: Option<f32>) -> Vec<u8> {
    expected_of(gpu, Path::new("a.ARW"), value)
}

/// [`expected`] for the synthetic photo the loader gives for `path`: rendered whole
/// where the budget allows it, as `apertrust-cli export --runs` renders it.
fn expected_of(gpu: &GpuContext, path: &Path, value: Option<f32>) -> Vec<u8> {
    let (image, size, mosaic) = photo(path);
    encoded(gpu, &edit_at(value), TOOLS, &image, size, &mosaic, path)
}

/// The synthetic photo's edit rotated 3°, which warps it.
fn rotated() -> Edit {
    let mut edit = Edit::default();
    let number = ControlValue::Number(3.0);
    let image = tools::image();
    edit.set_control(
        &RotateAndPerspective,
        "rotation",
        number,
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit
}

/// The PNG an export of the synthetic photo [`rotated`] writes, its warp sampling with
/// `choice`.
fn expected_rotated(gpu: &GpuContext, choice: WarpInterpolator) -> Vec<u8> {
    let path = Path::new("a.ARW");
    let (image, size, mosaic) = photo(path);
    let image = ImageContext {
        warp_interpolator: choice,
        ..image
    };
    encoded(gpu, &rotated(), WARPING, &image, size, &mosaic, path)
}

/// `edit` with `tools` on `mosaic`, rendered whole as an export alone renders it and
/// encoded as an 8-bit PNG in memory.
fn encoded(
    gpu: &GpuContext,
    edit: &Edit,
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
    [width, height]: [u32; 2],
    mosaic: &[u16],
    path: &Path,
) -> Vec<u8> {
    let instances = edit::instances(edit, OPERATIONS, tools, image)
        .all()
        .unwrap();
    let input = GpuImage::upload_mosaic(gpu, width, height, mosaic).unwrap();
    let tiling = Tiling::Auto {
        budget: pipeline::BUDGET,
    };
    let exported = export_at(gpu, &instances, image, input, tiling, None);
    let exported = pollster::block_on(exported).unwrap();
    assert_eq!(
        exported.tiles,
        1,
        "the budget renders {} whole",
        path.display()
    );
    let ImageDesc { width, height, .. } = exported.desc;
    let mut bytes = Vec::new();
    let image = Image::new(&exported.pixels, width, height).unwrap();
    Format::Png(png::Options::default())
        .write(image, &mut bytes)
        .unwrap();
    bytes
}

/// A session as a client holds it, with every event it has sent so far.
struct Client {
    session: Session,
    wakes: Receiver<()>,
    events: Vec<Event>,
}

impl Client {
    fn start(gpu: &GpuContext) -> Self {
        Client::with(gpu, TOOLS, ViewOptions::default())
    }

    /// A session editing with `tools` that renders as `view` says.
    fn with(
        gpu: &GpuContext,
        tools: &'static [&'static dyn ProcessingTool],
        view: ViewOptions,
    ) -> Self {
        Client::among(gpu, OPERATIONS, tools, view)
    }

    /// [`Client::with`], with `operations` in place of every operation's.
    fn among(
        gpu: &GpuContext,
        operations: &'static [&'static dyn Operation],
        tools: &'static [&'static dyn ProcessingTool],
        view: ViewOptions,
    ) -> Self {
        let (woken, wakes) = mpsc::channel();
        let wake = move || {
            let _ = woken.send(());
        };
        let session = Session::spawn(
            gpu.clone(),
            operations,
            tools,
            BUILD,
            view,
            None,
            Arc::new(wake),
            open::testing::loading(synthetic),
        );
        Self {
            session,
            wakes,
            events: Vec::new(),
        }
    }

    /// A session with `path` open, its first frame shown.
    fn beside_a_viewport(gpu: &GpuContext, path: &Path) -> Self {
        let mut client = Client::start(gpu);
        client.send(Command::Resize {
            width: 64,
            height: 48,
        });
        client.send(Command::Open(path.to_owned()));
        // An edit takes a change once the photo is live (decision 77).
        client.until(|e| matches!(e, Event::Values(values) if values.live));
        let sent = client.send(brightness(0.5, false));
        client.frame(sent);
        client
    }

    fn send(&self, command: Command) -> u64 {
        self.session.send(command)
    }

    /// Reads events until one of them, of all so far, satisfies `last`.
    fn until(&mut self, last: impl Fn(&Event) -> bool) {
        while !self.events.iter().any(&last) {
            self.wakes
                .recv_timeout(TEST_WAIT)
                .unwrap_or_else(|_| panic!("still waiting, {} events heard", self.events.len()));
            self.events.extend(self.session.events());
        }
    }

    /// Waits for a frame that includes the command numbered `sent`.
    fn frame(&mut self, sent: u64) {
        self.until(|e| matches!(e, Event::Frame(frame) if frame.through >= sent));
    }

    /// Waits for the job the command numbered `command` started to be added.
    fn job(&mut self, command: u64) -> JobId {
        let added = |e: &Event| match e {
            Event::Job {
                event: JobEvent::Added { job, .. },
                command: Some(sent),
            } if *sent == command => Some(*job),
            _ => None,
        };
        self.until(|e| added(e).is_some());
        self.events.iter().find_map(added).unwrap()
    }

    /// Waits for `job` to end, and returns its own events.
    fn ended(&mut self, job: JobId) -> Vec<JobEvent> {
        self.until(|e| ends(e, job));
        self.of_job(job)
    }

    fn of_job(&self, job: JobId) -> Vec<JobEvent> {
        let events = self.events.iter().filter_map(|e| match e {
            Event::Job { event, .. } if event.job() == job => Some(event.clone()),
            _ => None,
        });
        events.collect()
    }

    /// `job`'s statuses, in order.
    fn exported(&self, job: JobId) -> Vec<ExportStatus> {
        let events = self.events.iter().filter_map(|e| match e {
            Event::Export { job: own, status } if *own == job => Some(status.clone()),
            _ => None,
        });
        events.collect()
    }

    /// Where in the events the first that `wanted` accepts is.
    fn at(&self, wanted: impl Fn(&Event) -> bool) -> usize {
        self.events.iter().position(wanted).expect("the event came")
    }
}

/// Whether `event` is `job`'s end.
fn ends(event: &Event, job: JobId) -> bool {
    matches!(
        event,
        Event::Job {
            event: JobEvent::Ended { job: own, .. },
            ..
        } if *own == job
    )
}

/// Whether `event` is `job`'s move to `state`.
fn moves(event: &Event, job: JobId, state: State) -> bool {
    matches!(
        event,
        Event::Job {
            event: JobEvent::State { job: own, state: moved },
            ..
        } if *own == job && *moved == state
    )
}

/// The photos' results, in order.
fn results(statuses: &[ExportStatus]) -> Vec<&PhotoResult> {
    statuses
        .iter()
        .filter_map(|status| match status {
            ExportStatus::Done { result, .. } => Some(result),
            _ => None,
        })
        .collect()
}

fn summary(statuses: &[ExportStatus]) -> Summary {
    match statuses.last() {
        Some(ExportStatus::Finished(summary)) => *summary,
        other => panic!("no counts: {other:?}"),
    }
}

#[test]
fn three_photos_the_live_one_among_them_export_beside_a_viewport() {
    let gpu = gpu();
    let folder = scratch("three");
    let [a, live, b] = ["a.ARW", "live.ARW", "b.ARW"].map(|name| folder.join(name));
    // `b`'s edit is the one saved beside it.
    let saved = edit_at(Some(1.0));
    sidecar::write(&sidecar::path_for(&b), &saved, OPERATIONS, TOOLS, BUILD).unwrap();
    let out = folder.join("out");
    let mut client = Client::beside_a_viewport(&gpu, &live);
    let command = client.send(export(&[&a, &live, &b], &out));
    let job = client.job(command);
    // The viewport goes on beside it.
    let sent = client.send(Command::Resize {
        width: 80,
        height: 60,
    });
    client.frame(sent);
    let own = client.ended(job);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Finished,
                failure: None,
                ..
            })
        ),
        "{own:?}"
    );
    let statuses = client.exported(job);
    let all = Summary {
        written: 3,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), all);
    // Each from its own edit: `a` none, the live photo the session's, `b` its file's.
    let photos = [
        ("a.png", None),
        ("live.png", Some(0.5)),
        ("b.png", Some(1.0)),
    ];
    for (result, (name, value)) in results(&statuses).into_iter().zip(photos) {
        let PhotoResult::Written {
            path,
            width,
            height,
            tiles,
            newer,
            notes,
        } = result
        else {
            panic!("{name}: {result:?}");
        };
        assert_eq!(path, &out.join(name));
        assert_eq!((*width, *height, *tiles, *newer), (84, 62, 1, false));
        // No operation of Sample's notes anything.
        assert_eq!(notes, &[]);
        let bytes = std::fs::read(path).unwrap();
        assert!(bytes == expected(&gpu, value), "{name} differs");
    }
    assert_eq!(listed(&out), ["a.png", "b.png", "live.png"]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// An export plans on its job's worker with `ImageContext::defer_setup` false (decision
/// 179): its operations' `prepare` does the setup work itself, the photo written from
/// it, and no setup job runs.
#[test]
fn an_export_does_its_operations_setup_itself() {
    use crate::session::testing::Deferring;
    let gpu = gpu();
    let folder = scratch("setup");
    let photo = folder.join("a.ARW");
    let out = folder.join("out");
    let deferring = Deferring::new();
    let operations = deferring.among(OPERATIONS);
    let mut client = Client::among(&gpu, operations, TOOLS, ViewOptions::default());
    let command = client.send(export(&[&photo], &out));
    let job = client.job(command);
    client.ended(job);
    let written = Summary {
        written: 1,
        ..Summary::default()
    };
    assert_eq!(summary(&client.exported(job)), written);
    assert!(deferring.inline() > 0);
    assert_eq!((deferring.deferred(), deferring.runs()), (0, 0));
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Each photo's result names its export plan's notes by the tool that owns their
/// instance (decision 171): a photo whose camera lensfun's database lacks is written
/// uncorrected, Lens correction's Lensfun method noting so, in tiles as in one, the open
/// photo's from the session's edit and another's from its sidecar.
#[test]
fn a_written_photo_carries_its_notes_by_tool() {
    let gpu = gpu();
    let folder = scratch("notes");
    let photos = ["a.ARW", "wide.ARW"].map(|name| folder.join(name));
    let out = folder.join("out");
    let mut client = Client::with(&gpu, &[&UnknownCamera], ViewOptions::default());
    // The tool on in each photo's edit: the wide photo's saved beside it, then the open
    // photo's in the session's memory.
    for photo in [&photos[1], &photos[0]] {
        let open = client.send(Command::Open(photo.clone()));
        client
            .until(|e| matches!(e, Event::Values(values) if values.live && values.through >= open));
        let on = client.send(Command::Enable {
            tool: "unknown_camera".to_owned(),
            on: true,
        });
        client.until(|e| matches!(e, Event::Values(values) if values.through >= on));
    }
    let command = client.send(export(&[&photos[0], &photos[1]], &out));
    let job = client.job(command);
    client.ended(job);
    let statuses = client.exported(job);
    let expected = ToolNote {
        tool: "unknown_camera",
        note: apertrust_plugin::Note {
            id: "camera_not_found",
            kind: apertrust_plugin::NoteKind::NotApplied,
            text: UNKNOWN_CAMERA_NOTE.to_owned(),
        },
    };
    let results = results(&statuses);
    assert_eq!(results.len(), 2, "{statuses:?}");
    for (result, (name, tiled)) in results
        .into_iter()
        .zip([("a.png", false), ("wide.png", true)])
    {
        let PhotoResult::Written {
            path, tiles, notes, ..
        } = result
        else {
            panic!("{name}: {result:?}");
        };
        assert_eq!(path, &out.join(name));
        assert_eq!(*tiles > 1, tiled, "{name}: {tiles} tiles");
        assert!(path.is_file(), "{name}");
        assert_eq!(notes, std::slice::from_ref(&expected), "{name}");
    }
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A job's operations before the tiles take row strips only beside a live frame: with
/// no photo open one step, with a photo but no viewport's size one step, and with both
/// strips of [`STRIP_BINDING`], each chosen as that photo's render is planned, so a
/// photo opened under way changes the next photo's, not its own; and every file is the
/// same.
#[test]
fn a_job_steps_its_raw_stage_in_strips_only_beside_a_live_frame() {
    let gpu = gpu();
    let folder = scratch("live-frame");
    let photos = ["a.ARW", "b.ARW", "c.ARW"].map(|name| folder.join(name));
    let out = folder.join("out");
    let mut client = Client::start(&gpu);
    let (hold, begun, permit) = crate::testing::Hold::new();
    let (hold, strips) = hold.telling_strips();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let command = client.send(export(&[&photos[0], &photos[1], &photos[2]], &out));
    let job = client.job(command);
    // Each photo's first render step holds the engine thread, its strip chosen before:
    // the first with no photo open, the photo opened as it waits; the second with no
    // viewport's size, given as it waits; the third beside both.
    let mut chosen = Vec::new();
    let between = [
        Some(Command::Open(folder.join("live.ARW"))),
        Some(Command::Resize {
            width: 64,
            height: 48,
        }),
        None,
    ];
    for command in between {
        begun.recv_timeout(TEST_WAIT).unwrap();
        chosen.push(strips.try_recv().expect("chosen as the render was planned"));
        if let Some(command) = command {
            client.send(command);
        }
        permit.send(()).unwrap();
    }
    assert_eq!(chosen, [None, None, Some(STRIP_BINDING)]);
    client.ended(job);
    let statuses = client.exported(job);
    let written = Summary {
        written: 3,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), written);
    let expected = expected(&gpu, None);
    for name in ["a.png", "b.png", "c.png"] {
        let bytes = std::fs::read(out.join(name)).unwrap();
        assert!(bytes == expected, "{name} differs");
    }
    drop(permit);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A photo the budget renders whole the job renders in tiles of at most
/// [`LARGEST_TILE`], and its file is the whole render's, byte for byte.
#[test]
fn a_job_tiles_a_photo_the_budget_renders_whole_and_writes_the_same_file() {
    let gpu = gpu();
    let folder = scratch("tiled");
    let wide = folder.join("wide.ARW");
    let out = folder.join("out");
    let mut client = Client::beside_a_viewport(&gpu, &folder.join("live.ARW"));
    let command = client.send(export(&[&wide], &out));
    let job = client.job(command);
    client.ended(job);
    let statuses = client.exported(job);
    let [
        PhotoResult::Written {
            path,
            width,
            height,
            tiles,
            ..
        },
    ] = results(&statuses)[..]
    else {
        panic!("{statuses:?}");
    };
    // 1088 across in tiles of at most 1024: two, the second 64 across.
    assert_eq!((*width, *height), (1088, 62));
    assert_eq!(*tiles, 1088_usize.div_ceil(LARGEST_TILE as usize));
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes == expected_of(&gpu, &wide, None), "the file differs");
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A render the GPU refuses in the step that reads its tile back fails the photo, its
/// file never written, though the step had finished and its readback was mapped; the
/// job ends failed with it, its cause, photo and file, and offers to try it again.
#[test]
fn a_refused_readback_render_fails_the_photo_and_writes_no_file() {
    let gpu = gpu();
    let folder = scratch("refused");
    let out = folder.join("out");
    let photo = folder.join("a.ARW");
    let mut client = Client::start(&gpu);
    client.send(Command::Test(TestCommand::HoldExport(
        crate::testing::Hold::refusing(),
    )));
    let command = client.send(export(&[&photo], &out));
    let job = client.job(command);
    let own = client.ended(job);
    let statuses = client.exported(job);
    let [PhotoResult::Failed(failure)] = results(&statuses)[..] else {
        panic!("{statuses:?}");
    };
    assert_eq!(failure.cause, Cause::Render, "{failure:?}");
    assert!(failure.message.contains("the GPU"), "{failure:?}");
    assert!(listed(&out).is_empty(), "{:?}", listed(&out));
    let Some(JobEvent::Ended {
        state: State::Finished,
        outcome: Some(outcome),
        failure: Some(ended),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    assert_eq!(ended.cause, "render");
    assert_eq!(ended.item.as_ref(), Some(&photo));
    assert_eq!(ended.file, Some(out.join("a.png")));
    assert_eq!(ended.reason, failure.message);
    assert_eq!(outcome.id, "job-export-failed-outcome");
    assert_eq!(offers, &[Offer::Retry { items: 1 }]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_cancel_mid_photo_leaves_no_temporary_file() {
    let gpu = gpu();
    let folder = scratch("cancel");
    let mut client = Client::start(&gpu);
    let (hold, begun, permit) = crate::testing::Hold::new();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let photos = [folder.join("a.ARW"), folder.join("b.ARW")];
    let command = client.send(export(&[&photos[0], &photos[1]], &folder));
    let job = client.job(command);
    // The first photo's render has begun: its file is being written beside its name.
    begun.recv_timeout(TEST_WAIT).unwrap();
    assert_eq!(temporaries(&folder).len(), 1, "{:?}", listed(&folder));
    client.send(Command::CancelJob { job });
    permit.send(()).unwrap();
    let own = client.ended(job);
    // Cancelled, as its outcome says, with no Try again for the photos not reached.
    let outcome = Message::new("job-export-cancelled")
        .with("written", 0)
        .with("skipped", 0)
        .with("failed", 0)
        .with("total", 2);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Cancelled,
                outcome: Some(said),
                failure: None,
                offers,
                ..
            }) if *said == outcome && offers.is_empty()
        ),
        "{own:?}"
    );
    let statuses = client.exported(job);
    let cancelled = Summary {
        not_reached: 2,
        cancelled: true,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), cancelled);
    assert!(results(&statuses).is_empty(), "{statuses:?}");
    // Nothing under a photo's name, and no temporary file.
    assert!(listed(&folder).is_empty(), "{:?}", listed(&folder));
    drop(permit);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A cancel after a photo failed ends the job cancelled, with that photo's failure and
/// no Try again.
#[test]
fn a_cancel_after_a_failed_photo_offers_no_retry() {
    let gpu = gpu();
    let folder = scratch("cancel-failed");
    let mut client = Client::start(&gpu);
    let (hold, begun, permit) = crate::testing::Hold::new();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let photos = [folder.join("broken.ARW"), folder.join("a.ARW")];
    let command = client.send(export(&[&photos[0], &photos[1]], &folder));
    let job = client.job(command);
    // The raw that cannot be read has failed; the second photo's render has begun.
    begun.recv_timeout(TEST_WAIT).unwrap();
    client.send(Command::CancelJob { job });
    permit.send(()).unwrap();
    let own = client.ended(job);
    let Some(JobEvent::Ended {
        state: State::Cancelled,
        outcome: Some(outcome),
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end cancelled with a failure: {own:?}");
    };
    assert_eq!(failure.cause, "unreadable", "{failure:?}");
    assert_eq!(failure.item.as_ref(), Some(&photos[0]));
    let cancelled = Message::new("job-export-cancelled")
        .with("written", 0)
        .with("skipped", 0)
        .with("failed", 1)
        .with("total", 2);
    assert_eq!(outcome, &cancelled);
    assert!(offers.is_empty(), "{offers:?}");
    // Nor has the session a retry for it.
    let retry = client.send(Command::RetryJob { job });
    client.until(|e| not_retryable(e, retry, job));
    drop(permit);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// An export whose path is refused before any photo ends failed with the pattern's
/// cause, and offers no Try again: the same settings would be refused again.
#[test]
fn a_refused_export_offers_no_retry() {
    let gpu = gpu();
    let folder = scratch("refused-pattern");
    let mut client = Client::start(&gpu);
    let Command::Export {
        photos,
        mut settings,
        places,
    } = export(&[&folder.join("a.ARW")], &folder)
    else {
        unreachable!("an export");
    };
    settings.path = path_in(&folder, "$(NO.SUCH.VARIABLE)");
    let command = client.send(Command::Export {
        photos,
        settings,
        places,
    });
    let job = client.job(command);
    let own = client.ended(job);
    let Some(JobEvent::Ended {
        state: State::Finished,
        outcome: Some(outcome),
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    assert_eq!(failure.cause, "pattern", "{failure:?}");
    assert_eq!(failure.item, None);
    assert_eq!(outcome.id, "job-export-failed-outcome");
    assert!(offers.is_empty(), "{offers:?}");
    let refused = Summary {
        not_reached: 1,
        ..Summary::default()
    };
    assert_eq!(summary(&client.exported(job)), refused);
    // Nor has the session a retry for it.
    let retry = client.send(Command::RetryJob { job });
    client.until(|e| not_retryable(e, retry, job));
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A destination folder that does not answer, as on a share that hangs, stops the job
/// before any photo within the bound it is asked in, while its ask still hangs: failed with
/// the cause that says so, nothing made or written, every photo left for Try again, which
/// exports them once the folder answers.
#[test]
fn a_destination_that_does_not_answer_stops_the_job_before_any_photo_within_the_bound() {
    // The ask's wait, and how long the folder hangs: an ask with no bound takes all of it.
    // The job also reads the system's mounts, within 2 s of their own.
    const WAIT: Duration = Duration::from_millis(50);
    const HANG: Duration = Duration::from_secs(10);
    let gpu = gpu();
    let folder = scratch("not-answering");
    let photos = ["a.ARW", "b.ARW", "c.ARW"].map(|name| folder.join(name));
    let out = folder.join("out");
    let mut client = Client::start(&gpu);
    client.send(Command::Test(TestCommand::HangExportFolder {
        wait: WAIT,
        hang: HANG,
    }));
    let started = Instant::now();
    let command = client.send(export(&[&photos[0], &photos[1], &photos[2]], &out));
    let job = client.job(command);
    let own = client.ended(job);
    let took = started.elapsed();
    assert!(took < HANG / 2, "ended in {took:?}");
    let Some(JobEvent::Ended {
        state: State::Finished,
        outcome: Some(outcome),
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    assert_eq!(failure.cause, "not-answering", "{failure:?}");
    assert_eq!(failure.item, None);
    assert_eq!(
        failure.reason,
        format!("{} is not answering", out.display())
    );
    assert_eq!(outcome.id, "job-export-failed-outcome");
    assert_eq!(offers, &[Offer::Retry { items: 3 }]);
    let stopped = Summary {
        not_reached: 3,
        ..Summary::default()
    };
    let statuses = client.exported(job);
    assert_eq!(summary(&statuses), stopped);
    assert!(results(&statuses).is_empty());
    assert_eq!(listed(&folder), Vec::<String>::new());

    // Try again, the folder answering now, exports every photo.
    let retry = client.send(Command::RetryJob { job });
    let again = client.job(retry);
    let own = client.ended(again);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended { failure: None, offers, .. }) if offers.is_empty()
        ),
        "{own:?}"
    );
    let written = Summary {
        written: 3,
        ..Summary::default()
    };
    assert_eq!(summary(&client.exported(again)), written);
    assert_eq!(listed(&out), ["a.png", "b.png", "c.png"]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The cause is the destination's, so a photo failing so would end the job.
#[test]
fn a_destination_that_does_not_answer_ends_a_job() {
    let failure = Failure::new(Cause::NotAnswering, None, "not answering");
    assert!(failure.destination());
    assert!(failure.ends_job());
}

/// The folder a job asks before it looks in it: the path's up to its first variable or
/// escape, a leading `~` the home folder.
#[test]
fn the_folder_a_job_asks_is_the_path_s_up_to_its_first_variable() {
    let home = Some(Path::new("/home/ana"));
    let asked = |path| asked_folder(path, home);
    let folder = |path: &str| Some(PathBuf::from(path));
    assert_eq!(asked("/out/$(FILE.NAME)"), folder("/out"));
    assert_eq!(asked("/out/photo"), folder("/out"));
    assert_eq!(asked("/out/"), folder("/out"));
    assert_eq!(asked("/out/$(EXIF.YEAR)/$(FILE.NAME)"), folder("/out"));
    assert_eq!(asked("/out/a_$(FILE.NAME)"), folder("/out"));
    assert_eq!(asked("/out/sub\\_1/$(FILE.NAME)"), folder("/out"));
    assert_eq!(asked("/$(FILE.NAME)"), folder("/"));
    assert_eq!(asked("D:/out/$(FILE.NAME)"), folder("D:/out"));
    assert_eq!(asked("~/out/$(FILE.NAME)"), folder("/home/ana/out"));
    assert_eq!(asked("~/$(FILE.NAME)"), folder("/home/ana"));
    assert_eq!(asked("out/$(FILE.NAME)"), folder("out"));
    // Nothing fixed to ask.
    assert_eq!(asked("$(FILE.FOLDER)/out/$(FILE.NAME)"), None);
    assert_eq!(asked("$(FILE.NAME)"), None);
    assert_eq!(asked("photo"), None);
}

#[test]
fn a_session_dropped_with_an_export_in_flight_ends_and_leaves_no_temporary_file() {
    let gpu = gpu();
    let folder = scratch("dropped");
    let client = Client::start(&gpu);
    let (hold, begun, permit) = crate::testing::Hold::new();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let photos = [folder.join("a.ARW"), folder.join("b.ARW")];
    client.send(export(&[&photos[0], &photos[1]], &folder));
    // The first photo's first render step holds the engine thread, its file being
    // written beside its name.
    begun.recv_timeout(TEST_WAIT).unwrap();
    assert_eq!(temporaries(&folder).len(), 1, "{:?}", listed(&folder));
    let Client { session, .. } = client;
    let (ended, done) = mpsc::channel();
    std::thread::spawn(move || {
        drop(session);
        let _ = ended.send(());
    });
    // The step ends; the session's end cancels the export, which can be cancelled.
    permit.send(()).unwrap();
    done.recv_timeout(TEST_WAIT)
        .expect("the session ends with its export in flight");
    assert!(listed(&folder).is_empty(), "{:?}", listed(&folder));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_second_export_waits_queued_behind_the_first() {
    let gpu = gpu();
    let folder = scratch("queued");
    let mut client = Client::start(&gpu);
    let (hold, begun, permit) = crate::testing::Hold::new();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let first = client.send(export(&[&folder.join("a.ARW")], &folder));
    let second = client.send(export(&[&folder.join("b.ARW")], &folder));
    let (first, second) = (client.job(first), client.job(second));
    begun.recv_timeout(TEST_WAIT).unwrap();
    client.until(|e| moves(e, second, State::Queued));
    // The first holds the engine thread in its first step: the second has not run.
    assert!(
        !client
            .events
            .iter()
            .any(|e| moves(e, second, State::Running))
    );
    drop(permit);
    client.ended(second);
    let first_ended = client.at(|e| ends(e, first));
    let second_ran = client.at(|e| moves(e, second, State::Running));
    assert!(first_ended < second_ran, "{:?}", client.events);
    let one = Summary {
        written: 1,
        ..Summary::default()
    };
    for job in [first, second] {
        assert_eq!(summary(&client.exported(job)), one);
    }
    assert_eq!(listed(&folder), ["a.png", "b.png"]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_photo_s_failure_is_its_own_and_the_destination_s_ends_the_job() {
    let gpu = gpu();
    let folder = scratch("destination");
    // A file where the export's folder would be made, so no photo can be written.
    std::fs::write(folder.join("blocker"), b"").unwrap();
    let photos = ["broken.ARW", "a.ARW", "b.ARW"].map(|name| folder.join(name));
    let mut client = Client::start(&gpu);
    let out = folder.join("blocker/out");
    let command = client.send(export(&[&photos[0], &photos[1], &photos[2]], &out));
    let job = client.job(command);
    let own = client.ended(job);
    let Some(JobEvent::Ended {
        state: State::Finished,
        outcome: Some(outcome),
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    // The job's failure is the one that ended it, the folder that cannot be made, not
    // the first photo's; Try again takes the two that failed and the one not reached.
    assert_eq!(failure.item.as_ref(), Some(&photos[1]));
    assert_eq!(failure.file, Some(out.join("a.png")));
    let failed = Message::new("job-export-failed-outcome")
        .with("written", 0)
        .with("skipped", 0)
        .with("failed", 2)
        .with("total", 3);
    assert_eq!(outcome, &failed);
    assert_eq!(offers, &[Offer::Retry { items: 3 }]);
    let statuses = client.exported(job);
    let counts = Summary {
        failed: 2,
        not_reached: 1,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), counts);
    let results = results(&statuses);
    let [
        PhotoResult::Failed(unreadable),
        PhotoResult::Failed(destination),
    ] = results[..]
    else {
        panic!("{results:?}");
    };
    // The raw that cannot be read is that photo's failure, and the job went on.
    assert_eq!(unreadable.cause, Cause::Unreadable);
    assert!(!unreadable.destination());
    // The folder that cannot be made is the destination's, and ends it, its cause the
    // job's.
    assert!(destination.destination(), "{destination:?}");
    assert_eq!(destination.file, Some(out.join("a.png")));
    assert_eq!(failure.cause, destination.cause.id());
    assert_eq!(listed(&folder), ["blocker"]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Whether `event` refuses the command numbered `command` as [`Command::RetryJob`] of
/// `job`, with no retry kept.
fn not_retryable(event: &Event, command: u64, job: JobId) -> bool {
    matches!(
        event,
        Event::Failed(SessionError::Refused { command: refused, error })
            if *refused == command
                && matches!(**error, SessionError::NotRetryable { job: named } if named == job)
    )
}

/// Try again exports the photo that failed alone, with the same settings and its edit
/// as it is when Try again is sent (D12): its job's `Added` names the `RetryJob` and the
/// job it tries again. A retry is used once, and a job that offered none has none.
#[test]
fn a_failed_photo_tried_again_exports_alone_once() {
    let gpu = gpu();
    let folder = scratch("retry");
    let [a, b] = ["a.ARW", "b.ARW"].map(|name| folder.join(name));
    // `b`'s edit cannot be read, which fails that photo alone.
    let sidecar = sidecar::path_for(&b);
    std::fs::write(&sidecar, "not an edit").unwrap();
    let out = folder.join("out");
    let mut client = Client::start(&gpu);
    let command = client.send(export(&[&a, &b], &out));
    let failed = client.job(command);
    let own = client.ended(failed);
    let Some(JobEvent::Ended {
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    assert_eq!(
        (failure.cause.as_str(), failure.item.as_ref()),
        ("edit", Some(&b))
    );
    assert_eq!(offers, &[Offer::Retry { items: 1 }]);
    assert_eq!(listed(&out), ["a.png"]);

    // The edit is mended before Try again, which takes it as it is now.
    std::fs::remove_file(&sidecar).unwrap();
    let retry = client.send(Command::RetryJob { job: failed });
    let again = client.job(retry);
    let added = client.of_job(again);
    assert!(
        matches!(
            added.first(),
            Some(JobEvent::Added { retries: Some(old), progress, .. })
                if *old == failed && progress.total == Some(1)
        ),
        "{added:?}"
    );
    let own = client.ended(again);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended { failure: None, offers, .. }) if offers.is_empty()
        ),
        "{own:?}"
    );
    let statuses = client.exported(again);
    assert_eq!(
        statuses.first(),
        Some(&ExportStatus::Started {
            index: 0,
            source: b.clone()
        })
    );
    let written = Summary {
        written: 1,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), written);
    assert_eq!(listed(&out), ["a.png", "b.png"]);
    assert!(std::fs::read(out.join("b.png")).unwrap() == expected(&gpu, None));

    // Used once: a second Try again is refused, as is one for a job that offered none.
    let twice = client.send(Command::RetryJob { job: failed });
    client.until(|e| not_retryable(e, twice, failed));
    let never = client.send(Command::RetryJob { job: again });
    client.until(|e| not_retryable(e, never, again));
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The retry of a job its destination ended takes the photos that failed, its own
/// failure's and the destination's, and those not reached, in their order.
#[test]
fn the_retry_of_a_job_its_destination_ended_takes_the_photos_failed_and_not_reached() {
    let gpu = gpu();
    let folder = scratch("retry-destination");
    // A file where the export's folder would be made, so no photo can be written.
    let blocker = folder.join("blocker");
    std::fs::write(&blocker, b"").unwrap();
    let photos = ["broken.ARW", "a.ARW", "b.ARW"].map(|name| folder.join(name));
    let mut client = Client::start(&gpu);
    let out = blocker.join("out");
    let command = client.send(export(&[&photos[0], &photos[1], &photos[2]], &out));
    let failed = client.job(command);
    client.ended(failed);
    // The folder can be made now: the raw that cannot be read fails again, the rest
    // are written.
    std::fs::remove_file(&blocker).unwrap();
    let retry = client.send(Command::RetryJob { job: failed });
    let again = client.job(retry);
    client.ended(again);
    let statuses = client.exported(again);
    let started: Vec<&Path> = statuses
        .iter()
        .filter_map(|status| match status {
            ExportStatus::Started { source, .. } => Some(source.as_path()),
            _ => None,
        })
        .collect();
    assert_eq!(started, photos.each_ref().map(PathBuf::as_path));
    let counts = Summary {
        written: 2,
        failed: 1,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), counts);
    assert_eq!(listed(&out), ["a.png", "b.png"]);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// [`export`] of `photos` to the pattern `rest` in `folder`, with `on_conflict`.
fn export_as(photos: &[&Path], folder: &Path, rest: &str, on_conflict: OnConflict) -> Command {
    let Command::Export {
        photos,
        mut settings,
        places,
    } = export(photos, folder)
    else {
        unreachable!("an export");
    };
    settings.path = path_in(folder, rest);
    settings.on_conflict = on_conflict;
    Command::Export {
        photos,
        settings,
        places,
    }
}

/// Exports `photos`, the one at `failing` failing as its edit cannot be read, then,
/// with that edit mended, tries the job again; returns once the retry has ended.
fn export_then_retry(client: &mut Client, photos: &[&Path], failing: usize, command: Command) {
    let sidecar = sidecar::path_for(photos[failing]);
    std::fs::write(&sidecar, "not an edit").unwrap();
    let sent = client.send(command);
    let failed = client.job(sent);
    client.ended(failed);
    std::fs::remove_file(&sidecar).unwrap();
    let retry = client.send(Command::RetryJob { job: failed });
    let again = client.job(retry);
    client.ended(again);
}

/// A retry keeps each photo's `$(SEQUENCE)` from the export first asked for: the
/// second photo is written as `_0002`, and the first's file, under Overwrite, is left
/// as it was.
#[test]
fn a_retry_keeps_each_photo_s_sequence() {
    let gpu = gpu();
    let folder = scratch("retry-sequence");
    let [a, b] = ["a.ARW", "b.ARW"].map(|name| folder.join(name));
    // `a`'s own edit, so its file differs from `b`'s.
    let saved = edit_at(Some(1.0));
    sidecar::write(&sidecar::path_for(&a), &saved, OPERATIONS, TOOLS, BUILD).unwrap();
    let out = folder.join("out");
    let mut client = Client::start(&gpu);
    let command = export_as(&[&a, &b], &out, "img_$(SEQUENCE)", OnConflict::Overwrite);
    export_then_retry(&mut client, &[&a, &b], 1, command);
    assert_eq!(listed(&out), ["img_0001.png", "img_0002.png"]);
    let first = std::fs::read(out.join("img_0001.png")).unwrap();
    assert!(
        first == expected(&gpu, Some(1.0)),
        "a's file was overwritten"
    );
    let second = std::fs::read(out.join("img_0002.png")).unwrap();
    assert!(second == expected(&gpu, None), "b's file differs");
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A retry adds `_$(SEQUENCE)` to a pattern with no variable as the export first asked
/// for did, by its count of photos: the one photo tried again is written as `_0002`.
#[test]
fn a_retry_numbers_a_pattern_with_no_variable_as_the_first_export_did() {
    let gpu = gpu();
    let folder = scratch("retry-added");
    let photos = ["a.ARW", "b.ARW", "c.ARW"].map(|name| folder.join(name));
    let photos: Vec<&Path> = photos.iter().map(PathBuf::as_path).collect();
    let out = folder.join("out");
    let mut client = Client::start(&gpu);
    let command = export_as(&photos, &out, "photo", OnConflict::Overwrite);
    export_then_retry(&mut client, &photos, 1, command);
    assert_eq!(
        listed(&out),
        ["photo_0001.png", "photo_0002.png", "photo_0003.png"]
    );
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Each photo's file is named by its copy's fields: the live photo's title as the
/// session holds it, set just before; another's from its `.apxmp`, of two copies, so
/// `$(VERSION.IF.MULTI)` writes its first's 0; one with no `.apxmp` from darktable's
/// `.xmp`; and one with no title by the rest of the pattern alone.
#[test]
fn a_photo_s_title_names_its_file_wherever_its_fields_are_kept() {
    let gpu = gpu();
    let folder = scratch("titles");
    let [live, saved, darktable, none] =
        ["live.ARW", "saved.ARW", "dt.ARW", "none.ARW"].map(|name| folder.join(name));
    sidecar_title(&saved, "Harbour", 2);
    darktable_title(&darktable, "Lighthouse");
    let out = folder.join("out");
    let mut client = Client::beside_a_viewport(&gpu, &live);
    client.send(Command::SetMetadata {
        photos: Vec::new(),
        fields: vec![("dc:title".to_owned(), Some("Market".to_owned()))],
        values: Vec::new(),
    });
    let rest = "$(Xmp.dc.title)_$(FILE.NAME)$(VERSION.IF.MULTI)";
    let photos = [&live, &saved, &darktable, &none].map(PathBuf::as_path);
    let command = client.send(export_as(&photos, &out, rest, OnConflict::Skip));
    let job = client.job(command);
    client.ended(job);
    let statuses = client.exported(job);
    let written = Summary {
        written: 4,
        ..Summary::default()
    };
    assert_eq!(summary(&statuses), written, "{statuses:?}");
    assert_eq!(
        listed(&out),
        [
            "Harbour_saved0.png",
            "Lighthouse_dt.png",
            "Market_live.png",
            "_none.png"
        ]
    );
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_change_sent_after_export_is_absent_from_the_file() {
    let gpu = gpu();
    let folder = scratch("after");
    let live = folder.join("live.ARW");
    let mut client = Client::beside_a_viewport(&gpu, &live);
    // The drag's value, done, and so saved.
    let sent = client.send(brightness(0.5, true));
    client.until(|e| matches!(e, Event::Saved { through, .. } if *through >= sent));
    let (hold, begun, permit) = crate::testing::Hold::new();
    client.send(Command::Test(TestCommand::HoldExport(hold)));
    let out = folder.join("held");
    let command = client.send(export(&[&live], &out));
    let job = client.job(command);
    // Sent while the export's render is under way, and applied before it ends.
    begun.recv_timeout(TEST_WAIT).unwrap();
    let after = client.send(brightness(1.5, true));
    permit.send(()).unwrap();
    client.frame(after);
    client.ended(job);
    let bytes = std::fs::read(out.join("live.png")).unwrap();
    let before = expected(&gpu, Some(0.5));
    assert!(
        bytes == before,
        "the change sent after Export is in the file"
    );

    // The photo's edit handed to the writer as another opens, then exported from its
    // file: the snapshot is read after that write, so it holds the change sent before.
    client.send(brightness(0.25, true));
    client.send(Command::Open(folder.join("other.ARW")));
    let out = folder.join("saved");
    let command = client.send(export(&[&live], &out));
    let job = client.job(command);
    client.ended(job);
    let bytes = std::fs::read(out.join("live.png")).unwrap();
    let saved = expected(&gpu, Some(0.25));
    assert!(
        bytes == saved,
        "the change saved before Export is not in the file"
    );
    drop(permit);
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_export_s_events_come_in_order() {
    let gpu = gpu();
    let folder = scratch("order");
    let photos = [folder.join("a.ARW"), folder.join("b.ARW")];
    let mut client = Client::start(&gpu);
    let command = client.send(export(&[&photos[0], &photos[1]], &folder));
    let job = client.job(command);
    let own = client.ended(job);
    // The job's own: added with darktable's title at 0, its total, its folder and the
    // detail that it waits; queued, running; its titles, details, first file and
    // progress; its end. Its folder is in the system's separators.
    let shown = folder.to_string_lossy();
    let added = JobEvent::Added {
        job,
        kind: "export",
        queue: Some(Queue::UserExport),
        title: title(0, 2),
        cancellable: true,
        destination: Some(Destination::Folder(folder.clone())),
        detail: Some(
            Message::new("job-export-queued")
                .with("count", 2)
                .with("folder", shown.as_ref()),
        ),
        progress: Progress {
            done: 0,
            total: Some(2),
        },
        retries: None,
        quiet: false,
    };
    let queued = JobEvent::State {
        job,
        state: State::Queued,
    };
    let running = JobEvent::State {
        job,
        state: State::Running,
    };
    assert_eq!(own[..3], [added, queued, running]);
    let finished = Message::new("job-export-finished")
        .with("written", 2)
        .with("skipped", 0)
        .with("failed", 0)
        .with("total", 2);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Finished,
                outcome: Some(outcome),
                failure: None,
                offers,
                ..
            }) if *outcome == finished && offers.is_empty()
        ),
        "{own:?}"
    );
    // The first of each goes out at once and the last as the job ends, whatever the
    // throttle.
    let photo = |number: usize| title(number, 2).with("photo", photos[number - 1].as_path());
    let titles: Vec<&Message> = own
        .iter()
        .filter_map(|e| match e {
            JobEvent::Title { title, .. } => Some(title),
            _ => None,
        })
        .collect();
    assert_eq!(titles.first(), Some(&&photo(1)));
    assert_eq!(titles.last(), Some(&&photo(2)));
    let details: Vec<&Option<Message>> = own
        .iter()
        .filter_map(|e| match e {
            JobEvent::Detail { detail, .. } => Some(detail),
            _ => None,
        })
        .collect();
    let now = Message::new("job-export-now")
        .with("done", 0)
        .with("total", 2)
        .with("photo", photos[0].as_path());
    let between = Message::new("job-export-between")
        .with("done", 2)
        .with("total", 2);
    assert_eq!(details.first(), Some(&&Some(now)));
    assert_eq!(details.last(), Some(&&Some(between)));
    let progress: Vec<(u64, Option<u64>)> = own
        .iter()
        .filter_map(|e| match e {
            JobEvent::Progress { done, total, .. } => Some((*done, *total)),
            _ => None,
        })
        .collect();
    assert_eq!(progress.first(), Some(&(1, Some(2))));
    assert_eq!(progress.last(), Some(&(2, Some(2))));
    // The first file written, once.
    let destinations: Vec<&Destination> = own
        .iter()
        .filter_map(|e| match e {
            JobEvent::Destination { destination, .. } => Some(destination),
            _ => None,
        })
        .collect();
    assert_eq!(destinations, [&Destination::File(folder.join("a.png"))]);
    // In the order the first photo sets them: its title and detail as it starts, the
    // file and the photos done as it ends, all before the job's end.
    let first = |wanted: fn(&JobEvent) -> bool| own.iter().position(wanted).unwrap();
    let title_at = first(|e| matches!(e, JobEvent::Title { .. }));
    let detail_at = first(|e| matches!(e, JobEvent::Detail { .. }));
    let destination_at = first(|e| matches!(e, JobEvent::Destination { .. }));
    let progress_at = first(|e| matches!(e, JobEvent::Progress { .. }));
    let ended_at = own.len() - 1;
    assert!(
        title_at < detail_at
            && detail_at < destination_at
            && destination_at < progress_at
            && progress_at < ended_at,
        "{own:?}"
    );
    // The photos', each started then done, then the counts.
    let statuses = client.exported(job);
    let [
        ExportStatus::Started {
            index: 0,
            source: first,
        },
        ExportStatus::Done {
            index: 0,
            result: PhotoResult::Written { .. },
        },
        ExportStatus::Started {
            index: 1,
            source: second,
        },
        ExportStatus::Done {
            index: 1,
            result: PhotoResult::Written { .. },
        },
        ExportStatus::Finished(summary),
    ] = &statuses[..]
    else {
        panic!("{statuses:?}");
    };
    assert_eq!([first, second], [&photos[0], &photos[1]]);
    assert_eq!(summary.written, 2);
    // All between the job's running and its end.
    let ran = client.at(|e| moves(e, job, State::Running));
    let exported = |e: &Event| matches!(e, Event::Export { job: own, .. } if *own == job);
    let first_export = client.at(exported);
    let last_export = client.events.iter().rposition(exported).unwrap();
    let ended = client.at(|e| ends(e, job));
    assert!(
        ran < first_export && last_export < ended,
        "{:?}",
        client.events
    );
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A failure is the destination's exactly where `apertrust-export` says a write that
/// failed so is, so the job stops where `apertrust-cli` stopped before it.
#[test]
fn a_failure_is_the_destination_s_where_the_disk_says_so() {
    use std::io::{Error, ErrorKind};
    let kinds = [
        ErrorKind::StorageFull,
        ErrorKind::QuotaExceeded,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::NotADirectory,
        ErrorKind::Other,
    ];
    let path = PathBuf::from("a.png");
    for kind in kinds {
        let errors = [
            disk::Error::Write {
                path: path.clone(),
                source: Error::from(kind),
            },
            disk::Error::CreateFolder {
                path: path.clone(),
                source: Error::from(kind),
            },
            disk::Error::WriteFolder {
                path: path.clone(),
                source: Error::from(kind),
            },
        ];
        for error in errors {
            let failure = Failure::disk(&error, None);
            assert_eq!(failure.destination(), error.destination(), "{error}");
        }
        let encoder = apertrust_export::Error::Io(Error::from(kind));
        let failure = Failure::encoder(&encoder, &path);
        assert_eq!(failure.destination(), encoder.destination(), "{kind}");
    }
    for error in [disk::Error::Empty, disk::Error::NoName(String::new())] {
        assert!(!Failure::disk(&error, None).destination());
    }
}

/// The destination a job is added with: the folder its path names where that holds no
/// variable or escape, a leading `~` the home folder as File on disk reads it.
#[test]
fn a_job_s_destination_is_the_folder_its_path_names_without_a_variable() {
    let home = Some(Path::new("/home/ana"));
    let named = |path| typed_folder(path).and_then(|folder| destination(folder, home));
    let folder = |path: &str| Some(Destination::Folder(PathBuf::from(path)));
    assert_eq!(named("/out/$(FILE.NAME)"), folder("/out"));
    assert_eq!(named("/out/"), folder("/out"));
    assert_eq!(named("/$(FILE.NAME)"), folder("/"));
    assert_eq!(typed_folder("D:/$(FILE.NAME)"), Some("D:/"));
    assert_eq!(named("D:/$(FILE.NAME)"), folder("D:/"));
    assert_eq!(named("D:/out/$(FILE.NAME)"), folder("D:/out"));
    assert_eq!(named("~/out/$(FILE.NAME)"), folder("/home/ana/out"));
    assert_eq!(named("~/$(FILE.NAME)"), folder("/home/ana"));
    assert_eq!(named("~bob/out/$(FILE.NAME)"), folder("~bob/out"));
    assert_eq!(named("/out/$(YEAR)/$(FILE.NAME)"), None);
    assert_eq!(named("/out\\_1/$(FILE.NAME)"), None);
    assert_eq!(named("$(FILE.NAME)"), None);
    let nowhere = typed_folder("~/out/x").and_then(|folder| destination(folder, None));
    assert_eq!(nowhere, folder("~/out"));
}

/// A photo the job decodes itself, none open, takes the session's warp interpolator: its
/// rotation samples with Lanczos3, not the decode's bicubic.
#[test]
fn a_photo_the_job_decodes_warps_with_the_session_s_interpolator() {
    let gpu = gpu();
    let folder = scratch("warp");
    let photo = folder.join("a.ARW");
    let saved = rotated();
    sidecar::write(
        &sidecar::path_for(&photo),
        &saved,
        OPERATIONS,
        WARPING,
        BUILD,
    )
    .unwrap();
    let view = ViewOptions {
        warp_interpolator: WarpInterpolator::Lanczos3,
        ..ViewOptions::default()
    };
    let mut client = Client::with(&gpu, WARPING, view);
    let out = folder.join("out");
    let command = client.send(export(&[&photo], &out));
    let job = client.job(command);
    client.ended(job);
    let lanczos3 = expected_rotated(&gpu, WarpInterpolator::Lanczos3);
    let bicubic = expected_rotated(&gpu, WarpInterpolator::Bicubic);
    assert!(lanczos3 != bicubic, "the interpolators write the same file");
    let bytes = std::fs::read(out.join("a.png")).unwrap();
    assert!(bytes == lanczos3, "not Lanczos3's");
    drop(client);
    let _ = std::fs::remove_dir_all(&folder);
}

/// An export whose photos' own folders hold its files, as the default Export settings do,
/// of the photos `photos`.
fn beside(photos: &[&Path]) -> Command {
    let Command::Export {
        photos,
        mut settings,
        places,
    } = export(photos, Path::new("unused"))
    else {
        unreachable!("an export");
    };
    settings.path = "$(FILE.FOLDER)/apertrust_exported/$(FILE.NAME)".to_owned();
    Command::Export {
        photos,
        settings,
        places,
    }
}

/// A photo of a camera card exported beside itself, the default settings' way, into its
/// `DCIM`, is refused before its folder is made, the card's reason naming it; the photo off
/// the card goes on and is written (decision 85).
#[test]
fn a_photo_whose_destination_is_in_a_camera_cards_dcim_is_refused_and_the_others_go_on() {
    let gpu = gpu();
    let card = CameraCard::new("card-photo", "EOS_DIGITAL");
    let elsewhere = scratch("card-photo-elsewhere");
    let on_card = card.photos.join("a.ARW");
    let off_card = elsewhere.join("b.ARW");
    let mut client = Client::start(&gpu);
    let command = client.send(beside(&[&on_card, &off_card]));
    let job = client.job(command);
    let own = client.ended(job);
    // The photo off the card was written, so the job is not failed: the first photo's
    // failure is the one it ends with, and Try again takes that photo alone.
    let Some(JobEvent::Ended {
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end with the photo's failure: {own:?}");
    };
    assert_eq!(failure.cause, "card");
    assert_eq!(offers, &[Offer::Retry { items: 1 }]);
    let statuses = client.exported(job);
    let results = results(&statuses);
    let [
        PhotoResult::Failed(refused),
        PhotoResult::Written { path, .. },
    ] = results[..]
    else {
        panic!("{results:?}");
    };
    assert_eq!(refused.cause, Cause::Card);
    assert!(!refused.destination(), "the job goes on: {refused:?}");
    let folder = card.photos.join("apertrust_exported");
    assert_eq!(
        refused.message,
        format!(
            "{} is in the DCIM folder of the camera card EOS_DIGITAL: choose a folder outside DCIM, or off the card",
            folder.display()
        )
    );
    assert_eq!(refused.file, Some(folder.join("a.png")));
    assert_eq!(path, &elsewhere.join("apertrust_exported/b.png"));
    // Nothing was made on the card: its photos' folder is as it was.
    assert!(!folder.exists());
    assert_eq!(listed(&card.photos), Vec::<String>::new());
    drop(client);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

/// A path whose fixed part is a folder of a camera card's `DCIM` refuses the job before any
/// photo, whatever the photos are, and offers no Try again: the same settings would be
/// refused again.
#[test]
fn a_path_under_a_camera_cards_dcim_refuses_the_job_before_any_photo() {
    let gpu = gpu();
    let card = CameraCard::new("card-path", "EOS_DIGITAL");
    let elsewhere = scratch("card-path-elsewhere");
    let photos = [elsewhere.join("a.ARW"), elsewhere.join("b.ARW")];
    let out = card.mount.join("DCIM").join("out");
    let mut client = Client::start(&gpu);
    let command = client.send(export(&[&photos[0], &photos[1]], &out));
    let job = client.job(command);
    let own = client.ended(job);
    let Some(JobEvent::Ended {
        failure: Some(failure),
        offers,
        ..
    }) = own.last()
    else {
        panic!("it did not end failed: {own:?}");
    };
    assert_eq!(failure.cause, "card");
    assert!(failure.reason.contains("EOS_DIGITAL"), "{failure:?}");
    assert!(offers.is_empty(), "{offers:?}");
    let counts = Summary {
        not_reached: 2,
        ..Summary::default()
    };
    assert_eq!(summary(&client.exported(job)), counts);
    assert!(!out.exists());
    drop(client);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

/// The rest of a camera card is the person's to write in (decision 85): a path to the card's
/// top, or to a folder at its top that is not there yet, is exported to, the photos written
/// as anywhere.
#[test]
fn a_path_on_a_camera_card_outside_its_dcim_is_exported_to() {
    let gpu = gpu();
    let card = CameraCard::new("card-outside", "EOS_DIGITAL");
    let elsewhere = scratch("card-outside-elsewhere");
    let photo = elsewhere.join("a.ARW");
    for (folder, name) in [
        (card.mount.clone(), "top"),
        (card.mount.join("Frame"), "Frame"),
    ] {
        let mut client = Client::start(&gpu);
        let command = client.send(export(&[&photo], &folder));
        let job = client.job(command);
        let own = client.ended(job);
        assert!(
            matches!(own.last(), Some(JobEvent::Ended { failure: None, .. })),
            "{name}: {own:?}"
        );
        let statuses = client.exported(job);
        let [PhotoResult::Written { path, .. }] = results(&statuses)[..] else {
            panic!("{name}: {statuses:?}");
        };
        assert_eq!(path, &folder.join("a.png"), "{name}");
        assert!(path.is_file(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&elsewhere);
}
