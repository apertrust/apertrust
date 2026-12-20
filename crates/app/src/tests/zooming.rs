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

//! The zoom carried from photo to photo, and turned with it.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::testing::actions::registry;
use crate::testing::session::Recorded;
use crate::window::RESIZE_SETTLED;

/// Where the commands `sent` hold `command`, first.
fn sent_at(sent: &[Command], command: &Command) -> Option<usize> {
    sent.iter().position(|sent| sent == command)
}

/// A way in fits the zoom, whatever it was, and tells the session Fit before the photo
/// it opens renders: File › Open…, a drop, Open With and the command line's raws,
/// opened alone; Open Folder…, Open Recent, Collections' recents and a dropped folder,
/// ways in; a folder chosen in Collections' tree; each after File › Close too. A folder
/// that holds the photo shown keeps the photo, and its zoom.
#[test]
fn opening_a_folder_or_a_file_fits() {
    let fit = Some(zoom::Zoomed::FIT);
    for carried in CARRIED {
        for closed in [false, true] {
            // Alone.
            let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
            if closed {
                close(&mut remembered, &mut m, &mut sender(&mut sent));
            }
            let (mut zoom, raw) = (carried, at.join("R0001175.DNG"));
            open_alone(vec![raw.clone()], &mut zoom, &mut m, &mut sender(&mut sent));
            let open = sent_at(&sent, &Command::Open(raw)).expect("the open");
            let view = sent_at(&sent, &fitted()).expect("Fit");
            assert_eq!(Some(zoom), fit, "{carried:?}, closed {closed}");
            assert!(view < open, "{carried:?}: {sent:?}");

            // A folder, as a way in or from the tree, its photo opening once listed.
            for change in [FolderChange::WayIn, FolderChange::Choose] {
                let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
                if closed {
                    close(&mut remembered, &mut m, &mut sender(&mut sent));
                }
                let (mut zoom, kept) = (carried, last(Some("b.ARW")));
                let path = kept.path.clone();
                change_folder(
                    path,
                    change,
                    Some(&kept),
                    &mut remembered,
                    &mut zoom,
                    &mut m,
                    &mut sender(&mut sent),
                );
                assert_eq!(Some(zoom), fit, "{carried:?}, {change:?}, closed {closed}");
                let listing = m.folder.latest();
                m.apply(folder_opened(listing, &kept.path));
                m.apply(listed(listing, &["a.ARW", "b.ARW"], true));
                remembered.restore(&mut m, &mut sender(&mut sent));
                let open = sent_at(&sent, &Command::Open(kept.path.join("b.ARW")));
                let view = sent_at(&sent, &fitted()).expect("Fit");
                assert!(view < open.expect("the open"), "{change:?}: {sent:?}");
            }
        }

        // The photo's own folder: nothing closes, and nothing fits.
        let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
        let mut zoom = carried;
        change_folder(
            at,
            FolderChange::WayIn,
            None,
            &mut remembered,
            &mut zoom,
            &mut m,
            &mut sender(&mut sent),
        );
        assert_eq!(zoom, carried);
        assert_eq!(sent_at(&sent, &fitted()), None, "{sent:?}");
    }
}

/// The app starts at Fit, the view the session starts at, which the app counts as sent
/// (`ViewSync::sent`), never kept in settings; what was open last reopens through it,
/// sending no view.
#[test]
fn starting_the_app_fits() {
    for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
        let shell = Shell::new(&Settings::default(), Locale::EnGb, os);
        assert_eq!(shell.zoom.zoomed, zoom::Zoomed::FIT, "{os:?}");
        assert_eq!(
            shell.zoom.zoomed.view(),
            apertrust_engine::view::View::default()
        );
    }
    let kept = last(Some("b.ARW"));
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let mut reopening = reopen(Some(&kept), true, &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &kept.path));
    m.apply(listed(1, &["a.ARW", "b.ARW"], true));
    reopened(&mut reopening, &mut m, &mut sender(&mut sent));
    assert_eq!(sent.last(), Some(&Command::Open(kept.path.join("b.ARW"))));
    let views = sent.iter().filter(|c| matches!(c, Command::View(_)));
    assert_eq!(views.count(), 0, "{sent:?}");
}

/// A way in that fits the zoom clears what the zoom's live region said, so a zoom back to
/// that scale on the next photo is said again; one that keeps the zoom keeps it.
#[test]
fn a_way_in_clears_what_the_zoom_s_live_region_said() {
    for carried in CARRIED {
        let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
        let said = String::from("100%");
        (shell.zoom.zoomed, shell.zoom.said) = (carried, said.clone());
        fit_view(&mut shell.zoom.zoomed, &mut |_| 1);
        shell.fitted_from(carried);
        let kept = if carried == zoom::Zoomed::FIT {
            said
        } else {
            String::new()
        };
        assert_eq!(shell.zoom.said, kept, "{carried:?}");
    }
}

