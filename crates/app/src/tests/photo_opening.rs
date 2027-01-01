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

//! A photo opening: its values disabled and its picture until it is live.

use apertrust_ui::testing::harness;

use super::*;
use crate::testing::actions::registry;

/// A photo opening shows its values read-only until it is live (decision 77): every
/// control disabled, its tooltip saying why, Scopes with no graph; live, enabled in
/// the next frame.
#[test]
fn a_photo_opening_shows_its_values_disabled_until_it_is_live() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-opening");
    let mut harness = editing(&folder);
    let mirror = &mut harness.state_mut().mirror;
    mirror.opening(PathBuf::from("IMG_2041.ARW"), 2, Instant::now());
    mirror.apply(Event::Opened(Photo {
        path: PathBuf::from("IMG_2041.ARW"),
        ..photo(2)
    }));
    mirror.apply(Event::Values(Values {
        live: false,
        ..photo_values(1.5, 3)
    }));
    harness.run();
    assert_eq!(exposure_slider(&harness), (String::from("+1.500 EV"), true));
    assert_eq!(graph_says_in(&harness, "Histogram"), "Nothing measured yet");
    // Its tooltip says why.
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .hover();
    // A second's frames, past egui's tooltip delay.
    for _ in 0..60 {
        harness.step();
    }
    let tip = "Opening IMG_2041…";
    assert!(harness.query_by_role_and_label(Role::Label, tip).is_some());
    // Screen readers hear it on each row of controls.
    let described = harness
        .query_all_by_role(Role::Group)
        .filter(|row| row.accesskit_node().description().as_deref() == Some(tip))
        .count();
    assert!(described > 1, "{described}");
    // Live: enabled, and nothing said of opening.
    harness
        .state_mut()
        .mirror
        .apply(Event::Values(photo_values(1.5, 3)));
    harness.run();
    assert_eq!(
        exposure_slider(&harness),
        (String::from("+1.500 EV"), false)
    );
    let described = harness
        .query_all_by_role(Role::Group)
        .filter(|row| row.accesskit_node().description().as_deref() == Some(tip))
        .count();
    assert_eq!(described, 0);
}

/// A photo opening as the app draws it, for the snapshots: the viewer bar, Rendering…
/// on it from `rendering`, the picture fitted in the photo's slot, and the Tools
/// panel's Adjust tab with the photo's values read-only.
struct Opening {
    shell: Shell,
    mirror: Mirror,
    rendering: Instant,
    picture: viewer::KeptPicture,
}

