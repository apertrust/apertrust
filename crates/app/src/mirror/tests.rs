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

use super::*;
use crate::testing::actions::registry;
use crate::testing::mirror::{Live, mirror, photo, report, scratch};
use apertrust_engine::session::{ControlValue, Mark};

/// The save state at `t` plus `seconds`.
fn at(saving: &Saving, t: Instant, seconds: f32) -> SaveState<'_> {
    saving.state(t + Duration::from_secs_f32(seconds))
}

#[test]
fn nothing_shows_at_rest_and_saving_only_once_a_write_is_two_seconds_unconfirmed() {
    let (photo, other) = (Path::new("/photos/a.ARW"), Path::new("/photos/b.ARW"));
    let (edit, other_edit) = (sidecar::path_for(photo), sidecar::path_for(other));
    let t = Instant::now();
    let mut saving = Saving::default();
    assert_eq!(at(&saving, t, 0.0), SaveState::None);
    saving.opened(photo, false);
    assert_eq!(at(&saving, t, 9.0), SaveState::Saved);
    // A drag's changes start no write: nothing shows, however long it lasts.
    saving.sent(2, false, t);
    assert_eq!(
        (at(&saving, t, 9.0), saving.writing()),
        (SaveState::Saved, false)
    );
    assert_eq!(saving.saving_from(), None);
    // Its end, and a change after it, start writes; the first is confirmed late.
    saving.sent(3, true, t);
    saving.sent(5, true, t + Duration::from_secs(1));
    assert!(saving.writing());
    assert_eq!(saving.saving_from(), Some(t + SAVING_AFTER));
    assert_eq!(at(&saving, t, 1.9), SaveState::Saved);
    assert_eq!(at(&saving, t, 2.0), SaveState::Saving);
    // Command 3's write: command 5's is still unconfirmed, since t + 1 s.
    saving.saved(&edit, 3);
    assert_eq!(at(&saving, t, 2.5), SaveState::Saved);
    assert_eq!(at(&saving, t, 3.0), SaveState::Saving);
    // Another photo's write changes nothing, nor does its failure the open photo's.
    saving.saved(&other_edit, 9);
    saving.write_failed(&other_edit, 9, "disk full");
    assert_eq!(at(&saving, t, 3.0), SaveState::Saving);
    saving.saved(&edit, 5);
    assert_eq!(
        (at(&saving, t, 9.0), saving.writing()),
        (SaveState::Saved, false)
    );
    // The old photo's last write, after the next one opens, changes nothing either.
    saving.leaving();
    saving.opened(other, false);
    saving.sent(7, true, t);
    saving.saved(&edit, 7);
    assert_eq!(at(&saving, t, 9.0), SaveState::Saving);
}

#[test]
fn a_failed_write_shows_until_a_later_one_succeeds() {
    let photo = Path::new("/photos/a.ARW");
    let edit = sidecar::path_for(photo);
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(photo, false);
    saving.sent(3, true, t);
    saving.write_failed(&edit, 3, "disk full");
    // The write is over: Quit waits for nothing, and Saving… never shows over it.
    assert_eq!(at(&saving, t, 0.0), SaveState::Failed("disk full"));
    assert!(!saving.writing());
    assert_eq!(saving.failed(), Some("disk full"));
    // A later change's write: the warning stays until it succeeds, with no Saving….
    saving.sent(4, true, t);
    assert_eq!(saving.saving_from(), None);
    assert_eq!(at(&saving, t, 9.0), SaveState::Failed("disk full"));
    saving.saved(&edit, 4);
    assert_eq!(at(&saving, t, 9.0), SaveState::Saved);
    assert_eq!(saving.failed(), None);
}

#[test]
fn a_failed_last_write_of_the_photo_left_is_kept_over_the_next_one() {
    let (a, b) = (Path::new("/photos/a.ARW"), Path::new("/photos/b.ARW"));
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(a, false);
    saving.sent(3, true, t);
    // B is asked for, and A's last write fails before B opens: kept as A's, not
    // cleared as B opens, and B's own state is untouched.
    saving.leaving();
    saving.write_failed(&sidecar::path_for(a), 3, "disk full");
    saving.opened(b, false);
    let left = (sidecar::path_for(a), "disk full".to_owned());
    assert_eq!(saving.left.as_ref(), Some(&left));
    assert_eq!(
        (at(&saving, t, 9.0), &saving.failure),
        (SaveState::Saved, &None)
    );
    // Quit asks about it all the same.
    assert_eq!(saving.failed(), Some("disk full"));
    // Or after B opens.
    saving.left = None;
    saving.write_failed(&sidecar::path_for(a), 3, "disk full");
    assert_eq!(saving.left.as_ref(), Some(&left));
    // A later write of that file, or another photo asked for, puts it away.
    saving.saved(&sidecar::path_for(b), 9);
    assert!(saving.left.is_some());
    saving.saved(&sidecar::path_for(a), 9);
    assert!(saving.left.is_none());
    saving.write_failed(&sidecar::path_for(a), 3, "disk full");
    saving.leaving();
    assert!(saving.left.is_none());
}

#[test]
fn a_change_not_known_on_disk_is_kept_over_the_photos_asked_for_until_written_or_refused() {
    let (a, b, c) = (
        Path::new("/photos/a.ARW"),
        Path::new("/photos/b.ARW"),
        Path::new("/photos/c.ARW"),
    );
    let edit = sidecar::path_for(a);
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(a, false);
    saving.sent(3, true, t);
    saving.sent(4, true, t);
    assert!(
        !saving.unconfirmed(),
        "the open photo's changes are `unsaved`'s"
    );
    // A's changes still waited for as B and then C are asked for stay, where Quit's
    // record of them goes.
    saving.leaving();
    saving.opened(b, false);
    saving.leaving();
    saving.opened(c, false);
    assert!(!saving.writing());
    assert!(saving.unconfirmed());
    // Another file's write, or A's through an earlier change, leaves command 4.
    saving.saved(&sidecar::path_for(c), 9);
    saving.saved(&edit, 3);
    assert!(saving.unconfirmed());
    // Refused for the loss, it was never applied; refused otherwise, it changed nothing.
    saving.refused(4, true);
    assert!(saving.unconfirmed());
    saving.refused(4, false);
    assert!(!saving.unconfirmed());
    // A failed write of A's, told after the switch, stays until a write of A through it.
    saving.write_failed(&edit, 5, "disk full");
    saving.leaving();
    assert!(saving.left.is_none() && saving.unconfirmed());
    saving.saved(&edit, 5);
    assert!(!saving.unconfirmed());
}

#[test]
fn a_change_unconfirmed_as_the_engine_stops_is_kept_over_the_photo_closing() {
    let photo = Path::new("/photos/a.ARW");
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(photo, false);
    saving.sent(3, true, t);
    // The device is lost, and the session then closes the photo.
    saving.stopped();
    saving.leaving();
    assert!(saving.unconfirmed());
    // Refused for the loss, it was never applied.
    saving.refused(3, true);
    assert!(saving.unconfirmed());
}

#[test]
fn a_photo_open_for_viewing_only_shows_nothing() {
    let photo = Path::new("/photos/a.ARW");
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(photo, true);
    assert_eq!(at(&saving, t, 9.0), SaveState::None);
    // Nothing it could be sent is waited for.
    saving.sent(3, true, t);
    assert_eq!(
        (at(&saving, t, 9.0), saving.writing()),
        (SaveState::None, false)
    );
    // The next photo, editable, is saved.
    saving.leaving();
    saving.opened(Path::new("/photos/b.ARW"), false);
    assert_eq!(at(&saving, t, 9.0), SaveState::Saved);
}

#[test]
fn a_completed_change_that_changed_nothing_waits_for_no_write() {
    let photo = Path::new("/photos/a.ARW");
    let edit = sidecar::path_for(photo);
    let t = Instant::now();
    let mut saving = Saving::default();
    saving.opened(photo, false);
    saving.reported(&report(0.5, 1));
    // A reset of what is already at its default: the values stay as they were.
    saving.sent(2, true, t);
    saving.reported(&report(0.5, 2));
    assert!(!saving.writing());
    assert_eq!(at(&saving, t, 9.0), SaveState::Saved);
    // A drag's last value, done, the same as the one before it: the drag's change is
    // still to write, and is written with it.
    saving.sent(3, false, t);
    saving.reported(&report(0.8, 3));
    saving.sent(4, true, t);
    saving.reported(&report(0.8, 4));
    assert!(saving.writing());
    saving.saved(&edit, 4);
    assert!(!saving.writing());
    // A write under way, then a change that changes nothing: only the write is
    // waited for.
    saving.sent(5, true, t);
    saving.reported(&report(1.0, 5));
    saving.sent(6, true, t);
    saving.reported(&report(1.0, 6));
    saving.saved(&edit, 5);
    assert!(!saving.writing());
    // The engine ending, nothing is waited for.
    saving.sent(7, true, t);
    saving.stopped();
    assert!(!saving.writing());
}

#[test]
fn while_a_photo_opens_what_an_earlier_open_left_is_dropped() {
    let photo = |open| Photo {
        path: PathBuf::from(format!("{open}.ARW")),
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
        image: Box::new(ImageContext::full(84, 62)),
    };
    let values = Event::Values(Values {
        tools: Vec::new(),
        settings: Vec::new(),
        edited: false,
        through: 4,
        extent: [84, 62],
        live: true,
        styles: Vec::new(),
    });
    let failed = |open| {
        Event::Failed(SessionError::Open {
            open,
            error: Box::new(SessionError::NotAMosaic),
        })
    };
    let opening = PhotoState::Opening {
        path: PathBuf::from("5.ARW"),
        open: 5,
    };
    assert!(opening.stale(&Event::Opened(photo(3))));
    assert!(opening.stale(&failed(3)));
    assert!(opening.stale(&values));
    assert!(!opening.stale(&Event::Opened(photo(5))));
    assert!(!opening.stale(&failed(5)));
    assert!(!opening.stale(&Event::Failed(SessionError::Stopped)));
    // A reading of the photo left, counted before it closed.
    let reading = || Event::Scopes(crate::testing::scopes::reading(true, false, false));
    assert!(opening.stale(&reading()));
    // Once it is open, everything is its own.
    let open = PhotoState::Open(Box::new(photo(5)));
    assert!(!open.stale(&values));
    assert!(!open.stale(&reading()));
    // A file that failed to open still says where the next dialog starts.
    let failed = PhotoState::Failed {
        path: PathBuf::from("raws/5.ARW"),
        message: String::new(),
    };
    assert_eq!(failed.path(), Some(Path::new("raws/5.ARW")));
}