/// The folder `/photos/Burst`, `a.ARW` to `c.ARW`, every one selected as the session
/// tells it, `b.ARW` open as a click in the Browser opens it; and the photos' paths in
/// the Browser's order.
fn burst() -> (Mirror, Vec<Command>, Vec<PathBuf>) {
    let (mut m, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let burst = PathBuf::from("/photos/Burst");
    open_folder(burst.clone(), &mut m, &mut sender(&mut sent));
    m.apply(folder_opened(1, &burst));
    let names = ["a.ARW", "b.ARW", "c.ARW"];
    m.apply(listed(1, &names, true));
    let paths = names.map(|name| burst.join(name)).to_vec();
    open_listed(paths[1].clone(), &mut m, &mut sender(&mut sent));
    m.apply(Event::Selection(apertrust_engine::session::Selection {
        photos: paths.clone(),
        active: Some(paths[1].clone()),
        previous: false,
        through: sent.len() as u64,
    }));
    (m, sent, paths)
}

/// How another photo of the Browser's `paths` becomes active, with a name.
type Route = (
    &'static str,
    fn(&mut Mirror, &[PathBuf], &mut SendCommand<'_>),
);

/// Every way another photo of the collection becomes active, which keep the zoom:
/// Next Photo and Previous Photo, a click in the Browser, the photo open taken out of
/// the selection, which opens the nearest selected.
const ROUTES: [Route; 4] = [
    ("Next Photo", |m, _, send| selection::step(true, m, send)),
    ("Previous Photo", |m, _, send| {
        selection::step(false, m, send)
    }),
    ("a click in the Browser", |m, paths, send| {
        let click = BrowserAction::Open(2);
        selection::browse(click, paths, false, &mut None, m, send);
    }),
    ("the photo open taken out", |m, paths, send| {
        let ctrl_click = BrowserAction::ToggleSelected(1);
        selection::browse(ctrl_click, paths, false, &mut None, m, send);
    }),
];

/// Another photo of the collection opens at the zoom of the one before, its mode or
/// its scale and its centre in the photo's coordinates: the app keeps its zoom and the
/// session its view, told nothing (decision 99), so the next photo, of another size,
/// is placed at the same scale about the same point.
#[test]
fn the_next_photo_opens_at_the_same_zoom_and_relative_point() {
    let bounds = (2400, 1600);
    for (route, go) in ROUTES {
        let (mut m, mut sent, paths) = burst();
        let before = sent.len();
        go(&mut m, &paths, &mut sender(&mut sent));
        let new = &sent[before..];
        assert!(new.iter().any(|c| matches!(c, Command::Open(_))), "{route}");
        assert!(
            !new.iter().any(|c| matches!(c, Command::View(_))),
            "{route}"
        );
    }
    // 100% at (0.3, 0.7), and every other zoom, on photos of three sizes.
    let hundred = CARRIED[4];
    for extent in [[6000, 4000], [8256, 5504], [9504, 6336]] {
        let room = zoom::Room { extent, bounds };
        let placed = room.place(&hundred);
        assert_eq!(placed.shown, 1.0, "{extent:?}");
        assert_eq!(placed.centre, [0.3, 0.7], "{extent:?}");
        for carried in CARRIED {
            let placed = room.place(&carried);
            let label = carried.label_in(Some(&room));
            assert_eq!(label, carried.label(), "{extent:?}: {carried:?}");
            if let zoom::Scale::Factor(factor) = carried.scale {
                assert_eq!(placed.shown, f64::from(factor), "{extent:?}");
            }
        }
    }
}

/// A portrait after a landscape shows the landscape's view, its centre clamped on each
/// axis by the placement the session and the app share, so the view never passes the
/// portrait's edges; the retained centre takes that clamp as the session reports it
/// ([`the_zoom_s_centre_carries_the_session_s`]).
#[test]
fn a_portrait_after_a_landscape_clamps_the_centre() {
    let room = |extent| zoom::Room {
        extent,
        bounds: (2400, 1600),
    };
    let (landscape, portrait) = (room([6000, 4000]), room([4000, 6000]));
    // At 100% a portrait shows 0.6 of its width and 4/15 of its height, at 200% half
    // of each, at 50% all its width and 8/15 of its height; Fill fills its width.
    for (carried, clamped) in [
        (CARRIED[0], [0.5, 0.5]),
        (CARRIED[1], [0.5, 0.5]),
        (CARRIED[2], [0.5, 0.5]),
        (CARRIED[3], [0.5, 0.6]),
        (CARRIED[4], [0.3, 0.7]),
        (CARRIED[5], [0.85, 0.1]),
        (
            zoomed_to(zoom::Scale::Factor(1.0), [0.9, 0.05]),
            [0.7, 2.0 / 15.0],
        ),
        (
            zoomed_to(zoom::Scale::Factor(2.0), [0.0, 1.0]),
            [0.15, 14.0 / 15.0],
        ),
    ] {
        let placed = portrait.place(&carried);
        for axis in [0, 1] {
            let apart = (placed.centre[axis] - clamped[axis]).abs();
            assert!(apart < 1e-6, "{carried:?}: {:?}", placed.centre);
        }
        // The landscape it came from shows it as it was where it fits there.
        let back = landscape.place(&carried).centre;
        if carried.scale == zoom::Scale::Factor(2.0) && carried.centre != [0.0, 1.0] {
            assert_eq!(back, carried.centre, "{carried:?}");
        }
    }
}

/// A model of the session's view as `session/view.rs` keeps it (decision 99): the last
/// `View`, placed on the photo whose values it has, its centre clamped there and written
/// back while that photo is live, at a `View`, a `Resize` and the photo's values; an
/// opening photo's clamp provisional, so a failed open leaves the view as asked; a
/// turn of the live photo maps it with the session's function ([`zoom::reoriented`]),
/// as the turn is reported, where the session maps it as it applies the turn. Each
/// change of the view placed or its placement is told as `Event::View`, in `facts`
/// until the recorded session it answers for queues them ([`SessionView::answering`]).
struct SessionView {
    view: apertrust_engine::view::View,
    bounds: (u32, u32),
    extent: Option<[u32; 2]>,
    live: bool,
    oriented: zoom::Orientation,
    told: Option<(apertrust_engine::view::View, Option<Placement>)>,
    /// Whether that placement is an opening photo's, as `view::State::told_opening` is.
    told_opening: bool,
    facts: Vec<apertrust_engine::session::ViewState>,
}

impl SessionView {
    /// The live photo turned to `orientation`, `extent` pixels as it turns it, reported
    /// through the command `through`: the view mapped onto the same point of the scene,
    /// then placed. The model maps it as the report comes; the session maps it earlier,
    /// as it applies the turn, which no test here tells apart.
    fn turning(&mut self, orientation: zoom::Orientation, extent: [u32; 2], through: u64) {
        let centre = zoom::reoriented(self.view.centre, self.oriented, orientation);
        self.view.centre = centre;
        self.oriented = orientation;
        self.placing(Some(extent), true, through);
    }

    /// `command`, numbered `through`.
    fn take(&mut self, command: &Command, through: u64) {
        match command {
            Command::View(view) => self.view = view.normalized(),
            Command::Resize { width, height } => self.bounds = (*width, *height),
            // The photo before closes: nothing is placed until the next's values.
            Command::Open(_) | Command::Close => (self.extent, self.live) = (None, false),
            _ => return,
        }
        self.place(through);
    }

    /// The photo it places the view for, from its values on, `live` or not: none after a
    /// failed open; `through` the commands it has taken.
    fn placing(&mut self, extent: Option<[u32; 2]>, live: bool, through: u64) {
        self.extent = extent;
        self.live = live;
        self.place(through);
    }

    fn place(&mut self, through: u64) {
        use apertrust_engine::view::{View, place};
        let (view, placement) = match self.extent.filter(|_| self.bounds.0 > 0) {
            Some(extent) => {
                let centre = place(extent, self.bounds, &self.view).centre;
                let view = View {
                    centre,
                    ..self.view
                };
                (view, Some(place(extent, self.bounds, &view)))
            }
            None => (self.view, None),
        };
        if self.live {
            self.view = view;
            self.told_opening = false;
        }
        // An opening photo's placement told is withdrawn as it fails or is left.
        let left = placement.is_none() && self.told_opening;
        let same = self.told.is_some_and(|(told, told_placement)| {
            view == told && (placement.is_none() || placement == told_placement)
        });
        if !same || left {
            self.told = Some((view, placement));
            self.told_opening = placement.is_some() && !self.live;
            self.facts.push(apertrust_engine::session::ViewState {
                through,
                view,
                placement,
            });
        }
    }
}

impl SessionView {
    /// `model` as the responder of a recorded session: each command taken in order, the
    /// facts it tells queued as the session's events.
    fn answering(
        model: &Rc<RefCell<SessionView>>,
    ) -> impl FnMut(&Command, u64) -> Vec<Event> + 'static {
        let model = Rc::clone(model);
        move |command, number| {
            let mut model = model.borrow_mut();
            model.take(command, number);
            model.facts.drain(..).map(Event::View).collect()
        }
    }
}

/// The Viewer's zoom through a run of frames where the clock matters: a window's resize,
/// held for [`RESIZE_SETTLED`] before its size is sent. The app's frame reads the clock
/// itself, so this drives the parts that own it, [`ViewSync`] and [`Shell::follow_photo`],
/// with a clock of its own (decision 120: a rule that depends on time passing is tested on
/// its part), over the folder [`burst`] with `b.ARW` live, the commands it sends to a
/// recorded session answered by a [`SessionView`] in order, whose facts the mirror takes at
/// each frame's start. Every other run goes through the app's own frames ([`ZoomFrames`]).
struct ZoomRun {
    shell: Shell,
    mirror: Mirror,
    sync: ViewSync,
    model: Rc<RefCell<SessionView>>,
    session: Recorded,
    paths: Vec<PathBuf>,
    now: Instant,
    size: (u32, u32),
}

impl ZoomRun {
    /// `b.ARW`, 6000 × 4000, live at `zoom` in a room of 2400 × 1600.
    fn new(zoom: zoom::Zoomed) -> ZoomRun {
        let (mirror, sent, paths) = burst();
        let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
        shell.zoom.zoomed = zoom;
        let model = Rc::new(RefCell::new(SessionView {
            view: zoom.view(),
            bounds: (0, 0),
            extent: None,
            live: false,
            oriented: zoom::Orientation::default(),
            told: None,
            told_opening: false,
            facts: Vec::new(),
        }));
        // The folder's opening sent before the model answers.
        let session = Recorded::default();
        for command in sent {
            session.send(command);
        }
        session.answer(SessionView::answering(&model));
        let mut run = ZoomRun {
            shell,
            mirror,
            sync: ViewSync::default(),
            model,
            session,
            paths,
            now: Instant::now(),
            size: (2400, 1600),
        };
        run.values([6000, 4000], true);
        run
    }

    /// One frame at the photo area's `size`, the window `resized` in it, as
    /// `App::viewer` takes it: the session's facts, then the size and what the session
    /// reports at its start, the view at its end.
    fn frame(&mut self, size: (u32, u32), resized: bool) {
        for event in self.session.events() {
            self.mirror.apply(event);
        }
        self.now += Duration::from_millis(16);
        self.size = size;
        {
            let session = &self.session;
            let send = &mut |command| session.send(command);
            let (shell, mirror) = (&mut self.shell, &self.mirror);
            self.sync
                .start(shell, mirror, size, resized, self.now, send);
        }
        let room = self.room();
        let live = self.mirror.live();
        self.shell.zoom.room = room.filter(|_| live);
        let view = self.shell.zoom.zoomed.view();
        let extent = room.map(|room| room.extent);
        let session = &self.session;
        let send = &mut |command| session.send(command);
        self.sync.end(view, extent, live, self.now, send);
    }

    /// The room the open photo is drawn in, as `App::viewer` places it.
    fn room(&self) -> Option<zoom::Room> {
        let open = matches!(self.mirror.photo, PhotoState::Open(_));
        open.then_some(zoom::Room {
            extent: self.mirror.values.extent,
            bounds: self.size,
        })
    }

    /// Frames until a size held while the window resized is sent.
    fn settle(&mut self) {
        self.now += RESIZE_SETTLED;
        self.frame(self.size, false);
    }

    /// The photo opening reports its values, `extent` pixels, `live` or not.
    fn values(&mut self, extent: [u32; 2], live: bool) {
        self.report_values(extent, live);
        self.frame(self.size, false);
    }

    /// The session reports the opening photo's values, `extent` pixels, `live` or not,
    /// with no frame drawn.
    fn report_values(&mut self, extent: [u32; 2], live: bool) {
        let open = self.mirror.photo.open().expect("a photo opening");
        if !matches!(self.mirror.photo, PhotoState::Open(_)) {
            self.mirror
                .apply(Event::Opened(crate::testing::mirror::photo(open)));
        }
        let through = self.session.count();
        self.mirror.apply(Event::Values(Values {
            extent,
            live,
            ..photo_values(0.0, through)
        }));
        // The photo's own orientation, no turn.
        self.model.borrow_mut().oriented = self.mirror.orientation;
        self.model.borrow_mut().placing(Some(extent), live, through);
        self.queue_facts();
    }

    /// The facts the model told outside a command, queued as the session's.
    fn queue_facts(&self) {
        for fact in self.model.borrow_mut().facts.drain(..) {
            self.session.queue(Event::View(fact));
        }
    }

    /// The photo opening fails to.
    fn fail(&mut self) {
        self.report_failure();
        self.frame(self.size, false);
    }

    /// The session reports the opening photo's failure, with no frame drawn.
    fn report_failure(&mut self) {
        let open = self.mirror.photo.open().expect("a photo opening");
        self.mirror.apply(Event::Failed(SessionError::Open {
            open,
            error: Box::new(SessionError::NotAMosaic),
        }));
        let through = self.session.count();
        self.model.borrow_mut().placing(None, false, through);
        self.queue_facts();
    }

    /// The person moves the photo `dx` physical pixels across in the room drawn.
    fn pan(&mut self, dx: f32) {
        let room = self.shell.zoom.room.expect("the photo live");
        let delta = egui::vec2(dx, 0.0);
        self.shell.zoom.zoomed = self.shell.zoom.zoomed.panned(delta, &room);
        self.frame(self.size, false);
    }

    /// Next Photo or Previous Photo, then the photo it opens up to its values.
    fn step(&mut self, next: bool, extent: [u32; 2]) {
        {
            let session = &self.session;
            let send = &mut |command| session.send(command);
            selection::step(next, &mut self.mirror, send);
        }
        self.frame(self.size, false);
        self.values(extent, false);
    }

    /// A click on the Browser's photo `index` ([`burst`]'s), with no frame drawn.
    fn click(&mut self, index: usize) {
        let path = self.paths[index].clone();
        let session = &self.session;
        let send = &mut |command| session.send(command);
        open_listed(path, &mut self.mirror, send);
    }

    /// The retained centre's and the session's, across.
    fn across(&self) -> (f32, f32) {
        (
            self.shell.zoom.zoomed.centre[0],
            self.model.borrow().view.centre[0],
        )
    }
}

/// The photo area of [`ZoomFrames`]' window, in physical pixels: a 6000-pixel landscape at
/// 100% shows 0.2 to 0.8 of its width in it.
const ROOM: (u32, u32) = (2400, 1600);

/// The photos [`ZoomFrames`] lists, in the folder `/photos/Burst`.
const BURST: [&str; 3] = ["a.ARW", "b.ARW", "c.ARW"];

/// The bench with a live photo whose photo area is [`ROOM`]: the window as large as that
/// room and what the panels take of it, which a first window's room says, found once.
fn zoom_bench() -> Harness<'static, Bench> {
    static WINDOW: std::sync::OnceLock<egui::Vec2> = std::sync::OnceLock::new();
    let room = |size| {
        let harness = bench_in(OperatingSystem::Nix, &Settings::default(), size, 1.0);
        let bounds = (harness.state().shell.zoom.room)
            .expect("the photo live")
            .bounds;
        (harness, bounds)
    };
    let size = *WINDOW.get_or_init(|| {
        let mut size = egui::vec2(1200.0, 600.0);
        for _ in 0..4 {
            let (_, bounds) = room(size);
            if bounds == ROOM {
                return size;
            }
            size += egui::vec2(
                ROOM.0 as f32 - bounds.0 as f32,
                ROOM.1 as f32 - bounds.1 as f32,
            );
        }
        panic!("no window shows the photo in {ROOM:?}");
    });
    let (harness, bounds) = room(size);
    assert_eq!(bounds, ROOM, "the window of the first bench");
    harness
}