fn opening_scene(folder: &crate::testing::settings::Folder) -> Harness<'static, Opening> {
    use crate::testing::mirror::photo;
    let (_, settings) = Keeper::open(folder.storage());
    let mut mirror = crate::testing::mirror::mirror();
    let asked = Instant::now();
    mirror.opening(PathBuf::from("IMG_2041.ARW"), 2, asked);
    // The camera's picture: a gradient, sky over ground.
    let (width, height) = (300, 200);
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|i| {
            let (x, y) = (i % width, i / width);
            let sky = y < height * 3 / 5;
            let shade = (x * 120 / width) as u8;
            if sky {
                [90 + shade / 2, 140 + shade / 3, 200, 255]
            } else {
                [70 + shade / 3, 110, 60 + shade / 4, 255]
            }
        })
        .collect();
    mirror.apply(Event::OpenPreview(apertrust_engine::session::OpenPreview {
        open: 2,
        picture: Some(apertrust_engine::session::library::Thumbnail {
            width,
            height,
            pixels: pixels.into(),
        }),
        source: apertrust_engine::session::PreviewSource::Embedded,
    }));
    mirror.apply(Event::Opened(Photo {
        path: PathBuf::from("IMG_2041.ARW"),
        ..photo(2)
    }));
    mirror.apply(Event::Values(Values {
        live: false,
        // Its edit crops it square: the 3:2 picture letterboxed in the square place.
        extent: [600, 600],
        ..photo_values(1.5, 3)
    }));
    harness()
        .with_size(egui::vec2(1000.0, 640.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, scene: &mut Opening| {
                let t = theme(ui.ctx());
                let full = ui.max_rect();
                let side = egui::Rect::from_min_max(
                    egui::pos2(full.right() - 360.0, full.top()),
                    full.max,
                );
                let centre =
                    egui::Rect::from_min_max(full.min, egui::pos2(side.left(), full.bottom()));
                ui.painter()
                    .rect_filled(centre, 0.0, t.colors.photo_surround);
                ui.painter().rect_filled(side, 0.0, t.colors.panel);
                let now = scene.rendering;
                ui.scope_builder(egui::UiBuilder::new().max_rect(centre), |ui| {
                    let rendering = scene
                        .mirror
                        .rendering(now)
                        .then(|| tr(ui.ctx(), "photo-rendering"));
                    let layer = tr(ui.ctx(), "layer-image");
                    ViewerBar::new(&layer, Zoom::Fit)
                        .toggles(Toggle::new(false, false), Toggle::new(false, false))
                        .status(rendering.as_deref())
                        .show(ui);
                    let slot = egui::Rect::from_min_max(ui.cursor().min, centre.max);
                    let block = PhotoFrame::new(slot, Margin::Points(24.0));
                    let ppp = ui.pixels_per_point();
                    let room = block.bounds();
                    let bounds = ((room.x * ppp) as u32, (room.y * ppp) as u32);
                    // As `App::viewer` places and draws it.
                    let (picture, generation) = scene.mirror.picture().expect("the picture");
                    let extent = Some(scene.mirror.values.extent);
                    let fit = zoom::Zoomed::FIT;
                    let placed = place_photo(&block, bounds, ppp, &fit, extent, Some(picture))
                        .expect("a place");
                    let painter = ui.painter_at(slot);
                    let kept = &mut scene.picture;
                    paint_picture(&painter, &placed, None, picture, generation, kept);
                });
                ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let panels = tool_panel::Panels::default();
                    let (shell, mirror) = (&scene.shell, &scene.mirror);
                    let (settings, state) = editing_state(ui.ctx(), shell, mirror);
                    edit_tab(
                        ui,
                        shell,
                        mirror,
                        &settings,
                        &state,
                        &panels,
                        false,
                        &mut |_, _, _| {},
                    );
                });
            },
            Opening {
                shell: tools_opened(Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac)),
                mirror,
                rendering: asked,
                picture: None,
            },
        )
}

/// The Viewer showing a photo's picture while it opens, its controls disabled,
/// with no Rendering… before a second, then with it (decision 77). Look at them.
#[test]
fn a_photo_opening_shows_its_picture_unmarked_then_rendering() {
    let folder = crate::testing::settings::Folder::new("opening-scene");
    let mut harness = opening_scene(&folder);
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_none());
    assert_eq!(exposure_slider(&harness), (String::from("+1.500 EV"), true));
    harness.snapshot("opening-picture");
    let later = harness.state().rendering + mirror::RENDERING_AFTER;
    harness.state_mut().rendering = later;
    harness.run();
    assert!(harness.query_by_label("Rendering…").is_some());
    harness.snapshot("opening-rendering");
}

/// A photo's slot as the Viewer places and draws it while the photo opens, at the zoom
/// it opens at, `zoom`, after a photo of `before` pixels: its picture's rectangle, the
/// photo's place and its placement kept from the last frame.
struct Places {
    mirror: Mirror,
    zoom: zoom::Zoomed,
    before: Option<[u32; 2]>,
    picture: viewer::KeptPicture,
    drawn: Option<egui::Rect>,
    placed: Option<Placed>,
    placement: Option<Placement>,
}

/// A slot at twice the scale whose room is 1800 pixels wide, with a photo opening at
/// Fit whose picture, `width` by `height`, has come and nothing else.
fn places_scene(width: u32, height: u32) -> Harness<'static, Places> {
    places_scene_at(width, height, zoom::Zoomed::FIT, None)
}