#[test]
fn a_value_set_stays_until_a_report_includes_it() {
    use apertrust_engine::session::{ControlState, ToolState};

    let control = |id, value: f32, mark| ControlState {
        control: id,
        value: ControlValue::Number(value),
        default: ControlValue::Number(0.0),
        mark,
        available: true,
        options: Vec::new(),
        range: None,
        visible: true,
        label_value: None,
    };
    let exposure = |black, black_mark, exposure, exposure_mark| ToolState {
        tool: "exposure",
        always_on: false,
        off: false,
        enabled: true,
        edited: black != 0.0 || exposure != 0.0,
        hidden: false,
        view: None,
        controls: vec![
            control("black_level_correction", black, black_mark),
            control("exposure", exposure, exposure_mark),
        ],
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
    };
    let report = |black, value, through| Values {
        tools: vec![exposure(black, None, value, Some(Mark::Kept))],
        settings: Vec::new(),
        edited: true,
        through,
        extent: [84, 62],
        live: true,
        styles: Vec::new(),
    };
    let image = ImageContext::full(84, 62);
    let mirror =
        |report, pending: &mut Vec<_>| reported(report, pending, apertrust_tools::TOOLS, &image);
    let set_black = |value| Pending::Control {
        tool: "exposure",
        control: "black_level_correction",
        value: ControlValue::Number(value),
    };
    // A drag sent commands 4 to 6, then Delete reset exposure as command 7; the engine
    // reports command 4 first, then every one.
    let mut pending = vec![
        (4, set_black(0.05)),
        (5, set_black(0.1)),
        (6, set_black(0.2)),
        (
            7,
            Pending::Reset {
                tool: "exposure",
                control: "exposure",
            },
        ),
    ];
    let shown = mirror(report(0.05, 1.0, 4), &mut pending);
    assert_eq!(shown.tools, [exposure(0.2, Some(Mark::Kept), 0.0, None)]);
    assert_eq!(pending.len(), 3);
    let shown = mirror(report(0.2, 0.0, 7), &mut pending);
    assert_eq!(shown.tools, [exposure(0.2, None, 0.0, Some(Mark::Kept))]);
    assert!(pending.is_empty());

    // The marker and the header's reset show at once too.
    let mut pending = vec![
        (
            8,
            Pending::Keep {
                tool: "exposure",
                control: "exposure",
                kept: false,
            },
        ),
        (9, Pending::ResetTool { tool: "exposure" }),
    ];
    let shown = mirror(report(0.2, 1.0, 7), &mut pending[..1].to_vec());
    assert_eq!(shown.tools, [exposure(0.2, None, 1.0, None)]);
    let shown = mirror(report(0.2, 1.0, 7), &mut pending);
    assert_eq!(shown.tools, [exposure(0.0, None, 0.0, None)]);
}

// Feeding `apply` event sequences: the mirror and the reactions it returns.

fn set_exposure(value: f32) -> Pending {
    Pending::Control {
        tool: "exposure",
        control: "exposure",
        value: ControlValue::Number(value),
    }
}

/// The Exposure the widgets show.
fn shown(mirror: &Mirror) -> ControlValue {
    mirror.values.tools[0].controls[0].value.clone()
}

/// A change sent as `number`, as the app sends it: shown at once, and the edit not
/// saved until a write includes it.
fn send(mirror: &mut Mirror, number: u64, value: f32) {
    mirror.pend(number, set_exposure(value));
    mirror.saving.sent(number, true, Instant::now());
}

fn refused(command: u64, why: &str) -> Event {
    Event::Failed(SessionError::Refused {
        command,
        error: Box::new(SessionError::Gpu(why.to_owned())),
    })
}

#[test]
fn a_drag_shows_its_last_value_until_the_reports_catch_up() {
    let mut m = mirror();
    let edit = sidecar::path_for(&photo(1).path);
    assert_eq!(m.apply(Event::Opened(photo(1))), []);
    assert!(!m.saving.writing());
    assert_eq!(m.apply(Event::Values(report(0.0, 1))), []);
    // A drag sends commands 2 to 4; each is shown at once.
    for (number, value) in [(2, 0.5), (3, 1.0), (4, 1.5)] {
        send(&mut m, number, value);
    }
    assert_eq!(shown(&m), ControlValue::Number(1.5));
    assert!(m.saving.writing());
    // The engine reports command 2 only: the later two still show over it.
    assert_eq!(m.apply(Event::Values(report(0.5, 2))), []);
    assert_eq!(shown(&m), ControlValue::Number(1.5));
    assert_eq!(m.pending.len(), 2);
    // A write of the first three leaves the edit not saved; the last makes it so.
    let saved = |through| Event::Saved {
        path: edit.clone(),
        through,
    };
    assert_eq!(m.apply(saved(3)), []);
    assert!(m.saving.writing());
    assert_eq!(m.apply(Event::Values(report(1.5, 4))), []);
    assert!(m.pending.is_empty());
    assert_eq!(shown(&m), ControlValue::Number(1.5));
    assert_eq!(m.apply(saved(4)), []);
    assert!(!m.saving.writing());
}

#[test]
fn a_refused_view_goes_back_to_fit() {
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    let why = "the fitted viewport renders in tiles".to_owned();
    let refused = Event::Failed(SessionError::Refused {
        command: 4,
        error: Box::new(SessionError::Zoom(why)),
    });
    assert_eq!(m.apply(refused), [Reaction::Unzoomed { command: 4 }]);
    // Nothing said over the photo: its frame stays at Fit, as the zoom goes back to it.
    assert_eq!(m.failure, None);
}