/// The Viewer's zoom through the app's own frames (decision 120), over the folder
/// `/photos/Burst`, [`BURST`], with `b.ARW` open as a click in the Browser opens it, in a
/// bench whose photo area is [`ROOM`]. Each command the app sends is answered by a
/// [`SessionView`] in order; its facts, and the values and failures of the photo
/// opening, are queued for the next frame to drain. The person's pan is set on the zoom
/// between frames, as the Viewer's drag leaves it, and every other move is the app's:
/// Next Photo and Previous Photo by their keys, a click on a photo in the Browser.
struct ZoomFrames {
    harness: Harness<'static, Bench>,
    model: Rc<RefCell<SessionView>>,
    /// The number of the open whose `Opened` was queued last.
    told: Option<u64>,
    /// The photo opening's image, as `Opened` told it.
    image: apertrust_plugin::ImageContext,
}

impl ZoomFrames {
    /// `b.ARW`, 6000 × 4000, live at `zoom`.
    fn new(zoom: zoom::Zoomed) -> ZoomFrames {
        let mut harness = zoom_bench();
        let model = Rc::new(RefCell::new(SessionView {
            view: zoom.view(),
            bounds: ROOM,
            extent: None,
            live: false,
            oriented: zoom::Orientation::default(),
            told: None,
            told_opening: false,
            facts: Vec::new(),
        }));
        harness
            .state()
            .record
            .answer(SessionView::answering(&model));
        // The folder opened fits the zoom, which the person then sets.
        harness.state_mut().open_folder_at("/photos/Burst", &BURST);
        harness.run();
        harness.state_mut().shell.zoom.zoomed = zoom;
        let image = apertrust_plugin::ImageContext::full(0, 0);
        let mut run = ZoomFrames {
            harness,
            model,
            told: None,
            image,
        };
        run.click(1);
        let paths: Vec<PathBuf> = BURST
            .map(|name| Path::new("/photos/Burst").join(name))
            .to_vec();
        let through = run.harness.state().record.count();
        run.harness
            .state()
            .queue(Event::Selection(apertrust_engine::session::Selection {
                photos: paths.clone(),
                active: Some(paths[1].clone()),
                previous: false,
                through,
            }));
        run.values([6000, 4000], true);
        run
    }