/// [`places_scene`] at the zoom `zoom` carried from a photo of `before` pixels.
fn places_scene_at(
    width: u32,
    height: u32,
    zoom: zoom::Zoomed,
    before: Option<[u32; 2]>,
) -> Harness<'static, Places> {
    let mut mirror = crate::testing::mirror::mirror();
    mirror.opening(PathBuf::from("IMG_2041.ARW"), 2, Instant::now());
    mirror.apply(Event::OpenPreview(apertrust_engine::session::OpenPreview {
        open: 2,
        picture: Some(apertrust_engine::session::library::Thumbnail {
            width,
            height,
            pixels: vec![128; (width * height * 4) as usize].into(),
        }),
        source: apertrust_engine::session::PreviewSource::Embedded,
    }));
    harness()
        .with_size(egui::vec2(964.0, 1000.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            |ui, scene: &mut Places| {
                // As `App::viewer` places and draws it.
                let slot = ui.max_rect();
                let block = PhotoFrame::new(slot, Margin::Points(24.0));
                let ppp = ui.pixels_per_point();
                let room = block.bounds();
                let bounds = ((room.x * ppp).floor() as u32, (room.y * ppp).floor() as u32);
                let open = matches!(scene.mirror.photo, PhotoState::Open(_));
                let extent = scene.mirror.values.extent;
                let room = open.then_some(zoom::Room { extent, bounds });
                let picture = scene.mirror.picture();
                let (zoomed, shown) = (scene.zoom, picture.map(|(p, _)| p));
                let shown_room = photo_room(room, shown, scene.before, &zoomed, bounds);
                let extent = shown_room.map(|room| room.extent);
                scene.placed = place_photo(&block, bounds, ppp, &zoomed, extent, shown);
                scene.placement = shown_room.map(|room| room.place(&zoomed));
                let painter = ui.painter_at(slot);
                scene.drawn = match (picture, &scene.placed) {
                    (Some((shown, generation)), Some(placed)) => {
                        let whole = zoomed_whole(placed, scene.placement.as_ref(), ppp);
                        let kept = &mut scene.picture;
                        Some(paint_picture(
                            &painter, placed, whole, shown, generation, kept,
                        ))
                    }
                    _ => None,
                };
            },
            Places {
                mirror,
                zoom,
                before,
                picture: None,
                drawn: None,
                placed: None,
                placement: None,
            },
        )
}

/// The photo's place, and where its picture was drawn, in the last frame.
fn places(harness: &Harness<'_, Places>) -> (egui::Rect, Option<egui::Rect>) {
    let scene = harness.state();
    (scene.placed.expect("a place").photo, scene.drawn)
}

/// An opening photo's picture is scaled to the photo's place, upscaled when smaller
/// than the room and downscaled when larger: before its values the picture's own shape
/// fitted to the room, from them on the place the engine renders at, which the live
/// frame covers (decision 77). The two agree within a pixel for pictures of 1024 pixels
/// or more; a 128 or 256 pixel thumbnail's rounded shape may step as the values come.
#[test]
fn an_opening_photo_s_picture_covers_the_place_its_live_frame_takes() {
    // A 6000 by 4000 photo's picture from the cache, and its camera's, larger than the
    // room.
    for (width, height) in [(1024, 683), (2048, 1365)] {
        let mut harness = places_scene(width, height);
        harness.run();
        let (before, drawn) = places(&harness);
        assert_eq!(
            drawn,
            Some(before),
            "{width} by {height}, before its values"
        );
        assert_eq!(before.width() * 2.0, 1800.0, "{width} by {height}");
        values_come(&mut harness, [6000, 4000]);
        let (after, drawn) = places(&harness);
        assert_eq!(drawn, Some(after), "{width} by {height}, with its values");
        assert_eq!(after.size() * 2.0, egui::vec2(1800.0, 1200.0));
        // The picture's sides are rounded, its shape the photo's to within a pixel.
        let apart = (before.size() - after.size()) * 2.0;
        assert!(
            apart.abs().max_elem() <= 1.0,
            "{width} by {height}: {apart:?}"
        );
    }
}

/// The opening photo's values come in [`places_scene`], `extent` pixels, not yet live,
/// and a frame is drawn.
fn values_come(harness: &mut Harness<'_, Places>, extent: [u32; 2]) {
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(Photo {
        path: PathBuf::from("IMG_2041.ARW"),
        ..crate::testing::mirror::photo(2)
    }));
    mirror.apply(Event::Values(Values {
        live: false,
        extent,
        ..photo_values(0.0, 0)
    }));
    harness.run();
}