#[test]
fn a_frame_replaces_the_last_and_clears_the_failure() {
    use apertrust_engine::compute::Timings;
    use apertrust_engine::gpu::{GpuContext, GpuOptions};
    use apertrust_engine::session::FramePlace;
    let Ok(gpu) = pollster::block_on(GpuContext::new(&GpuOptions::default())) else {
        eprintln!("no GPU adapter: a frame needs a buffer");
        return;
    };
    let frame = |through| Frame {
        buffer: gpu.device.create_buffer(&eframe::wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: eframe::wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
        width: 2,
        height: 2,
        through,
        timings: Timings::default(),
        latency_ms: 0.0,
        place: FramePlace {
            scale: 1.0,
            origin: [0, 0],
            extent: [2, 2],
        },
        overview: None,
        detail_pending: false,
    };
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    // A failure stays until the next frame, which is the photo drawn again; a notice of
    // the history, as the app's drain sets it, until another photo is asked for.
    m.notice = Some("Another program changed the history of a.ARW".to_owned());
    m.apply(Event::Failed(SessionError::Gpu("out of memory".to_owned())));
    assert_eq!(m.failure.as_deref(), Some("the GPU: out of memory"));
    assert!(m.frame.is_none());
    assert_eq!(m.apply(Event::Frame(frame(3))), []);
    assert_eq!(m.frame.as_ref().map(|f| f.through), Some(3));
    assert_eq!(m.failure, None);
    m.apply(Event::Frame(frame(5)));
    assert_eq!(m.frame.as_ref().map(|f| f.through), Some(5));
    assert!(m.notice.is_some());
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    assert_eq!(m.notice, None);
}

#[test]
fn a_refused_command_stops_showing_and_stops_being_waited_for() {
    let mut m = mirror();
    let edit = sidecar::path_for(&photo(1).path);
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    // Command 2 is written; command 3 is refused, as the session reports before the
    // values that include it.
    send(&mut m, 2, 1.0);
    send(&mut m, 3, 7.0);
    assert_eq!(shown(&m), ControlValue::Number(7.0));
    assert_eq!(m.apply(refused(3, "out of range")), []);
    assert_eq!(m.failure.as_deref(), Some("the GPU: out of range"));
    assert_eq!(m.pending.len(), 1);
    // Command 2 is still waited for.
    assert!(m.saving.writing());
    m.apply(Event::Values(report(1.0, 3)));
    assert_eq!(shown(&m), ControlValue::Number(1.0));
    m.apply(Event::Saved {
        path: edit,
        through: 2,
    });
    assert!(!m.saving.writing());

    // A refusal of the only change the edit waited for leaves it saved: no write
    // follows a change that changed nothing.
    send(&mut m, 4, 7.0);
    assert!(m.saving.writing());
    m.apply(refused(4, "no"));
    assert_eq!((m.saving.writing(), m.pending.len()), (false, 0));
}

#[test]
fn a_failed_write_is_told_until_one_succeeds() {
    let mut m = mirror();
    let edit = sidecar::path_for(&photo(1).path);
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    send(&mut m, 2, 1.0);
    let failed = SessionError::Save {
        path: edit.clone(),
        through: 2,
        source: std::io::Error::other("disk full"),
    };
    assert_eq!(m.apply(Event::Failed(failed)), []);
    assert!(!m.saving.writing());
    let why = m.saving.failure.as_deref();
    assert!(why.is_some_and(|why| why.contains("disk full")));
    // The failed save is the saving's, not the Viewer's failure.
    assert_eq!(m.failure, None);
    // A refusal does not hide it.
    m.apply(refused(2, "no"));
    assert!(m.saving.failure.is_some());
    m.apply(Event::Saved {
        path: edit,
        through: 2,
    });
    let saving = (m.saving.state(Instant::now()), m.saving.failure.as_ref());
    assert_eq!(saving, (SaveState::Saved, None));
}

/// An edit the session could not write over another program's file is told as a failed
/// write: no longer awaited, so Quit asks rather than waits; the save state's, not the
/// Viewer's, so no frame clears it; and kept as the photo left's as it closes.
#[test]
fn an_edit_not_saved_over_another_program_s_file_is_a_failed_write() {
    let mut m = mirror();
    let edit = sidecar::path_for(&photo(1).path);
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    send(&mut m, 2, 1.0);
    assert!(m.saving.writing());
    // In the app's words, as its drain hands it over.
    m.not_saved(&edit, 2, "can't read it");
    assert!(!m.saving.writing());
    assert_eq!(m.failure, None);
    assert_eq!(
        m.saving.state(Instant::now()),
        SaveState::Failed("can't read it")
    );
    // A completed change after it, whose write the session drops as well: answered by
    // the next report, so it is no longer awaited either.
    m.saving.sent(3, true, Instant::now());
    assert!(m.saving.writing());
    m.not_saved(&edit, 3, "can't read it");
    assert!(!m.saving.writing());
    // The photo turned view-only: `Opened` again, then what was not saved, which Quit
    // asks about though the save state says nothing of a photo it never writes.
    send(&mut m, 4, 2.0);
    let mut view_only = photo(1);
    view_only.view_only = Some(sidecar::ViewOnly {
        build: None,
        reason: sidecar::Reason::Newer(sidecar::Newer::Version(3)),
    });
    m.apply(Event::Opened(view_only));
    m.not_saved(&edit, 4, "view only now");
    assert!(!m.saving.writing());
    assert_eq!(m.saving.failed(), Some("view only now"));
    // As the photo closes, another photo asked for: the photo left's.
    m.opening(PathBuf::from("/photos/b.ARW"), 4, Instant::now());
    m.not_saved(&edit, 3, "can't read it");
    assert_eq!(m.saving.left, Some((edit, "can't read it".to_owned())));
}

/// A photo on a camera card takes no rating, its rating's actions and the caption's stars
/// resting; one of an ordinary folder takes it (decision 85).
#[test]
fn a_photo_on_a_camera_card_takes_no_rating() {
    let a = PathBuf::from("/photos/a.ARW");
    let rating = Rating {
        stars: 2,
        rejected: false,
        labels: 0,
    };
    for card in [true, false] {
        let mut m = mirror();
        m.opening(a.clone(), 1, Instant::now());
        let mut opened = photo(1);
        opened.view_only = card.then(|| sidecar::ViewOnly {
            build: None,
            reason: sidecar::Reason::Card("EOS_DIGITAL".to_owned()),
        });
        m.apply(Event::Opened(opened));
        m.apply(Event::Rating(RatingState {
            through: 1,
            photo: a.clone(),
            rating,
        }));
        let rateable = m.rateable();
        assert_eq!(rateable, (!card).then_some(rating), "card: {card}");
    }
}

/// A photo open for viewing only takes no rating alone; with several selected it still
/// decides which way a toggle goes, the batch skipping and naming it (decision 110).
#[test]
fn a_view_only_photo_is_rateable_only_among_several_selected() {
    use apertrust_engine::session::Selection;
    let a = PathBuf::from("/photos/a.ARW");
    let mut m = mirror();
    m.opening(a.clone(), 1, Instant::now());
    let mut view_only = photo(1);
    view_only.view_only = Some(sidecar::ViewOnly {
        build: None,
        reason: sidecar::Reason::Newer(sidecar::Newer::Version(3)),
    });
    m.apply(Event::Opened(view_only));
    let rating = Rating {
        stars: 2,
        rejected: false,
        labels: 0,
    };
    m.apply(Event::Rating(RatingState {
        through: 1,
        photo: a.clone(),
        rating,
    }));
    assert_eq!(m.rateable(), None);
    m.apply(Event::Selection(Selection {
        photos: vec![a.clone(), PathBuf::from("/photos/b.ARW")],
        active: Some(a),
        previous: false,
        through: 1,
    }));
    assert_eq!(m.rateable(), Some(rating));
}

/// A toggle works its way out from the rating changes still on their way: R or a label
/// pressed twice before any answer goes back where it was, and a press after the answer
/// reads the rating told; a change refused, told by a `Rating` or a `History`, ended in
/// a batch, or of a photo left is let go.
#[test]
fn a_toggle_pressed_twice_before_the_answer_goes_back() {
    use crate::rating::Rate;
    use apertrust_engine::session::{BatchAction, BatchEvent, BatchId, Batched};
    let a = PathBuf::from("/photos/a.ARW");
    let mut m = mirror();
    m.opening(a.clone(), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    let rated = |stars, rejected, labels| Rating {
        stars,
        rejected,
        labels,
    };
    let told = |m: &mut Mirror, through, rating| {
        m.apply(Event::Rating(RatingState {
            through,
            photo: a.clone(),
            rating,
        }))
    };
    told(&mut m, 1, rated(2, false, 0));
    // As the keys send it: from the rating as it will be, on the active photo alone.
    let press = |m: &mut Mirror, rate: Rate, number| {
        let change = rate.change(m.rateable().unwrap());
        m.rating_sent(&crate::rating::command(change, Vec::new()), number);
        change
    };
    // R twice before any answer: rejected, then back.
    assert_eq!(press(&mut m, Rate::Reject, 2), RatingChange::Rejected(true));
    assert_eq!(m.rateable(), Some(rated(2, true, 0)));
    assert_eq!(
        press(&mut m, Rate::Reject, 3),
        RatingChange::Rejected(false)
    );
    assert_eq!(m.rateable(), Some(rated(2, false, 0)));
    // The first answer keeps the second laid over it; the second lets both go.
    told(&mut m, 2, rated(2, true, 0));
    assert_eq!(m.rateable(), Some(rated(2, false, 0)));
    told(&mut m, 3, rated(2, false, 0));
    assert!(m.rates.is_empty());
    // A label twice the same: on, then off.
    let red = RatingChange::Label { label: 0, on: true };
    assert_eq!(press(&mut m, Rate::Label(0), 4), red);
    let off = RatingChange::Label {
        label: 0,
        on: false,
    };
    assert_eq!(press(&mut m, Rate::Label(0), 5), off);
    assert_eq!(m.rateable(), Some(rated(2, false, 0)));
    // After the answers, a press reads the rating told, as before.
    told(&mut m, 4, rated(2, false, 1));
    told(&mut m, 5, rated(2, false, 0));
    assert_eq!(press(&mut m, Rate::Label(0), 6), red);
    told(&mut m, 6, rated(2, false, 1));
    assert_eq!(press(&mut m, Rate::Label(0), 7), off);
    // Refused, it is let go and the rating told stands.
    m.apply(Event::Failed(SessionError::Refused {
        command: 7,
        error: Box::new(SessionError::NoPhoto),
    }));
    assert_eq!(m.rateable(), Some(rated(2, false, 1)));
    // R and an Undo in one turn: no `Rating`, the history through it lets it go.
    press(&mut m, Rate::Reject, 8);
    assert_eq!(m.rateable(), Some(rated(2, true, 1)));
    m.apply(Event::History(crate::testing::history::history(
        9,
        Vec::new(),
        None,
        None,
    )));
    assert_eq!(m.rateable(), Some(rated(2, false, 1)));
    // A batch on several photos, the open one among them, until its end.
    let batched = vec![a.clone(), PathBuf::from("/photos/b.ARW")];
    let three = crate::rating::command(RatingChange::Stars(3), batched);
    m.rating_sent(&three, 10);
    assert_eq!(m.rateable(), Some(rated(3, false, 1)));
    m.apply(Event::Batch(BatchEvent::Ended {
        command: 10,
        batch: BatchId(1),
        action: BatchAction::Applied,
        what: Batched::Rating(RatingChange::Stars(3)),
        named: 2,
        changed: Vec::new(),
        skipped: Vec::new(),
        cancelled: false,
        moved: Vec::new(),
    }));
    assert!(m.rates.is_empty());
    // One on other photos alone is not the open photo's.
    let others = vec![PathBuf::from("/photos/b.ARW")];
    m.rating_sent(&crate::rating::command(RatingChange::Stars(5), others), 11);
    assert!(m.rates.is_empty());
    // Another photo's rating lets go of those sent on the photo left.
    press(&mut m, Rate::Reject, 12);
    m.apply(Event::Rating(RatingState {
        through: 11,
        photo: PathBuf::from("/photos/c.ARW"),
        rating: rated(0, false, 0),
    }));
    assert!(m.rates.is_empty());
}

#[test]
fn a_failed_open_is_the_photo_s_and_a_failure_later_is_the_viewer_s() {
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/b.ARW"), 4, Instant::now());
    // The photo left on its way, the values of the old one: dropped.
    assert_eq!(m.apply(Event::Opened(photo(3))), []);
    assert_eq!(m.apply(Event::Values(report(1.0, 9))), []);
    assert_eq!(m.values, m.untouched);
    let failed = Event::Failed(SessionError::Open {
        open: 4,
        error: Box::new(SessionError::NotAMosaic),
    });
    assert_eq!(m.apply(failed), []);
    match &m.photo {
        PhotoState::Failed { path, message } => {
            assert_eq!(path, Path::new("/photos/b.ARW"));
            assert!(message.ends_with("only 16-bit mosaics can be developed so far"));
        }
        _ => panic!("the open failed"),
    }
    assert_eq!(m.failure, None);
    // With a photo open, a failure is for the Viewer; a scopes failure shows
    // nothing, never the frame.
    m.apply(Event::Opened(photo(5)));
    let reading = crate::testing::scopes::reading(true, false, false);
    m.apply(Event::Scopes(reading));
    m.apply(Event::Failed(SessionError::Scopes("no staging".to_owned())));
    assert_eq!(m.failure, None);
    m.apply(Event::Failed(SessionError::Gpu("lost".to_owned())));
    assert_eq!(m.failure.as_deref(), Some("the GPU: lost"));
}

#[test]
fn a_job_s_progress_to_its_end_asks_the_jobs_window_to_follow() {
    use apertrust_engine::jobs::{Queue, State};
    use apertrust_engine::session::JobEvent;
    use apertrust_ui::components::JobPhase;
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let id = crate::testing::jobs::ids(1)[0];
    let mut m = mirror();
    // A job the user started opens the window; its progress and its end update it.
    let added = crate::testing::jobs::added(id, Queue::UserExport, Some(7));
    assert_eq!(m.apply(added), [Reaction::Jobs(jobs::Show::Open)]);
    let progress = Event::Job {
        event: JobEvent::Progress {
            job: id,
            done: 1,
            total: Some(2),
        },
        command: None,
    };
    assert_eq!(m.apply(progress), [Reaction::Jobs(jobs::Show::Update)]);
    assert_eq!(m.jobs.view(&words)[0].phase, JobPhase::Queued);
    let ended = crate::testing::jobs::ended(id, State::Finished, None);
    assert_eq!(m.apply(ended), [Reaction::Jobs(jobs::Show::Update)]);
    assert_eq!(m.jobs.view(&words)[0].phase, JobPhase::Finished);
    // A system job turns the spinner and never opens the window.
    let other = crate::testing::jobs::ids(1)[0];
    let thumbnails = crate::testing::jobs::added(other, Queue::SystemBackground, None);
    assert_eq!(m.apply(thumbnails), [Reaction::Jobs(jobs::Show::Update)]);
}

#[test]
fn the_engine_stopping_ends_the_jobs_and_the_open_under_way() {
    use apertrust_engine::jobs::Queue;
    use apertrust_ui::components::JobPhase;
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let id = crate::testing::jobs::ids(1)[0];
    let mut m = mirror();
    m.apply(crate::testing::jobs::added(id, Queue::UserExport, Some(1)));
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    let reactions = m.apply(Event::Failed(SessionError::Stopped));
    assert_eq!(reactions, [Reaction::Jobs(jobs::Show::Update)]);
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    assert_eq!(m.jobs.view(&words)[0].phase, JobPhase::Failed);
    // No job left to end: nothing more to show.
    assert_eq!(m.apply(Event::Failed(SessionError::Stopped)), []);
}

/// A lost device leaves the engine running, so a job it runs keeps its phase until its own
/// end event, where the engine stopping ends every job as failed.
#[test]
fn a_lost_device_leaves_the_jobs_to_their_own_end() {
    use apertrust_engine::jobs::Queue;
    use apertrust_ui::components::JobPhase;
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let id = crate::testing::jobs::ids(1)[0];
    let mut m = mirror();
    m.apply(crate::testing::jobs::added(id, Queue::UserExport, Some(1)));
    let before = m.jobs.view(&words)[0].phase;
    assert_ne!(before, JobPhase::Failed);
    m.apply(Event::Failed(SessionError::DeviceLost(
        "destroyed".to_owned(),
    )));
    assert_eq!(m.jobs.view(&words)[0].phase, before);
}

/// An open asked for after the loss of the device was told is refused with the loss, which
/// ends the open as the loss's own telling does, so the Viewer stops saying it is opening.
#[test]
fn an_open_refused_for_a_lost_device_ends_the_open_under_way() {
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    m.apply(Event::Failed(SessionError::Refused {
        command: 2,
        error: Box::new(SessionError::DeviceLost("destroyed".to_owned())),
    }));
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    // Another refusal leaves an open under way alone.
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    m.apply(Event::Failed(SessionError::Refused {
        command: 3,
        error: Box::new(SessionError::NotRetryable {
            job: crate::testing::jobs::ids(1)[0],
        }),
    }));
    assert!(matches!(m.photo, PhotoState::Opening { .. }));
}

#[test]
fn a_refused_try_again_leaves_nothing_for_quitting_to_wait_for() {
    let id = crate::testing::jobs::ids(1)[0];
    let mut m = mirror();
    // Try again sent as command 5, which quitting waits for until its job is added.
    m.jobs.starting(5);
    assert!(!m.jobs.running().none());
    m.apply(Event::Failed(SessionError::Refused {
        command: 5,
        error: Box::new(SessionError::NotRetryable { job: id }),
    }));
    assert!(m.jobs.running().none());
}

/// The photo's picker readings reach the pickers' mirror; a refused `On` stops
/// showing, and so does one the session turned off again before its first reading, as
/// a change of its tool does; another photo, and a photo closed, forget it and drop
/// what it still sends.
#[test]
fn the_mirror_keeps_the_photo_s_picker() {
    use apertrust_engine::session::{PhotoModeRef, PickerReading, Region};

    let exposure = PhotoModeRef::Tool {
        tool: "exposure",
        mode: "exposure",
    };
    let reading = |through| Event::Picker {
        through,
        reading: Some(PickerReading {
            through,
            mode: exposure,
            region: Region::Area([0.02, 0.02, 0.98, 0.98]),
            tool: None,
            frame: None,
        }),
    };
    let off = |through| Event::Picker {
        through,
        reading: None,
    };
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/a.ARW"), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    m.pickers.asked(2, Some((exposure, true)));
    m.apply(refused(2, "no picker"));
    assert_eq!(m.pickers.active(), None);
    // On, then Exposure changed before its first reading: the session turns it off.
    m.pickers.asked(3, Some((exposure, true)));
    send(&mut m, 4, 0.5);
    assert_eq!(m.pickers.active(), Some(exposure));
    m.apply(off(4));
    assert_eq!(m.pickers.active(), None);
    // An end from before an `On` leaves it shown.
    m.pickers.asked(5, Some((exposure, true)));
    m.apply(off(4));
    assert_eq!(m.pickers.active(), Some(exposure));
    m.apply(reading(5));
    assert_eq!(m.pickers.active(), Some(exposure));
    m.apply(off(6));
    assert_eq!(m.pickers.active(), None);
    m.apply(reading(6));
    // Another photo: none, the photo left's readings dropped on their way.
    m.opening(PathBuf::from("/photos/b.ARW"), 7, Instant::now());
    assert_eq!(m.pickers.active(), None);
    m.apply(reading(6));
    assert_eq!(m.pickers.active(), None);
    m.apply(Event::Opened(photo(7)));
    m.apply(Event::Values(report(0.0, 7)));
    m.apply(reading(8));
    assert_eq!(m.pickers.active(), Some(exposure));
    // Closed, and what the session still sends of it.
    m.closing();
    assert_eq!(m.pickers.active(), None);
    m.apply(reading(9));
    assert_eq!(m.pickers.active(), None);
}

/// The photo mode on comes from the `PhotoMode` fact, whatever its kind (decision 124): a
/// picker on is the photo's, gone as another photo is asked for or the photo closes, and
/// one told on its way then dropped; an Adjust photo mode stays on across photos and with
/// no photo, as the session keeps it; a refused `On` stops showing.
#[test]
fn the_mirror_follows_the_photo_mode_on_of_either_kind() {
    use apertrust_engine::session::{PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef};

    let spot = PhotoModeRef::Tool {
        tool: "white_balance",
        mode: "spot",
    };
    let freehand_rotation = PhotoModeRef::Tool {
        tool: "rotate_and_perspective",
        mode: "freehand_rotation",
    };
    let told = |through, on: Option<(PhotoModeRef, PhotoModeKind)>| Event::PhotoMode {
        through,
        on: on.map(|(mode, kind)| PhotoModeOn {
            mode,
            kind,
            marks: Vec::new(),
            reading: None,
        }),
    };
    let picker = Some((spot, PhotoModeKind::Pick));
    let adjust = Some((freehand_rotation, PhotoModeKind::Adjust));
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/a.ARW"), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    m.apply(told(2, picker));
    assert_eq!(m.photo_modes.active(), Some(spot));
    // Another photo: the picker goes at once, and what the photo left told is dropped.
    m.opening(PathBuf::from("/photos/b.ARW"), 3, Instant::now());
    assert_eq!(m.photo_modes.active(), None);
    m.apply(told(2, picker));
    assert_eq!(m.photo_modes.active(), None);
    m.apply(Event::Opened(photo(3)));
    m.apply(Event::Values(report(0.0, 3)));
    // Freehand rotation, kept as another photo is asked for and as the photo closes.
    m.apply(told(4, adjust));
    m.opening(PathBuf::from("/photos/c.ARW"), 5, Instant::now());
    assert_eq!(m.photo_modes.active(), Some(freehand_rotation));
    m.apply(Event::Opened(photo(5)));
    m.closing();
    assert_eq!(m.photo_modes.active(), Some(freehand_rotation));
    m.apply(told(6, None));
    assert_eq!(m.photo_modes.active(), None);
    // A refused `On` stops showing.
    let on = PhotoModeCommand::On {
        mode: freehand_rotation,
        area: false,
        keys: Default::default(),
        settings: Vec::new(),
        channel: None,
    };
    let tools = m.tools();
    m.photo_modes.sent(7, &on, tools);
    assert_eq!(m.photo_modes.active(), Some(freehand_rotation));
    m.apply(refused(7, "no photo mode"));
    assert_eq!(m.photo_modes.active(), None);
}

/// A tool pick's command that completes a change is waited for as any completed
/// change is: the session answers it with `Saved`, the edit written or, where the pick
/// wrote nothing, reported held, so a release whose only answer is `Saved`, with no
/// `Values`, is waited for no more, and a slider's drag after it shows no Saving…; a
/// failed write of a pick is told.
#[test]
fn a_pick_is_waited_for_until_its_save_and_no_longer() {
    let edit = sidecar::path_for(&photo(1).path);
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    // A release, saved in its own batch: `Saved` alone answers it.
    let now = Instant::now();
    m.saving.sent(2, true, now);
    assert!(m.saving.writing());
    m.apply(Event::Saved {
        path: edit.clone(),
        through: 2,
    });
    assert!(!m.saving.writing());
    // A slider's drag after it: its steps wait for no write, and nothing shows.
    for (number, value) in [(3, 0.2), (4, 0.4)] {
        m.pend(number, set_exposure(value));
        m.saving.sent(number, false, now);
        m.apply(Event::Values(report(value, number)));
    }
    let later = now + SAVING_AFTER + Duration::from_millis(1);
    assert_eq!(m.saving.saving_from(), None);
    assert_eq!(m.saving.state(later), SaveState::Saved);

    // A pick whose write fails is told.
    m.saving.sent(5, true, now);
    assert_eq!(m.saving.state(later), SaveState::Saving);
    m.apply(Event::Failed(SessionError::Save {
        path: edit,
        through: 5,
        source: std::io::Error::other("disk full"),
    }));
    assert!(!m.saving.writing());
    assert!(
        m.saving
            .failed()
            .is_some_and(|why| why.contains("disk full"))
    );
}

/// Whether `values` are every tool's, untouched and unavailable, as with no photo.
fn untouched_all(values: &Values) -> bool {
    let ids: Vec<&str> = apertrust_tools::TOOLS
        .iter()
        .map(|tool| tool.definition().tool.id)
        .collect();
    let shown: Vec<&str> = values.tools.iter().map(|state| state.tool).collect();
    let controls = values.tools.iter().flat_map(|state| &state.controls);
    let coordinates = values.tools.iter().flat_map(|state| &state.views);
    let presets = values.tools.iter().flat_map(|state| &state.presets);
    ids == shown
        && !values.edited
        && controls.clone().all(|c| c.value == c.default)
        && controls.clone().all(|c| !c.available && c.mark.is_none())
        && coordinates
            .clone()
            .all(|c| !c.available && c.mark.is_none())
        && presets.clone().all(|p| p.available.is_empty())
}

#[test]
fn with_no_photo_every_tool_is_untouched_and_takes_no_edit() {
    let m = mirror();
    assert_eq!(m.shown(), Shown::Nothing);
    assert!(!m.takes_edits() && !m.shown().editable());
    assert!(untouched_all(&m.values));
    // Each control at its definition's default, whatever the photo would make it.
    for (tool, state) in apertrust_tools::TOOLS.iter().zip(&m.values.tools) {
        for (control, shown) in tool.definition().controls.iter().zip(&state.controls) {
            assert_eq!(shown.value, control.default(), "{}", control.id);
        }
    }
    // A lossless view's coordinates are there to draw, as White Balance's temperature
    // and tint are.
    let temperature = m.values.tools.iter().find(|s| s.tool == "white_balance");
    assert!(temperature.is_some_and(|state| !state.views.is_empty()));
}

/// A switch to another photo: from the moment it is asked for until its values arrive,
/// the photo left's values, history and facts stay, never the defaults, taking no edit,
/// drawn as they were for `HELD_PLAIN` and read-only after, with nothing of the photo
/// left waiting to reach the next one; what the photo left still sends changes
/// nothing; the next photo's replace them as its metadata comes, with its values in the
/// same batch.
#[test]
fn a_switch_holds_the_photo_left_until_the_next_one_s_values_arrive() {
    use crate::testing::history::{history, step};
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.5, 1)));
    let steps = vec![step(1, &["exposure"], None)];
    m.apply(Event::History(history(1, steps, None, None)));
    m.apply(Event::Scopes(crate::testing::scopes::reading(
        true, false, false,
    )));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
    assert!(m.takes_edits());
    // Another photo is asked for: the photo left's values as last shown, its history
    // and its photo held; no change waits to be shown over the next photo's values,
    // and no scopes reading.
    m.pend(2, set_exposure(2.0));
    let left = Instant::now();
    m.opening(PathBuf::from("/photos/b.ARW"), 3, left);
    let held = |m: &Mirror| {
        m.shown() == Shown::Held
            && !m.takes_edits()
            && !m.shown().editable()
            && shown(m) == ControlValue::Number(2.0)
            && m.history.as_ref().is_some_and(|h| h.through == 1)
            && m.held().is_some_and(|photo| photo.open == 1)
            && m.pending.is_empty()
            && m.scopes.measured().is_none()
    };
    assert!(held(&m));
    assert!(!untouched_all(&m.values));
    // Drawn as they were, though they take nothing, until `HELD_PLAIN`; then read-only.
    let available = |m: &Mirror| m.values.tools[0].controls[0].available;
    assert_eq!(m.inert(), Some(Shown::Photo { editable: true }));
    assert!(available(&m));
    let early = left + HELD_PLAIN / 2;
    assert_eq!(m.let_go(early), Some(HELD_PLAIN - HELD_PLAIN / 2));
    assert!(m.inert().is_some() && available(&m));
    assert_eq!(m.let_go(left + HELD_PLAIN), Some(HELD_FOR - HELD_PLAIN));
    assert_eq!(m.inert(), None);
    assert!(held(&m) && !available(&m));
    // What the photo left still sends changes nothing shown.
    m.apply(Event::Values(report(3.0, 2)));
    m.apply(Event::History(history(2, Vec::new(), None, None)));
    m.apply(Event::Scopes(crate::testing::scopes::reading(
        false, true, false,
    )));
    assert!(held(&m));
    // Asked for again before its values, the photo first left stays.
    m.opening(PathBuf::from("/photos/c.ARW"), 4, Instant::now());
    assert!(held(&m));
    // The next photo's metadata ends it, none of the photo left's history or facts
    // paired with it; its values follow in the same batch, in one apply.
    m.apply(Event::Opened(photo(4)));
    assert_eq!(m.held(), None);
    assert_eq!(m.history, None);
    m.apply(Event::Values(report(0.5, 4)));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
    assert_eq!(m.values.tools.len(), 1);
    assert_eq!(shown(&m), ControlValue::Number(0.5));
    assert!(m.takes_edits());
}