    /// One frame.
    fn frame(&mut self) {
        self.harness.step();
    }

    /// The zoom the app keeps.
    fn zoomed(&self) -> zoom::Zoomed {
        self.harness.state().shell.zoom.zoomed
    }

    /// The room the photo opening or open is placed in, from its values.
    fn room(&self) -> zoom::Room {
        let extent = self.harness.state().mirror.values.extent;
        zoom::Room {
            extent,
            bounds: ROOM,
        }
    }

    /// The photo opening reports its values, `extent` pixels, `live` or not.
    fn values(&mut self, extent: [u32; 2], live: bool) {
        self.report_values(extent, live);
        self.frame();
    }

    /// The session reports the opening photo's values, `extent` pixels, `live` or not,
    /// with no frame drawn.
    fn report_values(&mut self, extent: [u32; 2], live: bool) {
        let bench = self.harness.state();
        let open = bench.mirror.photo.open().expect("a photo opening");
        if self.told != Some(open) {
            let path = bench.mirror.photo.asked().expect("a photo asked for");
            let photo = Photo {
                path: path.to_owned(),
                ..crate::testing::mirror::photo(open)
            };
            self.image = (*photo.image).clone();
            bench.queue(Event::Opened(photo));
            self.told = Some(open);
        }
        let through = bench.record.count();
        let mut values = Values {
            extent,
            live,
            ..photo_values(0.0, through)
        };
        // The tools' buttons run on a live photo, as the session reports them.
        for action in values.tools.iter_mut().flat_map(|tool| &mut tool.actions) {
            action.available = live;
        }
        // The photo's own orientation, no turn.
        self.model.borrow_mut().oriented = zoom::shown(&values, &self.image);
        bench.queue(Event::Values(values));
        self.model.borrow_mut().placing(Some(extent), live, through);
        self.queue_facts();
    }

    /// The facts the model told outside a command, queued as the session's.
    fn queue_facts(&self) {
        for fact in self.model.borrow_mut().facts.drain(..) {
            self.harness.state().queue(Event::View(fact));
        }
    }

    /// The photo opening fails to.
    fn fail(&mut self) {
        self.report_failure();
        self.frame();
    }