/// Where the live frame lies on the screen where `placement` shows the photo through
/// the photo area `area` at `ppp`: the whole photo's fitted frame, drawn as the overview
/// is while zoomed, and as the frame is at Fit ([`photo_layers`]).
fn live_rect(area: egui::Rect, placement: &Placement, ppp: f32) -> egui::Rect {
    let shown = viewport::overview_shown(placement.size, placement);
    let [across, down] = covered(&shown, placement.size);
    let corner = area.min + egui::vec2(across.start, down.start) / ppp;
    let size = egui::vec2(across.end - across.start, down.end - down.start) / ppp;
    egui::Rect::from_min_size(corner, size)
}

/// An opening photo's picture shows at the zoom carried from the photo before, from the
/// click: the whole photo's rectangle at the carried scale and centre, from the picture's
/// shape at the size of the photo before, then from the photo's extent, cut to the photo
/// area; or, where the photo shows whole, the area, as at Fit. From the values on it lies
/// exactly where the live frame will, so the swap moves nothing; from the click, within
/// a pixel of the picture where the photo before had the same size.
#[test]
fn the_stand_in_shows_at_the_carried_zoom_and_the_swap_moves_nothing() {
    let landscape = [6000, 4000];
    // The photo, the one before it and its picture: a burst's, a cached thumbnail's, a
    // portrait after a landscape, a larger photo, and one smaller than the room.
    let photos = [
        (landscape, landscape, (1024, 683)),
        (landscape, landscape, (256, 171)),
        ([4000, 6000], landscape, (683, 1024)),
        ([8256, 5504], landscape, (2048, 1365)),
        ([800, 600], [800, 600], (256, 192)),
    ];
    for carried in CARRIED {
        for (extent, before, (width, height)) in photos {
            let case = format!("{carried:?}, {extent:?} after {before:?}, {width}");
            let mut harness = places_scene_at(width, height, carried, Some(before));
            harness.run();
            let early = harness.state().drawn.expect("the picture from the click");
            values_come(&mut harness, extent);
            let scene = harness.state();
            let (area, drawn) = (places(&harness).0, scene.drawn.expect("the picture"));
            let placement = scene.placement.expect("placed by its extent");
            let live = live_rect(area, &placement, 2.0);
            // Zoomed past the area, exactly; showing whole, on the area, as at Fit, whose
            // odd side at Small is half a physical pixel past the frame's half.
            let overflows = zoom::overflows(&placement);
            let within = if overflows { 1e-3 } else { 0.5 };
            assert!(apart(drawn, live) <= within, "{case}: {drawn:?} {live:?}");
            if overflows {
                assert!(area.width() < drawn.width() || area.height() < drawn.height());
            }
            // A pixel of the picture on the screen, in points, or a physical one, which the
            // area rounds to.
            let pixel = (drawn.width() / width as f32).max(0.5);
            let same = before.iter().max() == extent.iter().max();
            if same && carried.scale != zoom::Scale::Fit {
                let step = apart(early, drawn);
                assert!(step <= pixel, "{case}: {early:?} {drawn:?}");
            }
        }
    }
}

/// The zoom's actions: the menu's, the steps and the pans.
const ZOOM_ACTIONS: [ActionId; 11] = [
    ActionId::ZOOM_SMALL,
    ActionId::ZOOM_FIT,
    ActionId::ZOOM_FILL,
    ActionId::ZOOM_50,
    ActionId::ZOOM_100,
    ActionId::ZOOM_200,
    ActionId::ZOOM_1600,
    ActionId::ZOOM_IN,
    ActionId::ZOOM_OUT,
    ActionId::PAN_LEFT,
    ActionId::PAN_PAGE_DOWN,
];