/// The photo left's values, held as another opens, end in no photo once that open
/// fails, once the photo closes, or once [`HELD_FOR`] has gone since it was first
/// left, however often another photo was asked for since; with no photo shown, there
/// is nothing to hold.
#[test]
fn a_held_photo_ends_in_no_photo_when_the_open_fails_or_is_slow() {
    let open = |m: &mut Mirror, open| {
        m.opening(PathBuf::from("/photos/a.ARW"), open, Instant::now());
        m.apply(Event::Opened(photo(open)));
        m.apply(Event::Values(report(1.5, open)));
    };
    let nothing =
        |m: &Mirror| m.shown() == Shown::Nothing && untouched_all(&m.values) && m.held().is_none();
    let mut m = mirror();
    // With no photo, nothing to hold.
    m.opening(PathBuf::from("/photos/b.ARW"), 1, Instant::now());
    assert!(nothing(&m));
    assert_eq!(m.let_go(Instant::now()), None);
    // An open that fails.
    open(&mut m, 2);
    m.opening(PathBuf::from("/photos/b.ARW"), 3, Instant::now());
    assert_eq!(m.shown(), Shown::Held);
    m.apply(Event::Failed(SessionError::Open {
        open: 3,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert!(nothing(&m));
    // A photo closed.
    open(&mut m, 4);
    m.opening(PathBuf::from("/photos/b.ARW"), 5, Instant::now());
    m.closing();
    assert!(nothing(&m));
    // A slow open, stepped on from: held until `HELD_FOR` after the first.
    open(&mut m, 6);
    let left = Instant::now();
    m.opening(PathBuf::from("/photos/b.ARW"), 7, left);
    m.opening(PathBuf::from("/photos/c.ARW"), 8, left + HELD_FOR / 2);
    let half = HELD_FOR / 2;
    assert_eq!(m.let_go(left + half), Some(HELD_FOR - half));
    assert_eq!(m.shown(), Shown::Held);
    assert_eq!(m.let_go(left + HELD_FOR), None);
    assert!(nothing(&m));
    assert_eq!(m.let_go(left + HELD_FOR * 2), None);
    // Its values, coming later, show as ever.
    m.apply(Event::Opened(photo(8)));
    m.apply(Event::Values(report(0.5, 8)));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
}

/// Stepping on, A to B to C, with B's metadata come but not its values: the facts held
/// are B's, the values still A's, drawn as live from the first switch's time; with B's
/// metadata not yet come, A's facts stay.
#[test]
fn stepping_on_holds_the_facts_of_the_latest_photo_whose_metadata_came() {
    let named = |name: &str, open| Photo {
        path: PathBuf::from(format!("/photos/{name}.ARW")),
        ..photo(open)
    };
    let path = |m: &Mirror| m.held().map(|photo| photo.path.clone());
    let mut m = mirror();
    m.apply(Event::Opened(named("a", 1)));
    m.apply(Event::Values(report(1.5, 1)));
    let left = Instant::now();
    m.opening(PathBuf::from("/photos/b.ARW"), 2, left);
    // B's metadata not yet come: A's facts stay as C is asked for.
    m.opening(PathBuf::from("/photos/c.ARW"), 3, left + HELD_PLAIN / 4);
    assert_eq!(path(&m), Some(PathBuf::from("/photos/a.ARW")));
    // Again, B's metadata come first, its values not.
    m.opening(PathBuf::from("/photos/b.ARW"), 4, left + HELD_PLAIN / 2);
    m.apply(Event::Opened(named("b", 4)));
    assert_eq!(m.held(), None);
    m.opening(PathBuf::from("/photos/c.ARW"), 5, left + HELD_PLAIN * 3 / 4);
    assert_eq!(path(&m), Some(PathBuf::from("/photos/b.ARW")));
    assert_eq!(m.shown(), Shown::Held);
    assert_eq!(shown(&m), ControlValue::Number(1.5));
    assert_eq!(m.inert(), Some(Shown::Photo { editable: true }));
    // The first switch's time still decides.
    assert_eq!(m.let_go(left + HELD_PLAIN), Some(HELD_FOR - HELD_PLAIN));
    assert_eq!(m.inert(), None);
    // C's metadata takes the facts.
    m.apply(Event::Opened(named("c", 5)));
    assert_eq!(m.held(), None);
    assert!(matches!(&m.photo, PhotoState::Open(photo) if photo.open == 5));
}

/// The next photo's metadata in one drain and its values in a later one: the photo
/// left's values stay drawn between, never the defaults, its history, facts and extent
/// gone with the metadata. Its first values, not yet live, within `HELD_PLAIN` of the
/// switch, are drawn as live, taking no edit; after it, read-only until it is live.
#[test]
fn the_next_photo_s_values_not_yet_live_are_drawn_plain_until_held_plain() {
    use crate::testing::history::{history, step};
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.5, 1)));
    let steps = vec![step(1, &["exposure"], None)];
    m.apply(Event::History(history(1, steps, None, None)));
    let left = Instant::now();
    m.opening(PathBuf::from("/photos/b.ARW"), 2, left);
    let available = |m: &Mirror| m.values.tools[0].controls[0].available;
    // Its metadata alone.
    m.apply(Event::Opened(photo(2)));
    assert_eq!(m.shown(), Shown::Held);
    assert_eq!(shown(&m), ControlValue::Number(1.5));
    assert!(!untouched_all(&m.values));
    assert_eq!(
        (m.held(), &m.history, m.values.extent),
        (None, &None, [0, 0])
    );
    assert_eq!(m.inert(), Some(Shown::Photo { editable: true }));
    // Its values, not yet live, in the next drain: drawn as live, taking no edit.
    let not_live = Values {
        live: false,
        ..report(0.5, 2)
    };
    m.apply(Event::Values(not_live.clone()));
    assert_eq!(m.shown(), Shown::Opening);
    assert_eq!(shown(&m), ControlValue::Number(0.5));
    assert_eq!(m.inert(), Some(Shown::Photo { editable: true }));
    assert!(available(&m) && !m.takes_edits());
    // Another report before live keeps that look.
    m.apply(Event::Values(not_live.clone()));
    assert!(m.inert().is_some() && available(&m));
    // From `HELD_PLAIN` after the switch, read-only as a photo opening is.
    assert_eq!(m.let_go(left + HELD_PLAIN / 2), Some(HELD_PLAIN / 2));
    assert_eq!(m.let_go(left + HELD_PLAIN), None);
    assert_eq!(m.inert(), None);
    assert_eq!(m.shown(), Shown::Opening);
    assert!(!available(&m));
    m.apply(Event::Values(not_live));
    assert!(!available(&m));
    // Live: its values, enabled, and nothing more to wait for.
    m.apply(Event::Values(report(0.5, 2)));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
    assert!(available(&m));
    assert_eq!(m.let_go(left + HELD_FOR * 2), None);
    // Live within `HELD_PLAIN`: never drawn read-only.
    let again = Instant::now();
    m.opening(PathBuf::from("/photos/c.ARW"), 3, again);
    m.apply(Event::Opened(photo(3)));
    m.apply(Event::Values(Values {
        live: false,
        ..report(0.2, 3)
    }));
    m.apply(Event::Values(report(0.2, 3)));
    assert_eq!(
        (m.shown(), m.inert()),
        (Shown::Photo { editable: true }, None)
    );
    assert_eq!(m.let_go(again + HELD_PLAIN), None);
    assert!(available(&m));
}