    /// The session reports the opening photo's failure, with no frame drawn.
    fn report_failure(&mut self) {
        let bench = self.harness.state();
        let open = bench.mirror.photo.open().expect("a photo opening");
        bench.queue(Event::Failed(SessionError::Open {
            open,
            error: Box::new(SessionError::NotAMosaic),
        }));
        let through = bench.record.count();
        self.model.borrow_mut().placing(None, false, through);
        self.queue_facts();
    }

    /// The person moves the photo `dx` physical pixels across, with no frame drawn.
    fn shift(&mut self, dx: f32) {
        let shell = &mut self.harness.state_mut().shell;
        let room = shell.zoom.room.expect("the photo live");
        shell.zoom.zoomed = shell.zoom.zoomed.panned(egui::vec2(dx, 0.0), &room);
    }

    /// [`Self::shift`], then a frame.
    fn pan(&mut self, dx: f32) {
        self.shift(dx);
        self.frame();
    }

    /// Next Photo or Previous Photo by its key, then the photo it opens up to its values.
    fn step(&mut self, next: bool, extent: [u32; 2]) {
        let key = if next {
            Key::ArrowRight
        } else {
            Key::ArrowLeft
        };
        press_in_frame(&mut self.harness, Modifiers::NONE, key);
        self.frame();
        self.values(extent, false);
    }

    /// Where the Browser draws photo `index` of [`BURST`].
    fn cell(&self, index: usize) -> egui::Pos2 {
        let cell = self
            .harness
            .get_by_role_and_label(Role::ListItem, BURST[index]);
        cell.rect().center()
    }

    /// The pointer over photo `index`, so a click on it can be one frame.
    fn hover(&mut self, index: usize) {
        let at = self.cell(index);
        self.harness.hover_at(at);
        self.harness.run();
    }

    /// A click on photo `index` in the Browser, in one frame, the pointer over it already
    /// ([`Self::hover`]): what the session reported, and the zoom as it is, are the frame's.
    fn click_in_frame(&mut self, index: usize) {
        let at = self.cell(index);
        frame(&mut self.harness, [pointer(at, true), pointer(at, false)]);
    }

    /// A click on photo `index` in the Browser, in frames of its own.
    fn click(&mut self, index: usize) {
        self.hover(index);
        self.click_in_frame(index);
    }

    /// The session reports Orientation at the option `choice` for the live photo, which
    /// its turn gives a new extent where it swaps the axes, with no frame drawn.
    fn report_turn(&mut self, choice: u32) {
        let through = self.harness.state().record.count();
        let values = oriented(choice, false, through, &self.image);
        let extent = values.extent;
        let orientation = zoom::shown(&values, &self.image);
        self.harness.state().queue(Event::Values(values));
        self.model
            .borrow_mut()
            .turning(orientation, extent, through);
        self.queue_facts();
    }

    /// [`Self::report_turn`], then a frame.
    fn report(&mut self, choice: u32) {
        self.report_turn(choice);
        self.frame();
    }

    /// The retained centre's and the session's, across.
    fn across(&self) -> (f32, f32) {
        (self.zoomed().centre[0], self.model.borrow().view.centre[0])
    }
}

/// The zoom's retained centre changes with the person's pans, and takes the session's
/// as it carries it to the next photo, so both sides carry the same: an opening photo's
/// values and a failed open move it to the session's. Each run goes through the app's own
/// frames ([`ZoomFrames`]), starts at 100% on a 6000-pixel landscape in a 2400-pixel room,
/// which shows 0.2 to 0.8 across as its centre, and most move the photo 600 pixels, a
/// tenth of it, on the way; each ends with the retained centre and the session's.
#[test]
fn the_zoom_s_centre_carries_the_session_s() {
    type Steps = fn(&mut ZoomFrames);
    let cases: [(&str, f32, Steps, (f32, f32)); 8] = [
        // A photo 4000 wide shows 0.3 to 0.7: its values place the view at 0.7, live
        // it is the session's.
        (
            "a pan, then Next Photo, live",
            0.7,
            |run| {
                run.pan(-600.0);
                run.step(true, [4000, 4000]);
                let drawn = run.room().place(&run.zoomed());
                assert!((drawn.centre[0] - 0.7).abs() < 1e-6, "{drawn:?}");
                run.values([4000, 4000], true);
            },
            (0.7, 0.7),
        ),
        (
            "Previous Photo, live",
            0.8,
            |run| {
                run.step(false, [4000, 4000]);
                run.values([4000, 4000], true);
            },
            (0.7, 0.7),
        ),
        // Its values come, then it fails: 0.8 stays, on both sides.
        (
            "a pan, then Next Photo, failed",
            0.7,
            |run| {
                run.pan(-600.0);
                run.step(true, [4000, 4000]);
                run.fail();
            },
            (0.8, 0.8),
        ),
        (
            "a failed open, then a landscape",
            0.8,
            |run| {
                run.step(true, [4000, 4000]);
                run.fail();
                run.step(false, [6000, 4000]);
                run.values([6000, 4000], true);
            },
            (0.8, 0.8),
        ),
        // A photo 4000 wide shows 0.3 to 0.7, so 0.5 stays 0.5 on it; its placement is
        // told as it opens, and withdrawn as it fails, the centre unchanged.
        (
            "a failed open, the centre unchanged",
            0.5,
            |run| {
                run.step(true, [4000, 4000]);
                let told = run.harness.state().mirror.view.expect("a view fact");
                assert!(told.placement.is_some_and(|p| p.size == [4000, 4000]));
                run.fail();
                let told = run.harness.state().mirror.view.expect("a view fact");
                assert_eq!((told.view.centre[0], told.placement), (0.5, None));
            },
            (0.5, 0.5),
        ),
        // After a failed open, a click opens a photo 4000 wide whose values and failure
        // come before the app draws again: the next landscape renders at 0.8, never the
        // 4000-wide photo's 0.7.
        (
            "a failed open, then values and a failure in one frame",
            0.8,
            |run| {
                run.step(true, [4000, 4000]);
                run.fail();
                run.click(0);
                run.frame();
                run.report_values([4000, 4000], false);
                run.report_failure();
                run.frame();
                run.click(1);
                run.frame();
                run.values([6000, 4000], false);
                assert_eq!(run.across(), (0.8, 0.8));
                run.values([6000, 4000], true);
            },
            (0.8, 0.8),
        ),
        // A pan to 0.4 the session has told, then another, Alt+→'s, and a click in the
        // Browser in one frame, before the Viewer draws: the session's 0.4 is not taken
        // over the person's 0.3, which goes to the session though no photo is live, so
        // the next photo's picture and its first live frame are at 0.3 on both sides.
        (
            "a pan and a click in one frame",
            0.5,
            |run| {
                run.pan(600.0);
                run.hover(2);
                run.shift(600.0);
                run.click_in_frame(2);
                run.frame();
                run.values([6000, 4000], false);
                let (kept, session) = run.across();
                assert!((kept - 0.3).abs() < 1e-6 && (session - 0.3).abs() < 1e-6);
                run.values([6000, 4000], true);
            },
            (0.3, 0.3),
        ),
        // File › Open…: Fit.
        (
            "a pan, then File › Open…",
            0.3,
            |run| {
                run.pan(600.0);
                press_action(&mut run.harness, ActionId::OPEN);
                let raw = vec![PathBuf::from("/trips/x.ARW")];
                run.harness.state().stand.person().answer = Some(Some(raw));
                run.frame();
                run.values([4000, 6000], true);
            },
            (0.5, 0.5),
        ),
    ];
    for (case, from, steps, (to_kept, to_session)) in cases {
        let mut run = ZoomFrames::new(zoomed_to(zoom::Scale::Factor(1.0), [from, 0.5]));
        steps(&mut run);
        let (kept, session) = run.across();
        assert!((kept - to_kept).abs() < 1e-6, "{case}: kept {kept}");
        assert!(
            (session - to_session).abs() < 1e-6,
            "{case}: the session's {session}"
        );
    }
}