/// While the next photo opens, the viewer bar's zoom, as `App::viewer` builds it from
/// the shell, is disabled and shows the zoom carried, and the zoom's actions are
/// disabled, their keys moving nothing; once the photo is live the button is enabled
/// with the same scale, and Fit and 100% run.
#[test]
fn the_zoom_button_is_disabled_until_live_showing_the_carried_scale() {
    for carried in CARRIED {
        for live in [false, true] {
            let (mut shell, ctx) = zoomed_shell(carried);
            // As `App::viewer` keeps the room: the live photo's alone.
            shell.zoom.room = live.then_some(ZOOM_ROOM);
            let mut harness = harness()
                .with_size(egui::vec2(800.0, 40.0))
                .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
                .build_ui_state(
                    |ui, (shell, live): &mut (Shell, bool)| {
                        let layer = tr(ui.ctx(), "layer-image");
                        let label = shell.zoom.zoomed.label_in(shell.zoom.room.as_ref());
                        ViewerBar::new(&layer, label).zoom_enabled(*live).show(ui);
                    },
                    (shell, live),
                );
            harness.run();
            let node = harness.get_by_role_and_label(Role::Button, "Zoom");
            let node = node.accesskit_node();
            let label = components::zoom_label(&harness.ctx, carried.label());
            assert_eq!(node.value().as_deref(), Some(label.as_str()), "{carried:?}");
            assert_eq!(node.is_disabled(), !live, "{carried:?}");
            // As `App::shell_state` gives the state: waiting until live.
            let shell = &mut harness.state_mut().0;
            let state = State {
                waiting: !live,
                ..shell.state(&ctx, true, false)
            };
            let runs = |id: ActionId| registry().action(id).is_some_and(|a| a.enabled(&state));
            if live {
                assert!(runs(ActionId::ZOOM_FIT) && runs(ActionId::ZOOM_100));
                continue;
            }
            for id in ZOOM_ACTIONS {
                assert!(!runs(id), "{carried:?}: {}", id.0);
                shell.run(id, &state, &ctx, &[]);
                assert_eq!(shell.zoom.zoomed, carried, "{}", id.0);
            }
        }
    }
}

/// Where a 6000 by 4000 photo is placed in `slot`, at twice the scale with the usual
/// margin, as `App::viewer` places it, at Small or at Fit.
fn placed_in(slot: egui::Rect, small: bool) -> Placed {
    let block = PhotoFrame::new(slot, Margin::Points(10.0));
    let ppp = 2.0;
    let room = block.bounds() * ppp;
    let bounds = (room.x.floor() as u32, room.y.floor() as u32);
    let zoomed = zoom::Zoomed {
        scale: if small {
            zoom::Scale::Small
        } else {
            zoom::Scale::Fit
        },
        ..zoom::Zoomed::FIT
    };
    place_photo(&block, bounds, ppp, &zoomed, Some([6000, 4000]), None).expect("a place")
}

#[test]
fn small_centres_the_photo_at_half_above_the_fixed_caption() {
    let slot = egui::Rect::from_min_size(egui::pos2(0.0, 40.0), egui::vec2(1000.0, 700.0));
    let (fit, small) = (placed_in(slot, false), placed_in(slot, true));
    // Half the fitted frame in physical pixels, an odd side rounded up.
    assert_eq!(fit.photo.size() * 2.0, egui::vec2(1960.0, 1307.0));
    assert_eq!(small.photo.size() * 2.0, egui::vec2(980.0, 654.0));
    // The photo centred where Fit's is, its corner on the physical pixel grid.
    let apart = small.photo.center() - fit.photo.center();
    assert!(apart.abs().max_elem() <= 0.5, "{apart:?}");
    let corner = small.photo.min * 2.0;
    assert_eq!(corner, corner.round());
    // The caption where Fit's is, at the slot's foot, whatever the photo's size.
    assert_eq!(small.caption, fit.caption);
    assert!(small.caption.top() > small.photo.bottom());
}

#[test]
fn small_and_fit_hold_through_a_resize() {
    let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 40.0), egui::vec2(800.0, 700.0));
    let wide = egui::Rect::from_min_size(egui::pos2(0.0, 40.0), egui::vec2(1400.0, 700.0));
    for slot in [narrow, wide, narrow] {
        let (fit, small) = (placed_in(slot, false), placed_in(slot, true));
        // Each worked out again for the room: Fit fills it on one side, Small is half.
        let room = PhotoFrame::new(slot, Margin::Points(10.0)).bounds();
        let fills = room - fit.photo.size();
        assert!(fills.min_elem() < 0.5, "{slot:?}: {fills:?}");
        let half = (fit.photo.size() * 2.0 / 2.0).ceil() / 2.0;
        assert_eq!(small.photo.size(), half, "{slot:?}");
    }
}