#[test]
fn a_photo_open_for_viewing_only_takes_no_edit_and_its_resets_are_disabled() {
    let mut m = mirror();
    let mut view_only = photo(1);
    view_only.view_only = Some(sidecar::ViewOnly {
        build: None,
        reason: sidecar::Reason::Newer(sidecar::Newer::Version(9)),
    });
    m.apply(Event::Opened(view_only));
    m.apply(Event::Values(report(0.0, 1)));
    assert_eq!(m.shown(), Shown::Photo { editable: false });
    assert!(!m.takes_edits() && !m.shown().editable());
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    m.apply(Event::Opened(photo(2)));
    m.apply(Event::Values(report(0.0, 2)));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
}

#[test]
fn a_failed_open_leaves_no_photo_in_the_tools_panel() {
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.5, 1)));
    m.apply(Event::Scopes(crate::testing::scopes::reading(
        true, false, false,
    )));
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    let failed = Event::Failed(SessionError::Open {
        open: 2,
        error: Box::new(SessionError::NotAMosaic),
    });
    m.apply(failed);
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    assert_eq!(m.shown(), Shown::Nothing);
    assert!(untouched_all(&m.values) && m.pending.is_empty());
    assert!(m.scopes.measured().is_none());
    // The next photo opening shows no photo until its values arrive.
    m.opening(PathBuf::from("/photos/c.ARW"), 3, Instant::now());
    assert_eq!(m.shown(), Shown::Nothing);
    m.apply(Event::Opened(photo(3)));
    assert_eq!(m.shown(), Shown::Nothing);
    m.apply(Event::Values(report(0.0, 3)));
    assert_eq!(m.shown(), Shown::Photo { editable: true });
}