/// A size held while the window resizes and a size sent only change what is drawn, the
/// session clamping the view it renders, while the zoom's retained centre stays the
/// person's and takes the session's as it carries it to the next photo, so both sides
/// carry the same. The size is sent once the window has settled, which the clock decides,
/// so these runs drive the parts that own it ([`ZoomRun`]). Each starts at 100% on a
/// 6000-pixel landscape in a 2400-pixel room, as the table before
/// ([`the_zoom_s_centre_carries_the_session_s`]).
#[test]
fn a_size_held_or_sent_leaves_the_zoom_s_centre_with_the_session_s() {
    type Steps = fn(&mut ZoomRun);
    let cases: [(&str, f32, Steps, (f32, f32)); 8] = [
        // A size held and back before it was sent: x 0.2 stays 0.2, though 3000 shows
        // it at 0.25 meanwhile.
        (
            "a size held, then back",
            0.2,
            |run| {
                run.frame((3000, 1600), true);
                let held = run
                    .shell
                    .zoom
                    .room
                    .expect("live")
                    .place(&run.shell.zoom.zoomed);
                assert!((held.centre[0] - 0.25).abs() < 1e-6, "{held:?}");
                run.frame((2400, 1600), true);
                run.settle();
            },
            (0.2, 0.2),
        ),
        (
            "a pan, then a size held and back",
            0.3,
            |run| {
                run.pan(600.0);
                run.frame((3000, 1600), true);
                run.frame((2400, 1600), true);
                run.settle();
            },
            (0.2, 0.2),
        ),
        // A size sent: 3600 shows 0.3 to 0.7, which the session renders and the app
        // draws, the person's 0.2 kept for a room that shows it.
        (
            "a pan, then a size sent",
            0.3,
            |run| {
                run.pan(600.0);
                run.frame((3600, 1600), true);
                run.settle();
                let drawn = run
                    .shell
                    .zoom
                    .room
                    .expect("live")
                    .place(&run.shell.zoom.zoomed);
                assert!((drawn.centre[0] - 0.3).abs() < 1e-6, "{drawn:?}");
            },
            (0.2, 0.3),
        ),
        // A photo 4000 wide opens, its values placing 0.8 at 0.7, then a size of 2000 is
        // sent while it opens, which shows it 0.25 to 0.75, and it fails: the view asked
        // stays 0.8 on both sides, never the opening photo's clamp, and the landscape,
        // which shows 0.167 to 0.833 in 2000, renders at 0.8.
        (
            "a size sent while a photo opens, which fails",
            0.8,
            |run| {
                run.step(true, [4000, 4000]);
                let before = run.session.sent().len();
                run.frame((2000, 1600), true);
                run.settle();
                // The size alone, no view again while the photo opens.
                let sent = &run.session.sent()[before..];
                assert!(
                    !sent.iter().any(|c| matches!(c, Command::View(_))),
                    "{sent:?}"
                );
                run.fail();
                assert_eq!(run.across(), (0.8, 0.8));
                run.step(false, [6000, 4000]);
                assert_eq!(run.across(), (0.8, 0.8));
                run.values([6000, 4000], true);
            },
            (0.8, 0.8),
        ),
        // Held at 1500 in the session's 3000, as below, then 600 pixels back: 0.225,
        // which the session clamps to the 0.25 it shows, so it tells nothing. A photo of
        // the same extent tells nothing either: its picture and its first live frame at
        // the 0.25 the last report already places 0.225 at.
        (
            "a pan the session clamps to the view it shows, then Previous Photo",
            0.5,
            |run| {
                run.frame((3000, 1600), true);
                run.settle();
                run.frame((1500, 1600), true);
                run.pan(6000.0);
                run.pan(-600.0);
                assert_eq!(run.across(), (0.225, 0.25));
                run.frame((3000, 1600), true);
                run.step(false, [6000, 4000]);
                assert_eq!(run.across(), (0.25, 0.25));
                run.values([6000, 4000], true);
            },
            (0.25, 0.25),
        ),
        // The session's room is 3000, which shows 0.25 to 0.75; held at 1500, the pan to
        // the left edge draws 0.125, which the session clamps to 0.25. Back at 3000
        // before it settles, no size goes. A photo 12000 wide shows 0.125 to 0.875: its
        // picture, and its first live frame, at the session's 0.25.
        (
            "a pan while a size is held, then Next Photo",
            0.5,
            |run| {
                run.frame((3000, 1600), true);
                run.settle();
                run.frame((1500, 1600), true);
                run.pan(6000.0);
                assert_eq!(run.across(), (0.125, 0.25));
                run.frame((3000, 1600), true);
                run.step(true, [12000, 8000]);
                assert_eq!(run.across(), (0.25, 0.25));
                run.values([12000, 8000], true);
            },
            (0.25, 0.25),
        ),
        // A pan to 0.4 the session has told, then another, and a click in the Browser in one
        // frame, before the Viewer draws, with no action between that sends the view
        // ([`ViewSync::flush`]): the session's 0.4 is not taken over the person's 0.3,
        // which goes to the session at the frame's end though no photo is live, so the next
        // photo's picture and its first live frame are at 0.3 on both sides.
        (
            "a pan in the frame a click leaves the photo",
            0.5,
            |run| {
                run.pan(600.0);
                run.frame(run.size, false);
                let room = run.shell.zoom.room.expect("live");
                run.shell.zoom.zoomed = run.shell.zoom.zoomed.panned(egui::vec2(600.0, 0.0), &room);
                run.click(2);
                run.frame(run.size, false);
                run.values([6000, 4000], false);
                let (kept, session) = run.across();
                assert!((kept - 0.3).abs() < 1e-6 && (session - 0.3).abs() < 1e-6);
                run.values([6000, 4000], true);
            },
            (0.3, 0.3),
        ),
        // A click, then a size sent before the next photo's values: 3600 would show the
        // landscape left at 0.3 to 0.7, but it is no longer placed; the photo 12000 wide
        // shows 0.15 to 0.85, so 0.2 stays on both sides.
        (
            "a click, then a size sent before the next photo's values",
            0.2,
            |run| {
                run.click(2);
                run.frame(run.size, false);
                run.frame((3600, 1600), true);
                run.settle();
                run.values([12000, 8000], false);
                assert_eq!(run.across(), (0.2, 0.2));
                run.values([12000, 8000], true);
            },
            (0.2, 0.2),
        ),
    ];
    for (case, from, steps, (to_kept, to_session)) in cases {
        let mut run = ZoomRun::new(zoomed_to(zoom::Scale::Factor(1.0), [from, 0.5]));
        steps(&mut run);
        let (kept, session) = run.across();
        assert!((kept - to_kept).abs() < 1e-6, "{case}: kept {kept}");
        assert!(
            (session - to_session).abs() < 1e-6,
            "{case}: the session's {session}"
        );
    }
}