/// A photo whose edit crops it to another shape than its picture's: from its values on,
/// the picture is letterboxed inside the place the live frame covers, the photo area or,
/// at a zoom carried past it, the whole photo's rectangle, centred and smaller than it
/// on one side, never stretched to it (decision 77).
#[test]
fn an_opening_photo_s_picture_of_another_shape_is_letterboxed_in_its_place() {
    for carried in CARRIED {
        for (width, height) in [(1024, 683), (2048, 1365)] {
            let case = format!("{carried:?}, {width} by {height}");
            let mut harness = places_scene_at(width, height, carried, None);
            // A square crop of the 3:2 photo.
            values_come(&mut harness, [4000, 4000]);
            let (area, drawn) = places(&harness);
            let drawn = drawn.expect("the picture drawn");
            let scene = harness.state();
            let placed = scene.placed.expect("a place");
            let whole = zoomed_whole(&placed, scene.placement.as_ref(), 2.0);
            let place = whole.unwrap_or(area);
            let square = (place.width() - place.height()).abs() * 2.0;
            assert!(square <= 1.0, "{case}: {place:?}");
            let inside = place.expand(1e-3).contains_rect(drawn);
            assert!(inside, "{case}: {drawn:?} in {place:?}");
            assert!((drawn.width() - place.width()).abs() < 1e-3, "{case}");
            assert!(drawn.height() < place.height(), "{case}");
            let off = (drawn.center() - place.center()) * 2.0;
            assert!(off.abs().max_elem() <= 1.0, "{case}: {off:?}");
            // Its own shape, within a pixel.
            let shape = drawn.width() / drawn.height();
            let apart = (shape - width as f32 / height as f32).abs();
            assert!(apart < 0.01, "{case}: {shape}");
        }
    }
}

/// At 800% on a square crop's top edge, its 3:2 picture letterboxed off the photo area
/// shows nothing there, so the Viewer names the photo instead; in the middle it shows.
#[test]
fn a_picture_letterboxed_off_the_area_shows_nothing() {
    for (centre, shows) in [([0.5, 0.0], false), ([0.5, 0.5], true), ([0.2, 1.0], false)] {
        let carried = zoomed_to(zoom::Scale::Factor(8.0), centre);
        let mut harness = places_scene_at(1024, 683, carried, None);
        values_come(&mut harness, [4000, 4000]);
        let scene = harness.state();
        let (placed, placement) = (scene.placed.expect("a place"), scene.placement);
        let (picture, _) = scene.mirror.picture().expect("the picture");
        let shown = picture_shows(&placed, placement.as_ref(), picture, 2.0);
        assert_eq!(shown, shows, "{centre:?}");
    }
}

/// A batch's notice over the photo stays above the caption at the Viewer's foot, clear of
/// its rating, whatever the photo's shape.
#[test]
fn a_batch_s_notice_stays_above_the_caption() {
    for extent in [[6000, 4000], [4000, 6000], [4000, 4000], [9000, 2000]] {
        let mut harness = bench(OperatingSystem::Windows);
        harness.state().open_sized(extent);
        harness.run();
        // Its rating told, so the caption shows the stars.
        let through = harness.state().record.count();
        harness
            .state()
            .queue(Event::Rating(apertrust_engine::session::RatingState {
                through,
                photo: crate::testing::paths::rooted(OPEN_PHOTO),
                rating: Default::default(),
            }));
        harness.run();
        let time = harness.ctx.input(|i| i.time);
        let batch = Some(apertrust_engine::session::BatchId(1));
        harness.state_mut().batch_notice = Some(("Applied to 3 photos".to_owned(), batch, time));
        harness.run();
        let rating = harness
            .get_by_role_and_label(Role::RadioGroup, "Rating")
            .rect();
        let said = harness
            .get_by_role_and_label(Role::Status, "Applied to 3 photos")
            .rect();
        // The notice's Undo, in its row, not the window's.
        let undo = (harness.get_all_by_role_and_label(Role::Button, "Undo"))
            .map(|node| node.rect())
            .find(|undo| undo.y_range().contains(said.center().y))
            .expect("the notice's Undo");
        for notice in [said, undo] {
            assert!(
                notice.bottom() <= rating.top(),
                "{extent:?}: {notice:?}, {rating:?}"
            );
        }
    }
}