#[test]
fn opening_another_photo_forgets_the_last_one_s_frame_failure_and_save() {
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Failed(SessionError::Gpu("lost".to_owned())));
    m.opening(PathBuf::from("/photos/b.ARW"), 2, Instant::now());
    assert_eq!(m.failure, None);
    assert!(m.frame.is_none());
    assert_eq!(m.saving.state(Instant::now()), SaveState::None);
    assert!(matches!(m.photo, PhotoState::Opening { open: 2, .. }));
    assert_eq!(m.apply(Event::Opened(photo(2))), []);
    assert!(matches!(m.photo, PhotoState::Open(_)));
    assert!(!m.saving.writing());
}

/// Reset is available while a tool every photo runs is not applied, the history's end
/// before its default step, though the edit holds nothing: Reset applies it (decision
/// 78). A switched tool off is no reason, and the edit's `edited` stays as it was.
#[test]
fn reset_is_available_while_a_default_tool_is_not_applied() {
    let mut mirror = mirror();
    assert!(!mirror.values.edited);
    assert!(mirror.values.tools.iter().any(|state| !state.enabled));
    assert!(!mirror.resettable());
    let exposure = (mirror.values.tools.iter_mut())
        .find(|state| state.tool == "exposure")
        .unwrap();
    exposure.enabled = false;
    assert!(mirror.resettable());
    assert!(!mirror.values.edited);
}