/// A photo whose open fails leaves the zoom as it was for the next: the mirror asks
/// for no zoom back to Fit, and the next photo opens with no view sent.
#[test]
fn a_failed_open_keeps_the_zoom_for_the_next_photo() {
    let (mut m, mut sent, paths) = burst();
    selection::step(true, &mut m, &mut sender(&mut sent));
    let open = m.photo.open().expect("c opening");
    let reactions = m.apply(Event::Failed(SessionError::Open {
        open,
        error: Box::new(SessionError::NotAMosaic),
    }));
    let unzoomed = |r: &Reaction| matches!(r, Reaction::Unzoomed { .. });
    assert!(!reactions.iter().any(unzoomed), "{reactions:?}");
    assert!(matches!(m.photo, PhotoState::Failed { .. }));
    selection::step(false, &mut m, &mut sender(&mut sent));
    assert_eq!(m.photo.asked(), Some(paths[1].as_path()));
    let views = sent.iter().filter(|c| matches!(c, Command::View(_)));
    assert_eq!(views.count(), 0, "{sent:?}");
}

/// A live photo whose camera records the EXIF orientation 6, darktable's flip bits 6,
/// a quarter turn anticlockwise, open by command 2, for the shell to follow its turns.
fn turning() -> (Shell, Mirror) {
    let mut mirror = crate::testing::mirror::mirror();
    mirror.opening(PathBuf::from("/photos/a.ARW"), 2, Instant::now());
    let mut image = apertrust_tools::testing::image();
    if let Some(camera) = &mut image.camera {
        camera.orientation = 6;
    }
    mirror.apply(Event::Opened(Photo {
        image: Box::new(image),
        ..crate::testing::mirror::photo(2)
    }));
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    (shell, mirror)
}

/// At 200%, each of darktable's four buttons, from each of the eight orientations,
/// keeps the centre on the scene's point it showed, once the session reports the turn,
/// not while the change is pending; an undo brings it back, and `Hide`,
/// showing the photo's own orientation, moves it as a turn does. The scale stays.
#[test]
fn a_quarter_turn_at_200_keeps_the_centre_s_scene_point() {
    use apertrust_tools::processing::orientation::{
        ACTIONS, ORIENTATION, TRANSFORM, shown_bits, turn,
    };
    // The point of the unturned photo the centre shows in the orientation of `bits`.
    let scene = |centre, bits| {
        let none = zoom::Orientation::default();
        zoom::reoriented(centre, zoom::Orientation::from_bits(bits), none)
    };
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-5;
    for start in 0..8u8 {
        for action in ACTIONS {
            for centre in [[0.3, 0.7], [0.2, 0.25], [0.8, 0.6]] {
                let case = format!("{start} then {action} at {centre:?}");
                let (mut shell, mut mirror) = turning();
                let at = zoomed_to(zoom::Scale::Factor(2.0), centre);
                shell.zoom.zoomed = at;
                turned(&mut shell, &mut mirror, u32::from(start) + 1, false, 3);
                assert_eq!(shell.zoom.zoomed, at, "{case}");
                let to = turn(action, start).expect("a button");
                let choice = ControlValue::Choice(u32::from(to) + 1);
                let (tool, control) = (ORIENTATION, TRANSFORM);
                let pending = Pending::Control {
                    tool,
                    control,
                    value: choice,
                };
                mirror.pend(4, pending);
                shell.follow_photo(
                    &mirror,
                    (0, apertrust_engine::view::View::default()),
                    (2400, 1600),
                );
                assert_eq!(shell.zoom.zoomed, at, "{case}: pending");
                turned(&mut shell, &mut mirror, u32::from(to) + 1, false, 4);
                assert_eq!(shell.zoom.zoomed.scale, at.scale, "{case}");
                let now = shell.zoom.zoomed.centre;
                assert!(
                    near(scene(now, to), scene(centre, start)),
                    "{case}: {now:?}"
                );
                // Undone: back where it was.
                turned(&mut shell, &mut mirror, u32::from(start) + 1, false, 5);
                assert!(near(shell.zoom.zoomed.centre, centre), "{case}: undone");
                // Hidden by `Hide`: the photo's own orientation, auto's.
                turned(&mut shell, &mut mirror, u32::from(start) + 1, true, 6);
                let own = shown_bits(0, &mirror.photo.image());
                let now = shell.zoom.zoomed.centre;
                assert!(
                    near(scene(now, own), scene(centre, start)),
                    "{case}: hidden"
                );
            }
        }
    }
}