/// The photo's history (decision 78): the latest by its `through`, an earlier one
/// arriving late dropped; the photo left's while another photo opens, until that one's
/// metadata, then none until its own, an earlier open's dropped; none once the photo
/// closes or an open fails.
#[test]
fn the_mirror_keeps_the_photo_s_latest_history() {
    use crate::testing::history::{history, step};
    use apertrust_engine::session::{Move, StepId};

    let one = |through, undo| {
        let steps = vec![step(1, &["exposure"], None)];
        Event::History(history(through, steps, undo, None))
    };
    let undo = |m: &Mirror| m.history.as_ref().map(|h| (h.through, h.undo));
    let mut m = mirror();
    // None before a photo opens.
    m.apply(one(1, None));
    assert_eq!(undo(&m), None);
    m.opening(PathBuf::from("/photos/a.ARW"), 1, Instant::now());
    m.apply(one(1, None));
    assert_eq!(undo(&m), None);
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    m.apply(one(1, None));
    assert_eq!(undo(&m), Some((1, None)));
    let back = Some(Move::Steps {
        first: StepId(1),
        count: 1,
        photos: 1,
    });
    m.apply(one(4, back));
    assert_eq!(undo(&m), Some((4, back)));
    // An earlier one, late.
    m.apply(one(3, None));
    assert_eq!(undo(&m), Some((4, back)));
    // One with the same `through`, as an open sends again once live where the decode
    // describes the steps anew: the later replaces it (`docs/events.md`, the history).
    m.apply(one(4, None));
    assert_eq!(undo(&m), Some((4, None)));
    m.apply(one(4, back));
    // Another photo: the photo left's held until the next one's metadata, what it
    // still sends dropped on its way; then none until its own.
    m.opening(PathBuf::from("/photos/b.ARW"), 5, Instant::now());
    assert_eq!(undo(&m), Some((4, back)));
    m.apply(one(6, None));
    assert_eq!(undo(&m), Some((4, back)));
    m.apply(Event::Opened(photo(5)));
    assert_eq!(undo(&m), None);
    m.apply(Event::Values(report(0.0, 5)));
    m.apply(one(5, None));
    assert_eq!(undo(&m), Some((5, None)));
    // Closed, and what the session still sends of it.
    m.closing();
    assert_eq!(undo(&m), None);
    m.apply(one(6, back));
    assert_eq!(undo(&m), None);
    // An open that fails.
    m.opening(PathBuf::from("/photos/c.ARW"), 7, Instant::now());
    m.apply(Event::Opened(photo(7)));
    m.apply(one(7, back));
    assert_eq!(undo(&m), Some((7, back)));
    m.apply(Event::Failed(SessionError::Open {
        open: 7,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert_eq!(undo(&m), None);
}

/// The mirror keeps the session's latest view by its `through`, one arriving late
/// dropped, and keeps it as another photo opens (decision 99).
#[test]
fn the_mirror_keeps_the_session_s_latest_view() {
    use apertrust_engine::session::{View, ViewScale, ViewState};
    use apertrust_engine::view::place;

    let told = |scale, centre, through| {
        let view = View { scale, centre };
        Event::View(ViewState {
            through,
            view,
            placement: Some(place([6000, 4000], (2400, 1600), &view)),
        })
    };
    let mut m = mirror();
    assert_eq!(m.view, None);
    m.apply(told(ViewScale::Factor(1.0), [0.3, 0.4], 2));
    m.apply(told(ViewScale::Factor(2.0), [0.6, 0.5], 4));
    // An earlier one, late.
    m.apply(told(ViewScale::Fit, [0.5, 0.5], 3));
    let view = m.view.expect("the session's view");
    assert_eq!(view.through, 4);
    assert_eq!(view.view.scale, ViewScale::Factor(2.0));
    assert_eq!(view.placement.map(|p| p.render), Some(1.0));
    // Not a photo's: another photo opening keeps it.
    m.opening(PathBuf::from("/photos/b.ARW"), 5, Instant::now());
    assert_eq!(m.view.map(|v| v.through), Some(4));
}

use apertrust_engine::jobs::{JobEvent, Message, Queue, State};
use apertrust_engine::session::LibraryEvent;
use apertrust_engine::session::library::{EditState, Photo as Listed};

fn listed(open: u64, names: &[&str], done: bool) -> Event {
    let photos = names
        .iter()
        .map(|name| Listed {
            name: (*name).to_owned(),
            size: 1,
            modified: None,
            edit: EditState::None,
            rating: Default::default(),
            fields: Default::default(),
        })
        .collect();
    Event::Library(LibraryEvent::Listed { open, photos, done })
}

fn folder_opened(open: u64, folder: &str) -> Event {
    Event::Library(LibraryEvent::Opened {
        open,
        name: "Wedding".to_owned(),
        folder: PathBuf::from(folder),
        card: None,
    })
}

#[test]
fn a_folder_opens_to_done_and_joins_the_recent_folders_once() {
    let mut m = mirror();
    m.folder.opening(PathBuf::from("/photos/Wedding"), 3);
    assert_eq!(
        m.apply(folder_opened(3, "/photos/Wedding")),
        [Reaction::FolderOpened(PathBuf::from("/photos/Wedding"))]
    );
    assert_eq!(m.apply(listed(3, &["a.ARW"], false)), []);
    assert_eq!(m.apply(listed(3, &["b.ARW"], true)), []);
    let folder::Folder::Open(listing) = &m.folder.folder else {
        panic!("open: {:?}", m.folder.folder);
    };
    assert_eq!(listing.photos.len(), 2);
    assert!(listing.done);
    // The photo is no folder's business: nothing of it changed.
    assert!(matches!(m.photo, PhotoState::None));
}

#[test]
fn a_second_open_drops_the_first_one_s_late_events_and_a_failure_says_so() {
    let mut m = mirror();
    m.folder.opening(PathBuf::from("/photos/one"), 2);
    m.folder.opening(PathBuf::from("/photos/two"), 3);
    assert_eq!(m.apply(folder_opened(2, "/photos/one")), []);
    assert_eq!(m.apply(listed(2, &["late.ARW"], true)), []);
    assert!(matches!(m.folder.folder, folder::Folder::Opening { .. }));
    let failed = Event::Library(LibraryEvent::Failed {
        open: 3,
        reason: "the folder is missing".to_owned(),
    });
    assert_eq!(
        m.apply(failed),
        [Reaction::FolderFailed {
            path: PathBuf::from("/photos/two"),
            reason: "the folder is missing".to_owned()
        }]
    );
    // A close ends it all, whatever the reading still sends.
    m.folder.opening(PathBuf::from("/photos/three"), 4);
    m.apply(folder_opened(4, "/photos/three"));
    m.folder.closing(5);
    assert_eq!(m.apply(listed(4, &["late.ARW"], true)), []);
    m.apply(Event::Library(LibraryEvent::Closed { open: 5 }));
    assert_eq!(m.folder.folder, folder::Folder::None);
}

#[test]
fn the_folder_s_reading_turns_the_spinner_but_never_opens_the_jobs_window() {
    let mut m = mirror();
    let job = crate::testing::jobs::ids(1)[0];
    let added = Event::Job {
        event: JobEvent::Added {
            job,
            kind: "folder",
            queue: Some(Queue::UserBackground),
            title: Message::new("job-folder"),
            cancellable: true,
            destination: None,
            detail: None,
            progress: Default::default(),
            retries: None,
            quiet: false,
        },
        command: Some(7),
    };
    m.folder.opening(PathBuf::from("/photos/Wedding"), 7);
    // Shown in the jobs' list, so the spinner turns, but nothing opens the window.
    assert_eq!(m.apply(added), [Reaction::Jobs(jobs::Show::Update)]);
    // Cancelled from the jobs window, the open is over and says it was cancelled.
    let ended = Event::Job {
        event: JobEvent::Ended {
            job,
            state: State::Cancelled,
            outcome: None,
            failure: None,
            at: std::time::SystemTime::UNIX_EPOCH,
            offers: Vec::new(),
        },
        command: None,
    };
    m.apply(ended);
    assert!(matches!(
        m.folder.folder,
        folder::Folder::Failed { reason: None, .. }
    ));
}

#[test]
fn the_active_cell_follows_the_photo_and_the_listing_without_a_scan_each_frame() {
    let mut m = mirror();
    m.folder.opening(PathBuf::from("/photos"), 2);
    m.opening(PathBuf::from("/photos/b.ARW"), 3, Instant::now());
    m.apply(folder_opened(2, "/photos"));
    // The listing's first chunk has not reached the photo yet.
    m.apply(listed(2, &["a.ARW"], false));
    assert_eq!(m.folder.active(), None);
    m.apply(listed(2, &["b.ARW", "c.ARW"], true));
    assert_eq!(m.folder.active(), Some(1));
    // Another photo of the folder opens, and then one of another folder.
    m.opening(PathBuf::from("/photos/c.ARW"), 4, Instant::now());
    assert_eq!(m.folder.active(), Some(2));
    m.opening(PathBuf::from("/elsewhere/c.ARW"), 5, Instant::now());
    assert_eq!(m.folder.active(), None);
}

#[test]
fn the_open_photo_s_cell_and_the_edited_sort_follow_its_edit_at_once() {
    use apertrust_ui::components::{Sort, SortKey};
    let mut m = mirror();
    m.folder.sort(Sort {
        key: SortKey::Edited,
        descending: false,
    });
    m.folder.opening(PathBuf::from("/photos"), 2);
    m.apply(folder_opened(2, "/photos"));
    m.apply(listed(2, &["a.ARW", "b.ARW"], true));
    m.opening(PathBuf::from("/photos/a.ARW"), 3, Instant::now());
    m.apply(Event::Opened(photo(3)));
    let edit = |m: &Mirror| match &m.folder.folder {
        folder::Folder::Open(listing) => listing.photos[0].edit.clone(),
        other => panic!("not open: {other:?}"),
    };
    // Untouched, a.ARW comes first by its name.
    m.apply(Event::Values(report(0.0, 1)));
    assert_eq!(edit(&m), EditState::None);
    assert_eq!(m.folder.order(), [0, 1]);
    // Edited, its cell says so and it moves after the photos without an edit.
    m.apply(Event::Values(report(1.0, 2)));
    assert_eq!(edit(&m), EditState::Edited);
    assert_eq!(m.folder.order(), [1, 0]);
    assert_eq!(m.folder.active_shown(), Some(1));
    // Reset, it is back.
    m.apply(Event::Values(report(0.0, 3)));
    assert_eq!(edit(&m), EditState::None);
    assert_eq!(m.folder.order(), [0, 1]);
}

/// A frame including `through` commands, on a buffer of the tests' one GPU device (a
/// driver may refuse a second one while the first is held); `None` with no adapter.
fn gpu_frame(through: u64) -> Option<Frame> {
    use apertrust_engine::compute::Timings;
    use apertrust_engine::gpu::{GpuContext, GpuOptions};
    use apertrust_engine::session::FramePlace;
    static GPU: std::sync::OnceLock<Option<GpuContext>> = std::sync::OnceLock::new();
    let gpu = GPU
        .get_or_init(|| pollster::block_on(GpuContext::new(&GpuOptions::default())).ok())
        .as_ref()?;
    Some(Frame {
        buffer: gpu.device.create_buffer(&eframe::wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: eframe::wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
        width: 2,
        height: 2,
        through,
        timings: Timings::default(),
        latency_ms: 0.0,
        place: FramePlace {
            scale: 1.0,
            origin: [0, 0],
            extent: [2, 2],
        },
        overview: None,
        detail_pending: false,
    })
}

/// A picture `side` pixels square.
fn square(side: u32) -> Thumbnail {
    Thumbnail {
        width: side,
        height: side,
        pixels: vec![100; (side * side * 4) as usize].into(),
    }
}

/// The picture of the photo opened `open`, from `source`.
fn open_preview(open: u64, picture: Option<Thumbnail>, source: PreviewSource) -> Event {
    Event::OpenPreview(OpenPreview {
        open,
        picture,
        source,
    })
}

/// `report`'s values, not yet live.
fn not_live(exposure: f32, through: u64) -> Values {
    Values {
        live: false,
        ..report(exposure, through)
    }
}

/// A photo opens in stages (decision 77): in the click's frame the largest thumbnail
/// the folder holds; the session's picture where larger; its values read-only, every
/// control disabled, nothing taken; then live, the picture gone with the first frame
/// and the controls enabled in the same apply.
#[test]
fn a_photo_opens_in_stages_read_only_until_it_is_live() {
    let mut m = mirror();
    m.folder.opening(PathBuf::from("/photos/Wedding"), 1);
    m.apply(folder_opened(1, "/photos/Wedding"));
    m.apply(listed(1, &["a.ARW"], true));
    for side in [128, 256] {
        m.apply(Event::Library(LibraryEvent::Thumbnail {
            open: 1,
            photo: "a.ARW".to_owned(),
            size: side,
            image: Some(square(side)),
        }));
    }
    let now = Instant::now();
    m.opening(PathBuf::from("/photos/Wedding/a.ARW"), 5, now);
    let shown = |m: &Mirror| m.picture().map(|(p, _)| (p.image.width, p.rendered));
    assert_eq!(shown(&m), Some((256, false)));
    assert_eq!(m.shown(), Shown::Nothing);
    // The session's picture, larger, takes its place.
    m.apply(open_preview(5, Some(square(1024)), PreviewSource::Embedded));
    assert_eq!(shown(&m), Some((1024, false)));
    // Stage 2: the values, read-only.
    m.apply(Event::Opened(Photo {
        path: PathBuf::from("/photos/Wedding/a.ARW"),
        ..photo(5)
    }));
    m.apply(Event::Values(not_live(1.5, 6)));
    assert_eq!(m.shown(), Shown::Opening);
    assert!(!m.takes_edits() && !m.shown().editable() && !m.live());
    let exposure = &m.values.tools[0].controls[0];
    assert_eq!(exposure.value, ControlValue::Number(1.5));
    assert!(!exposure.available);
    assert_eq!(m.opening_name().as_deref(), Some("a.ARW"));
    assert_eq!(shown(&m), Some((1024, false)));
    // Stage 3: live, the controls and the frame in one burst.
    m.apply(Event::Values(report(1.5, 6)));
    let Some(frame) = gpu_frame(6) else {
        return;
    };
    // The swap the Viewer fades, once: an edit's frame after it is not one.
    let generation = m.picture().map(|(_, generation)| generation).unwrap();
    assert_eq!(
        m.apply(Event::Frame(frame)),
        [Reaction::Swapped {
            open: 5,
            generation
        }]
    );
    assert_eq!(m.apply(Event::Frame(gpu_frame(7).unwrap())), []);
    assert_eq!(m.shown(), Shown::Photo { editable: true });
    assert!(m.takes_edits() && m.live());
    assert!(m.values.tools[0].controls[0].available);
    assert_eq!(m.picture(), None);
    assert_eq!(m.opening_name(), None);
    assert!(!m.rendering(now + RENDERING_AFTER));
    // Another photo, with no picture in hand: its first frame replaces the last photo's
    // frame by a cut, never a fade.
    m.opening(PathBuf::from("/photos/Wedding/b.ARW"), 8, now);
    assert!(m.frame.is_none() && m.picture().is_none());
    m.apply(Event::Opened(Photo {
        path: PathBuf::from("/photos/Wedding/b.ARW"),
        ..photo(8)
    }));
    m.apply(Event::Values(report(0.0, 9)));
    assert_eq!(m.apply(Event::Frame(gpu_frame(9).unwrap())), []);
}

/// The session's picture is taken for the latest open alone, before it is live: an
/// earlier open's, and one after the live frame, are dropped; a rendered one replaces
/// even a larger picture.
#[test]
fn a_stale_open_preview_is_dropped() {
    let mut m = mirror();
    m.opening(PathBuf::from("b.ARW"), 4, Instant::now());
    m.opening(PathBuf::from("c.ARW"), 5, Instant::now());
    m.apply(open_preview(4, Some(square(512)), PreviewSource::Embedded));
    assert_eq!(m.picture(), None);
    m.apply(open_preview(5, Some(square(512)), PreviewSource::Embedded));
    m.apply(open_preview(5, Some(square(256)), PreviewSource::Rendered));
    assert_eq!(
        m.picture().map(|(p, _)| (p.image.width, p.rendered)),
        Some((256, true))
    );
    m.apply(Event::Opened(photo(5)));
    m.apply(Event::Values(report(0.0, 6)));
    m.apply(open_preview(5, Some(square(1024)), PreviewSource::Rendered));
    assert_eq!(
        m.picture().map(|(p, _)| p.image.width),
        Some(256),
        "after live"
    );
}

/// Rendering… only once the photo is still not live a second after it was asked for,
/// and never once it is (decision 77).
#[test]
fn rendering_shows_only_a_second_after_the_click_while_not_live() {
    let mut m = mirror();
    let asked = Instant::now();
    assert!(!m.rendering(asked + RENDERING_AFTER));
    m.opening(PathBuf::from("b.ARW"), 2, asked);
    assert!(!m.rendering(asked));
    assert!(!m.rendering(asked + RENDERING_AFTER - Duration::from_millis(1)));
    assert!(m.rendering(asked + RENDERING_AFTER));
    assert_eq!(m.rendering_from(), Some(asked + RENDERING_AFTER));
    // Its values, not live: still rendering.
    m.apply(Event::Opened(photo(2)));
    m.apply(Event::Values(not_live(0.0, 3)));
    assert!(m.rendering(asked + 2 * RENDERING_AFTER));
    // Live: gone.
    m.apply(Event::Values(report(0.0, 3)));
    assert!(!m.rendering(asked + 2 * RENDERING_AFTER));
    assert_eq!(m.rendering_from(), None);
}

/// A change refused because the photo was not live is dropped with nothing said; an
/// earlier open's failure is no concern of this one's; a decode failing after `Opened`
/// fails the open, its picture gone.
#[test]
fn a_not_live_refusal_shows_nothing_and_a_late_failure_ends_the_open() {
    let mut m = mirror();
    m.opening(PathBuf::from("b.ARW"), 2, Instant::now());
    m.apply(open_preview(2, Some(square(64)), PreviewSource::Embedded));
    m.apply(Event::Opened(photo(2)));
    m.apply(Event::Values(not_live(0.0, 3)));
    m.apply(Event::Failed(SessionError::Refused {
        command: 3,
        error: Box::new(SessionError::NotLive),
    }));
    assert_eq!(m.failure, None);
    let failed = |open| {
        Event::Failed(SessionError::Open {
            open,
            error: Box::new(SessionError::NotAMosaic),
        })
    };
    m.apply(failed(1));
    assert!(matches!(m.photo, PhotoState::Open(_)));
    m.apply(failed(2));
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    assert_eq!(m.picture(), None);
    assert_eq!(m.shown(), Shown::Nothing);
    assert_eq!(m.saving.state(Instant::now()), SaveState::None);
}

/// Through a real session: a photo's steps, saved in its sidecar (step 9.5), are in the
/// History tab again once it is opened again, after another photo, each a line of its
/// own, the end on the last.
#[test]
fn a_real_session_s_reopened_photo_shows_its_steps_in_the_history_tab() {
    use apertrust_engine::session::Command;

    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("history-reopened");
    let (path, other) = (folder.join("steps.ARW"), folder.join("other.ARW"));
    live.open(&path);
    live.until_live();
    let set = |control: &str, value| Command::SetControl {
        tool: "exposure".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    // A new photo's default steps, then the two changes'.
    let n = apertrust_engine::history::default_tools(
        apertrust_tools::TOOLS,
        apertrust_operations::OPERATIONS,
    )
    .len();
    live.session.send(set("exposure", 1.0));
    live.session.send(set("black_level_correction", 0.01));
    live.until(|m| m.history.as_ref().is_some_and(|h| h.steps.len() == n + 2));
    let ids: Vec<_> = (live.mirror.history.as_ref().unwrap().steps.iter())
        .map(|step| step.id)
        .collect();
    live.open(&other);
    live.until_live();
    live.open(&path);
    live.until_live();
    live.until(|m| m.history.as_ref().is_some_and(|h| h.steps.len() == n + 2));
    let history = live.mirror.history.clone().expect("the photo's history");
    let read: Vec<_> = history.steps.iter().map(|step| step.id).collect();
    assert_eq!((read, history.end), (ids, n + 2));
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let today = crate::history::today();
    let now = crate::history::Now {
        tools: &live.mirror.values.tools,
        image: live.mirror.photo.image(),
    };
    let tools = live.mirror.tools();
    let listed = crate::history::listed(Some(&history), tools, &now, &words, today);
    let steps = (listed.lines())
        .filter(|line| matches!(line.place, crate::history::Place::Step { .. }))
        .count();
    assert_eq!(steps, n + 2, "{listed:?}");
    // The default steps read back numbered 1 to n, the Defaults group's, the changes'
    // after them.
    let defaults: Vec<usize> = (listed.entries.iter())
        .find_map(|entry| match entry {
            crate::history::Entry::Group {
                key: crate::history::GroupKey::Defaults,
                lines,
                ..
            } => Some(
                (lines.iter())
                    .filter_map(|line| match line.place {
                        crate::history::Place::Step { number, .. } => Some(number),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .expect("the Defaults group");
    assert_eq!(defaults, (1..=n).rev().collect::<Vec<_>>(), "{listed:?}");
    drop(live);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Through a real session: a plain click on a step in the History section, the app's
/// own drawing of the session's history, asks to go to it, and the session, sent that,
/// takes the edit back to that step; Shift-click asks to open its tool and nothing
/// else.
#[test]
fn a_plain_click_on_a_step_takes_a_real_session_s_edit_back_to_it() {
    use apertrust_engine::session::Command;
    use apertrust_ui::testing::harness;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("history-click");
    let path = folder.join("steps.ARW");
    live.open(&path);
    live.until_live();
    // Two steps, on two controls, so they never merge.
    let set = |control: &str, value| Command::SetControl {
        tool: "exposure".to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    // After a new photo's default steps.
    let n = apertrust_engine::history::default_tools(
        apertrust_tools::TOOLS,
        apertrust_operations::OPERATIONS,
    )
    .len();
    live.session.send(set("exposure", 1.0));
    live.session.send(set("black_level_correction", 0.01));
    live.until(|m| m.history.as_ref().is_some_and(|h| h.steps.len() == n + 2));
    assert!(live.mirror.takes_edits());
    let history = live.mirror.history.clone().expect("the photo's history");
    let first = history.steps[n].id;
    // Black level as the second step found it: its value at the first.
    let before = history.steps[n + 1].changes[0].controls[0].before.clone();
    let (first_name, second_name) = (
        format!("Step {}: Exposure", n + 1),
        format!("Step {}: Exposure", n + 2),
    );

    struct Scene {
        live: Live,
        actions: Vec<crate::history::Pressed>,
        commands: Vec<Command>,
    }
    let mut harness = harness()
        .with_size(eframe::egui::vec2(320.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui_state(
            |ui, scene: &mut Scene| {
                // As the History tab draws it, through its `UtilityTool`.
                let settings = crate::settings::Settings::default();
                let words = apertrust_ui::translator(ui.ctx());
                let mut cx = crate::tool_panel::utility::Context {
                    mirror: Some(&scene.live.mirror),
                    registry: Some(registry()),
                    settings: &settings,
                    words: &words,
                    commands: &mut scene.commands,
                };
                let mut tool = crate::history::HistoryTool { alone: true };
                let head = crate::tool_panel::header::Head {
                    open: true,
                    ..crate::tool_panel::header::Head::default()
                };
                let rows = |ui: &mut eframe::egui::Ui| {
                    crate::tool_panel::utility::rows(ui, &mut tool, &mut cx)
                };
                let (_, (_, asked)) =
                    crate::history::tab(ui, registry(), head, false, rows, |_| {});
                scene.actions.extend(asked);
            },
            Scene {
                live,
                actions: Vec::new(),
                commands: Vec::new(),
            },
        );
    harness.run();
    // A line by its number and tool, whatever it says changed after them.
    fn item<'a>(harness: &'a Harness<'_, Scene>, name: &str) -> egui_kittest::Node<'a> {
        let named = |node: &egui_kittest::Node<'_>| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label.starts_with(&format!("{name}, "))
        };
        (harness.query_all_by_role(eframe::egui::accesskit::Role::TreeItem))
            .find(named)
            .unwrap_or_else(|| panic!("no line {name}"))
    }
    item(&harness, &first_name).click();
    harness.run();
    let go_to = Command::GoTo { step: Some(first) };
    assert_eq!(harness.state().commands, std::slice::from_ref(&go_to));
    assert!(harness.state().actions.is_empty());
    // The app sends it; the session goes there.
    let live = &mut harness.state_mut().live;
    live.session.send(go_to);
    live.until(|m| m.history.as_ref().is_some_and(|h| h.end == n + 1));
    assert_eq!(live.exposure("exposure"), Some(ControlValue::Number(1.0)));
    assert_eq!(live.exposure("black_level_correction"), Some(before));
    // Shift-click: the tool, and no step gone to.
    harness.state_mut().actions.clear();
    harness.run();
    item(&harness, &second_name).click_modifiers(eframe::egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        harness.state().actions,
        [crate::history::Pressed::Open("exposure")]
    );
    drop(harness);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Through a real session (decision 77): the picture, the values read-only, then live
/// with the first frame, in that order.
#[test]
fn a_real_session_opens_a_photo_in_stages() {
    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("stages");
    let path = folder.join("embedded.ARW");
    live.open(&path);
    live.until_live();
    let shown: Vec<(Shown, bool)> = live.seen.iter().map(|(s, p, _)| (*s, *p)).collect();
    let opening = shown.iter().position(|s| *s == (Shown::Opening, true));
    let photo = shown
        .iter()
        .position(|s| s.0 == Shown::Photo { editable: true });
    assert!(
        matches!((opening, photo), (Some(o), Some(p)) if o < p),
        "{shown:?}"
    );
    assert_eq!(
        shown.last(),
        Some(&(Shown::Photo { editable: true }, false))
    );
    drop(live);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Through a real session: a photo whose edit a newer Apertrust wrote goes live for
/// viewing only (decision 43).
#[test]
fn a_real_session_s_view_only_photo_ends_not_editable() {
    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("view-only");
    let path = folder.join("newer.ARW");
    let xml = apertrust_engine::sidecar::to_xml(
        &apertrust_engine::edit::Edit::default(),
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        "9.0.0",
    )
    .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&path), xml).unwrap();
    live.open(&path);
    live.until_live();
    assert_eq!(live.mirror.shown(), Shown::Photo { editable: false });
    assert!(!live.mirror.takes_edits());
    drop(live);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Through a real session, switching quickly A → B → C: only C is shown, whatever A's
/// and B's jobs still send.
#[test]
fn a_real_session_switched_quickly_shows_only_the_last_photo() {
    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("switch");
    let [a, b, c] = ["a.ARW", "b.ARW", "c.ARW"].map(|name| folder.join(name));
    live.open(&a);
    live.open(&b);
    let last = live.open(&c);
    live.until_live();
    assert_eq!(live.mirror.photo.open(), Some(last));
    assert!(
        live.seen
            .iter()
            .all(|(_, _, path)| path.as_deref() == Some(c.as_path())),
        "{:?}",
        live.seen
    );
    drop(live);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A photo opened alone (`docs/library.md`, One photo): the Browser holds it by
/// itself, its cell following its edit, while no folder is shown and nothing reaches
/// the recents, whatever the photo's events say. Open This Folder then opens its folder,
/// which joins the recents, the photo active in it.
#[test]
fn a_photo_alone_lists_nothing_and_its_folder_opens_with_it_active() {
    let mut m = mirror();
    let path = PathBuf::from("/photos/a.ARW");
    m.folder.alone(1, vec![path.clone()]);
    // No thumbnail until one is asked for and comes.
    let key = crate::folder::CellKey::Path(path.clone());
    assert_eq!(m.folder.thumbnail(&key, 128), None);
    m.opening(path.clone(), 1, Instant::now());
    let mut reactions = m.apply(Event::Opened(photo(1)));
    reactions.extend(m.apply(Event::Values(report(1.0, 1))));
    assert_eq!(reactions, []);
    let [photo] = m.folder.photos() else {
        panic!("not one photo alone: {:?}", m.folder.folder);
    };
    assert_eq!(photo.name, "a.ARW");
    assert_eq!(photo.edit, EditState::Edited);
    assert_eq!(m.folder.active_shown(), Some(0));
    assert_eq!(m.folder.shown(), None);
    // Open This Folder: the photo stays open, active once its folder is listed.
    let (_, folder) = m.folder.alone_active().expect("its folder");
    let folder = folder.to_owned();
    assert_eq!(folder, PathBuf::from("/photos"));
    m.folder.opening(folder, 2);
    assert_eq!(
        m.apply(folder_opened(2, "/photos")),
        [Reaction::FolderOpened(PathBuf::from("/photos"))]
    );
    m.apply(listed(2, &["0.ARW", "a.ARW"], true));
    assert_eq!(m.folder.active(), Some(1));
    assert!(matches!(m.photo, PhotoState::Open(_)));
}

/// A tool's code is handed the photo's context with the stage the session reports for
/// that tool (`ToolState::stage`), as the session hands it; another tool's has none.
#[test]
fn a_tool_s_image_carries_the_stage_the_session_reports_for_it() {
    let mut m = mirror();
    m.apply(Event::Opened(photo(1)));
    let mut values = report(0.0, 0);
    values.tools[0].stage = Some([62, 84]);
    m.apply(Event::Values(values));
    let image = m.tool_image("exposure");
    assert_eq!(image.stage, Some([62, 84]));
    assert_eq!([image.width, image.height], [84, 62]);
    assert_eq!(m.tool_image("grain").stage, None);
}