/// The retained centre turns with what the session reports, on both sides: one turn,
/// two turns in flight with a pan between their reports, and a turn the turned room
/// clamps, then Next Photo, which carries the session's clamp, as each step of the table
/// before ([`the_zoom_s_centre_carries_the_session_s`]); a flip, then Next Photo; a flip
/// reported in the frame a click opens another photo, which carries the centre the
/// session mapped through it; and a pan and a flip in one frame, which the session maps in
/// the order they were sent. Each run goes through the app's own frames ([`ZoomFrames`]).
#[test]
fn the_zoom_s_centre_turns_with_what_the_session_reports() {
    use apertrust_tools::processing::orientation::turn;
    let cw = turn("rotate_90_clockwise", 0).expect("a button");
    let half = turn("rotate_90_clockwise", cw).expect("a button");
    type Steps = fn(&mut ZoomFrames, u8, u8);
    let cases: [(&str, [f32; 2], Steps, [f32; 2]); 6] = [
        // Panned to (0.2, 0.5), turned clockwise: (1 − 0.5, 0.2).
        (
            "a pan, then a turn",
            [0.3, 0.5],
            |run, cw, _| {
                run.pan(600.0);
                run.report(u32::from(cw) + 1);
            },
            [0.5, 0.2],
        ),
        // 0.8 turned to (0.5, 0.8), panned in the portrait to (0.35, 0.8), turned on to
        // (0.2, 0.35): the scene's point the pan reached.
        (
            "two turns, a pan between their reports",
            [0.8, 0.5],
            |run, cw, half| {
                run.report(u32::from(cw) + 1);
                run.pan(600.0);
                run.report(u32::from(half) + 1);
            },
            [0.2, 0.35],
        ),
        // (0.5, 0.2) turned clockwise is (0.8, 0.5), which the portrait shows at 0.7 across:
        // the session clamps it to 0.7, and the next photo, a landscape that could show
        // 0.8, takes 0.7 on both sides.
        (
            "a turn, then Next Photo",
            [0.5, 0.2],
            |run, cw, _| {
                run.report(u32::from(cw) + 1);
                run.step(true, [6000, 4000]);
                run.values([6000, 4000], true);
            },
            [0.7, 0.5],
        ),
        // A flip maps 0.25 across to 0.75 on both sides; the next photo carries it.
        (
            "a flip, then Next Photo",
            [0.25, 0.5],
            |run, _, _| {
                let flip = turn("flip_horizontally", 0).expect("a button");
                run.report(u32::from(flip) + 1);
                run.step(true, [6000, 4000]);
                run.values([6000, 4000], true);
            },
            [0.75, 0.5],
        ),
        // A flip reported in the frame a click in the Browser opens c.ARW: the photo is
        // left before the app maps 0.25 to 0.75 or sends it, but the session mapped its
        // view as it applied the flip, so both sides carry 0.75.
        (
            "a flip reported and a click in one frame",
            [0.25, 0.5],
            |run, _, _| {
                let flip = turn("flip_horizontally", 0).expect("a button");
                run.hover(2);
                run.report_turn(u32::from(flip) + 1);
                run.click_in_frame(2);
                run.frame();
                run.values([6000, 4000], false);
                run.values([6000, 4000], true);
            },
            [0.75, 0.5],
        ),
        // Alt+→ pans from 0.25 a fifth of the 0.4 shown, to 0.33, and the flip's key follows
        // in the same frame: the pan goes before the flip, so the session maps it, and the
        // next photo, asked for as the session's report comes, carries 0.67 on both sides.
        (
            "a pan and a flip in one frame, then Next Photo",
            [0.25, 0.5],
            |run, _, _| {
                let flip = turn("flip_horizontally", 0).expect("a button");
                let action = registry().named("tool-orientation-flip_horizontally");
                let flipping = keyed(&mut run.harness, action.expect("a tool action").id);
                let keys = [
                    (Modifiers::ALT, Key::ArrowRight),
                    (flipping.modifiers, flipping.key),
                ];
                press_keys_in_frame(&mut run.harness, &keys);
                run.report_turn(u32::from(flip) + 1);
                press_in_frame(&mut run.harness, Modifiers::NONE, Key::ArrowRight);
                run.values([6000, 4000], false);
                run.values([6000, 4000], true);
            },
            [0.67, 0.5],
        ),
    ];
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-5;
    for (case, from, steps, to) in cases {
        let mut run = ZoomFrames::new(zoomed_to(zoom::Scale::Factor(1.0), from));
        steps(&mut run, cw, half);
        let (kept, session) = (run.zoomed().centre, run.model.borrow().view.centre);
        assert!(near(kept, to), "{case}: kept {kept:?}");
        assert!(near(session, to), "{case}: the session's {session:?}");
    }
}

/// Two quarter turns in flight at 100%, the first reported while the second is pending:
/// each report maps the centre through its own turn, the pending one moving nothing, and
/// a pan in the portrait between them is the person's, in the frame shown. The
/// landscape's 0.8 across, which its own room allows, ends half round at 0.2, never
/// kept inside the portrait between; panned 600 pixels in the portrait, at (0.2, 0.35),
/// the scene's point (0.8, 0.65) the pan reached.
#[test]
fn two_turns_in_flight_keep_the_centre_s_scene_point() {
    use apertrust_tools::processing::orientation::{ORIENTATION, TRANSFORM, turn};
    for (pan, ends) in [(0.0, [0.2, 0.5]), (600.0, [0.2, 0.35])] {
        let (mut shell, mut mirror) = turning();
        let at = zoomed_to(zoom::Scale::Factor(1.0), [0.8, 0.5]);
        shell.zoom.zoomed = at;
        turned(&mut shell, &mut mirror, 1, false, 3);
        let first = turn("rotate_90_clockwise", 0).expect("a button");
        let second = turn("rotate_90_clockwise", first).expect("a button");
        for (number, bits) in [(4, first), (5, second)] {
            let value = ControlValue::Choice(u32::from(bits) + 1);
            let (tool, control) = (ORIENTATION, TRANSFORM);
            mirror.pend(
                number,
                Pending::Control {
                    tool,
                    control,
                    value,
                },
            );
            shell.follow_photo(
                &mirror,
                (0, apertrust_engine::view::View::default()),
                (2400, 1600),
            );
            assert_eq!(shell.zoom.zoomed, at, "pending");
        }
        turned(&mut shell, &mut mirror, u32::from(first) + 1, false, 4);
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-5;
        assert!(
            near(shell.zoom.zoomed.centre, [0.5, 0.8]),
            "{:?}",
            shell.zoom.zoomed
        );
        // As `pan_photo` moves it, in the portrait drawn.
        let portrait = shell.zoom.room.expect("live");
        shell.zoom.zoomed = shell.zoom.zoomed.panned(egui::vec2(pan, 0.0), &portrait);
        turned(&mut shell, &mut mirror, u32::from(second) + 1, false, 5);
        assert!(
            near(shell.zoom.zoomed.centre, ends),
            "{pan}: {:?}",
            shell.zoom.zoomed
        );
    }
}
