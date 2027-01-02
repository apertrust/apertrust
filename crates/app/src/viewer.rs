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

//! The Viewer (`docs/gui.md`, The Viewer's layouts): the viewer bar, the photo with its
//! zoom and pan, and what is drawn over it, the picker's marks, the guides, the position
//! marks and the Viewer's words, in egui's order, with the right-click menus of the photo
//! and its surround.

use std::path::Path;
use std::time::{Duration, Instant};

use apertrust_engine::session::photo_modes::PhotoGesture;
use apertrust_engine::session::{Command, Frame, PhotoModeKind, PhotoModeRef};
use apertrust_engine::view::{FramePlace, Placement};
use apertrust_tools::{AdjustDef, PickerKind};
use apertrust_ui::components::{
    Margin, Overlays, PhotoCaption, PhotoFrame, Placed, Toggle, ViewMarks, ViewerBar,
    ViewerBarAction,
};
use apertrust_ui::overlay::Overlay;
use apertrust_ui::pointer::{self, Pointer};
use apertrust_ui::{Mode, Translator, components, popup, theme, tr, translator};
use eframe::egui::{self, os::OperatingSystem};

use crate::actions::{ActionId, Bound, State};
use crate::app::cursors::GuidesAt;
use crate::menus::{Opened, context_popup};
use crate::mirror::{self, PhotoState, Picture};
use crate::photo_modes::{adjust, reading};
use crate::{
    App, STATUS_FOR, ZOOM_MENU, batch_notice, blend, collections, crop, cursors, exposure, fade,
    file_name, menus, moved, overlays, photo_stop, pickers, rating, same_place, selection,
    tool_views, view_only_notice, viewport, zoom,
};

impl App {
    /// The viewer bar, the photo and its caption, in egui's order: the bar
    /// ([`App::viewer_bar`]), the photo with its zoom and pan ([`App::viewer_photo`]), then
    /// what is drawn over and round it ([`App::viewer_overlays`]). Returns the viewer bar's
    /// rectangle, a region for F6, and the actions to run: a choice in the viewer bar's
    /// Overlays button or in the photo's right-click menu. `panel_resized`: the Tools
    /// panel's width or the Browser's rows changed this frame; `state` is what the window's
    /// controls are drawn from.
    pub fn viewer(
        &mut self,
        ui: &mut egui::Ui,
        panel_resized: bool,
        state: &State,
    ) -> (egui::Rect, Option<egui::Rect>, Vec<ActionId>) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        // The photo's slot, everything under the viewer bar, first. The photo and its
        // caption go in it, inside the margin, the caption at its foot (`PhotoFrame`,
        // `docs/gui.md`, The photo frame).
        let top = ui.cursor().min;
        let rest = ui.available_rect_before_wrap();
        let slot = egui::Rect::from_min_max(
            egui::pos2(rest.min.x, rest.min.y + ViewerBar::height(ui.ctx())),
            rest.max,
        );
        let margins = self.shell.viewer;
        let margin = if self.shell.proof_margin {
            Margin::Proof(margins.proof_margin)
        } else {
            Margin::Points(margins.margin)
        };
        let block = PhotoFrame::new(slot, margin);
        // The engine renders the photo to fit the room the frame leaves it, in physical
        // pixels, whatever the photo's shape.
        let ppp = ui.pixels_per_point();
        let room = block.bounds();
        let bounds = ((room.x * ppp).floor() as u32, (room.y * ppp).floor() as u32);
        // A drag of the Tools panel's edge resizes the photo as a window resize does, a
        // frame at a time, so it is held the same way.
        let window = ui.ctx().input(|i| i.viewport_rect().size());
        let resized = std::mem::replace(&mut self.window_size, window) != window || panel_resized;
        let now = Instant::now();
        let session = &self.session;
        let send = &mut |command| session.send(command);
        (self.view_sync).start(&mut self.shell, &self.mirror, bounds, resized, now, send);
        if let Some(wait) = self.view_sync.bounds.wait(now) {
            ui.ctx().request_repaint_after(wait);
        }

        let photo = match &self.mirror.photo {
            PhotoState::Open(photo) => Some(photo),
            _ => None,
        };
        // Until the photo is live, nothing acts on it: no proof margin or zoom
        // (decision 77).
        let live = self.mirror.live();
        let open = photo.is_some() && live;
        // The photo and its room, which the zoom places it in; the live photo's, which the
        // zoom's steps and edges follow (`docs/gui.md`, The zoom).
        let room = photo
            .filter(|_| bounds.0 > 0 && bounds.1 > 0)
            .map(|_| zoom::Room {
                extent: self.mirror.values.extent,
                bounds,
            });
        self.shell.zoom.room = room.filter(|_| open);
        if let Some(room) = self.shell.zoom.room {
            self.extent_before = Some(room.extent);
        }
        let mut run = Vec::new();
        let viewer_bar = self.viewer_bar(ui, top, open, now, state, &mut run);
        // The view is kept in step with the photo's confirmed extent, never a placement's:
        // it goes again at most once per exact frame of a drag that changes the extent, the
        // view the app holds, which the session clamps. The session reads the drag's steps
        // ahead past it where it equals the view held, at Fit or a centre inside the clamp
        // (decision 181).
        let extent = room.map(|room| room.extent);
        // The photo as the frame shown draws it: a geometry drag's placement of the frame
        // gives the step's own extent (decision 181).
        let room = room.map(|room| zoom::Room {
            extent: self.mirror.drawn_extent(),
            ..room
        });
        let at = PhotoSlot {
            slot,
            block,
            bounds,
            ppp,
            room,
            live,
            open,
        };
        let drawn = self.viewer_photo(ui, &at);
        let asked = self.viewer_overlays(ui, &at, &drawn);
        let Drawn {
            stop_area,
            background,
            placed,
            placement,
            ..
        } = drawn;

        // An opening photo's picture is the whole photo, at the zoom it opens at.
        let photo_rect = placed.as_ref().map(|placed| {
            let whole = (placement.as_ref()).map_or(placed.photo, |placement| {
                whole_photo(placed.photo, placement, ppp)
            });
            (placed.photo, whole)
        });
        // The view as the zoom is now, once the person's moves are in, while the photo is
        // live.
        let session = &self.session;
        let send = &mut |command| session.send(command);
        let view = self.shell.zoom.zoomed.view();
        self.view_sync.end(view, extent, open, now, send);
        self.carry_out(asked, ui.ctx());
        run.extend(self.background_menu(ui.ctx(), &background, photo_rect));
        (viewer_bar, stop_area, run)
    }

    /// The viewer bar over the photo's slot, from `top`: its zoom, its toggles, the picker
    /// on, and Rendering… while the photo or its view is slow at `now`; the zoom and the
    /// proof margin and Overlays only on a photo `open` and live. Returns its rectangle; what
    /// Overlays asks to run goes into `run`.
    fn viewer_bar(
        &mut self,
        ui: &mut egui::Ui,
        top: egui::Pos2,
        open: bool,
        now: Instant,
        state: &State,
        run: &mut Vec<ActionId>,
    ) -> egui::Rect {
        let layer = tr(ui.ctx(), "layer-image");
        // Rendering…, quietly, only once the photo is still not live a second after it was
        // asked for, its view still on its way a second after it was sent, or an interim
        // still standing in for the exact frame a second after its edit (decision 99), from
        // a repaint asked for then.
        if let Some(from) = self.mirror.rendering_from()
            && from > now
        {
            ui.ctx().request_repaint_after(from - now);
        }
        let told = (self.mirror.view.as_ref()).map(|told| (told.through, told.placement));
        let shown = self.shell.zoom.room.as_ref();
        let (view_slow, view_wait) = view_rendering(&mut self.view_sync.pending, told, shown, now);
        if let Some(wait) = view_wait {
            ui.ctx().request_repaint_after(wait);
        }
        let (interim_slow, interim_wait) = self.interim.rendering(self.mirror.frame.as_ref(), now);
        if let Some(wait) = interim_wait {
            ui.ctx().request_repaint_after(wait);
        }
        let rendering = (self.mirror.rendering(now) || (open && (view_slow || interim_slow)))
            .then(|| tr(ui.ctx(), "photo-rendering"));
        // The zoom menu's entries with the keys of the actions that do the same.
        let words = translator(ui.ctx());
        let keys: Vec<(ViewerBarAction, String)> = ZOOM_MENU
            .iter()
            .filter_map(|(entry, id)| {
                Some((*entry, self.shell.keymap.tip(*id, ui.ctx().os(), &words)?))
            })
            .collect();
        // While a picker is on, which it is and how to use it; what the live region said
        // goes with the picker it was about, and the Adjust photo mode's with the mode on.
        self.picker_said.follow(self.mirror.pickers.active());
        self.adjust_said.follow(self.adjusting().is_some());
        let mac = ui.ctx().os() == OperatingSystem::Mac;
        let picker_words = (self.mirror.pickers.active())
            .zip(self.mirror.pickers.area())
            .filter(|_| open)
            .and_then(|(picker, area)| {
                pickers::bar_words(
                    &words,
                    self.mirror.tools(),
                    &self.shell.tool_settings,
                    self.mirror.photo.asked(),
                    picker,
                    area,
                    pickers::Hands::of(apertrust_ui::mode(ui.ctx()), mac),
                )
            });
        // Every scale of the menu, the steps in order of scale for this photo and room.
        let steps = [zoom::ZoomStep::In, zoom::ZoomStep::Out]
            .map(|step| self.shell.zoom_to_step(step).is_some());
        let mut bar = ViewerBar::new(
            &layer,
            self.shell
                .zoom
                .zoomed
                .label_in(self.shell.zoom.room.as_ref()),
        )
        .toggles(
            Toggle::new(false, false),
            Toggle::new(self.shell.proof_margin, open),
        )
        .overlays(self.overlays_button(ui, open, state))
        .zoom_enabled(open)
        .steps(steps[0], steps[1])
        .status(rendering.as_deref());
        if let Some((name, how)) = &picker_words {
            bar = bar.picker(name, how);
        }
        for (entry, keys) in &keys {
            bar = bar.shortcut(*entry, keys);
        }
        match bar.show(ui) {
            // The area was laid out before the bar, so the margin shows from the next frame,
            // and so does a zoom.
            Some(ViewerBarAction::ProofMargin) => {
                self.shell.proof_margin = !self.shell.proof_margin;
                ui.ctx().request_repaint();
            }
            // A menu's entry zooms about the view's centre.
            Some(chosen) if zoom::chosen(chosen).is_some() => {
                self.shell.choose_zoom(ui.ctx(), chosen);
                ui.ctx().request_repaint();
            }
            // The face hides every overlay, brings back those hidden or opens the list; an
            // item of the list runs its own action (decision 133).
            Some(ViewerBarAction::Overlays) => {
                let showing = self.overlays_showing();
                let words = translator(ui.ctx());
                run.extend(self.shell.overlays.clicked(showing, &words));
                ui.ctx().request_repaint();
            }
            Some(ViewerBarAction::OverlaysItem(id)) => {
                run.extend(self.shell.registry.named(id).map(|action| action.id));
            }
            Some(_) | None => {}
        }
        // A hide or a bring-back, said politely, naming the overlays.
        let at = egui::pos2(top.x, ui.cursor().top());
        let said = self.shell.overlays.said();
        components::announce(ui, egui::Id::unique("apertrust overlays said"), at, said);
        egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top()))
    }

    /// Which overlays show: Guides and each clipping warning.
    fn overlays_showing(&self) -> overlays::Shown {
        overlays::Shown {
            guides: self.shell.guides,
            highlights: self.shell.scopes.highlight_clipping,
            shadows: self.shell.scopes.shadow_clipping,
            gamut: self.shell.scopes.gamut_clipping,
        }
    }

    /// The viewer bar's Overlays button (decision 133): on while any overlay shows, enabled
    /// while a photo is `open` and live, its list the registry's actions as View runs them,
    /// opening by itself where a click found nothing to hide or bring back.
    fn overlays_button(&mut self, ui: &egui::Ui, open: bool, state: &State) -> Overlays {
        let words = translator(ui.ctx());
        let bound = self.shell.bound();
        let (entries, ids) = menus::overlays_list(bound, state, ui.ctx().os(), &words);
        let on = self.overlays_showing().any();
        let list = Overlays::new(on, open).list(entries, ids);
        match self.shell.overlays.take_open_list() {
            true => list.open_list(),
            false => list,
        }
    }

    /// The photo in its slot `at`: an opening photo's picture or its name, then the live
    /// frame, placed at the zoom, with the photo's focus stop and what the pointer zooms and
    /// pans it by. Returns where it was placed and what its overlays need of it.
    fn viewer_photo(&mut self, ui: &mut egui::Ui, at: &PhotoSlot) -> Drawn {
        let PhotoSlot {
            slot,
            block,
            bounds,
            ppp,
            room,
            live,
            open,
        } = *at;
        // Until its first frame, the photo's picture where one is in hand, else its name.
        let picture = self
            .mirror
            .picture()
            .filter(|_| self.mirror.frame.is_none());
        if self.mirror.picture().is_none() {
            self.picture = None;
        }
        let opening = |path: &Path| {
            let mut args = apertrust_ui::i18n::Args::new();
            args.set("name", file_name(path));
            translator(ui.ctx()).text_with("photo-opening", Some(&args))
        };
        // A photo not yet live shows its picture at the zoom it opens at, Fit or the one
        // carried from the photo before, placed as its live frame will be (decision 77).
        let zoomed = self.shell.zoom.zoomed;
        let shown = picture.map(|(p, _)| p);
        let shown_room = photo_room(room, shown, self.extent_before, &zoomed, bounds);
        let extent = shown_room.map(|room| room.extent);
        let placed = place_photo(&block, bounds, ppp, &zoomed, extent, shown);
        // A picture the area shows none of, letterboxed off it at a zoom carried, as a square
        // crop's 3:2 picture at the crop's top edge: the photo's name instead.
        let picture = picture.filter(|(shown, _)| {
            placed.as_ref().is_none_or(|placed| {
                let placement = shown_room.map(|room| room.place(&zoomed));
                picture_shows(placed, placement.as_ref(), shown, ppp)
            })
        });
        let message = match &self.mirror.photo {
            // The folder's own words, under the photo's: the empty state below.
            PhotoState::None => None,
            PhotoState::Opening { path, .. } => picture.is_none().then(|| opening(path)),
            PhotoState::Failed { message, .. } => Some(message.clone()),
            PhotoState::Open(photo) => (!live && picture.is_none()).then(|| opening(&photo.path)),
        };
        // Zoomed past Fit, the photo is a focus stop, the next after the viewer bar's last
        // control; its ring is drawn over the photo below.
        let viewed = room.map(|room| room.place(&zoomed));
        let stop_area = (placed.as_ref())
            .filter(|_| open && viewed.as_ref().is_some_and(zoom::overflows))
            .map(|placed| placed.photo);
        let (name, value) = match (&self.mirror.photo, &viewed) {
            (PhotoState::Open(photo), Some(viewed)) => {
                let words = translator(ui.ctx());
                let scale = components::zoom_label(ui.ctx(), zoomed.label_in(room.as_ref()));
                photo_view_words(&words, &file_name(&photo.path), &scale, viewed)
            }
            _ => Default::default(),
        };
        let stop = photo_stop(ui, stop_area, &name, &value);
        // A scroll or a drag moves a zoomed photo, drawn at once where it moves to; a picker
        // on takes the drag, never the scroll, and so do a picker cursor and an Adjust photo
        // mode on, but while A is held; an action's cursor takes the click alone
        // (`docs/gui.md`, Panning; `docs/cursors.md`, On the photo).
        let press = self.shell.cursors.mode.press(self.taking());
        // A reading photo mode that takes the scroll has it over the photo, before it pans
        // (decision 139).
        let scrolled = self.scrolled(ui, placed.as_ref(), viewed.as_ref(), ppp, open);
        if let (Some(room), Some(placed)) = (&room, &placed)
            && open
        {
            let drags = press.pans();
            self.shell.zoom.zoomed =
                pan_photo(ui, placed.photo, self.shell.zoom.zoomed, room, drags);
        }
        // A right-click round the photo chooses the background behind it, but while an
        // Adjust photo mode's press area lies over it; the photo itself keeps its right-click
        // for a menu of its own, and what is drawn over the slot later keeps its own clicks. Over the photo's drag, which senses no click, so the slot
        // still takes the clicks there. Clicks alone, no focus: the slot is no stop of its
        // own, only the photo while it overflows (`docs/gui.md`, Keyboard and actions).
        let id = ui.scope_id().with("background");
        let background = ui.interact(slot, id, egui::Sense::CLICK);
        // The Adjust photo mode on takes a press over the photo and round it, under what is
        // drawn over them, the caption among it.
        let panning = matches!(press, cursors::Press::Pan);
        let adjusting = (open.then(|| self.adjusting()).flatten())
            .map(|_| adjust::press_area(ui, slot, panning));
        // Ctrl+scroll, a pinch, middle-click and Touch mode's double-tap zoom about the
        // pointer, and the keys zoom there while it is over the photo (`docs/gui.md`,
        // Zooming). A zoom shows on the frame of its input, in the photo area it gives.
        self.shell.zoom.pointed = None;
        let mut placed = placed;
        // Nothing under the customise mode's scrim or a task inside the main window, a touch
        // screen's pinch included, which their hit tests never see.
        if let (Some(room), Some(area)) = (&room, placed.as_ref().map(|p| p.photo))
            && open
            && self.shell.customising.draft.is_none()
            && self.shell.inside.is_none()
        {
            let before = self.shell.zoom.zoomed;
            // A double-tap is the zoom's in Touch mode, but a photo mode's taps are its own.
            let taps = matches!(press, cursors::Press::Pan);
            let double_taps = taps && apertrust_ui::mode(ui.ctx()) == Mode::Touch;
            let gesture = &mut self.shell.zoom.gesture;
            let now = Instant::now();
            self.shell.zoom.zoomed =
                zoom_photo(ui, slot, area, before, room, gesture, now, double_taps);
            if self.shell.zoom.zoomed != before {
                let extent = Some(room.extent);
                placed = place_photo(&block, bounds, ppp, &self.shell.zoom.zoomed, extent, None);
                self.shell.say_zoom(ui.ctx());
            }
            let area = placed.as_ref().map_or(area, |p| p.photo);
            self.shell.zoom.pointed = ui.rect_contains_pointer(area).then_some(area);
        }
        let zoomed = self.shell.zoom.zoomed;
        let placement = shown_room.map(|room| room.place(&zoomed));
        // A failed save says so until a write succeeds; a failed render until the next
        // frame. The edit of a photo left, which could not be written, is said over
        // whatever follows, until another photo is asked for.
        let failure = self
            .mirror
            .failure
            .as_ref()
            .or(self.mirror.saving.failure.as_ref());
        // A failed render keeps the last frame, if any, and says what failed over it.
        let mut picking = None;
        let mut frame_drawn = false;
        if message.is_none()
            && let (Some(frame), Some(placed), Some(placement)) =
                (&self.mirror.frame, &placed, &placement)
        {
            frame_drawn = true;
            let whole = whole_photo(placed.photo, placement, ppp);
            let open = self.mirror.photo.open().unwrap_or_default();
            // A slow drag's new frame blends in over the one before it (decision 177).
            let place = blend::Place::of(open, placed.photo, *placement, frame);
            let failed = self.mirror.failure.is_some();
            let platform = &self.platform;
            self.blend.replaced = self.mirror.replaced.clone();
            (self.blend).follow(ui, frame, place, failed, || platform.reduce_motion());
            self.photo_at(ui, slot, placed.photo, whole, frame, placement);
            // The first picture fading out over the first live frame, until it ends, where
            // it was drawn: over the whole photo where the zoom overflows the area.
            let zoomed = zoom::overflows(placement).then_some(whole);
            fade::Fade::paint(&mut self.fade, &ui.painter_at(slot), placed, zoomed, open);
            // The active picker over the live photo, once the rest is drawn.
            if live {
                // The frame's own pixels, which may be another scale's than the view's,
                // and the whole photo's size at Fit, which a click's area keeps on screen.
                let fit = shown_room.map(|room| room.place(&zoom::Zoomed::FIT));
                let fitted = fit.map_or(whole.size(), |fit| {
                    whole_photo(placed.photo, &fit, ppp).size()
                });
                let pixels = viewport::frame_image(&frame.place);
                picking = Some((placed.photo, whole, pixels, fitted));
            }
        } else if message.is_none()
            && failure.is_none()
            && let (Some((shown, generation)), Some(placed)) = (picture, &placed)
        {
            let painter = ui.painter_at(slot);
            let whole = zoomed_whole(placed, placement.as_ref(), ppp);
            paint_picture(
                &painter,
                placed,
                whole,
                shown,
                generation,
                &mut self.picture,
            );
        }
        if !frame_drawn {
            self.blend.forget();
        }
        Drawn {
            stop,
            stop_area,
            background,
            placed,
            placement,
            message: message.or_else(|| failure.cloned()),
            picking,
            adjusting,
            scrolled,
        }
    }

    /// What the Viewer draws over and round the photo `drawn` in its slot `at`, once the
    /// photo is drawn: the photo stop's ring and the position marks, the notices and the
    /// Viewer's words, the folder's empty state, the caption, the active picker and the
    /// zoom's live region. Returns what the empty state asks to do.
    fn viewer_overlays(
        &mut self,
        ui: &mut egui::Ui,
        at: &PhotoSlot,
        drawn: &Drawn,
    ) -> Vec<collections::Asked> {
        let PhotoSlot {
            slot, block, open, ..
        } = *at;
        let Drawn {
            stop,
            background,
            placed,
            placement,
            message,
            picking,
            adjusting,
            scrolled,
            ..
        } = drawn;
        // Where the view is: the photo stop's ring after a key, and the position marks in
        // the margin while the view zooms or moves and a second after.
        if let Some(stop) = stop.as_ref().filter(|stop| stop.has_focus()) {
            let t = theme(ui.ctx());
            let ring = stop.rect.shrink(t.shape.focus_width / 2.0);
            components::focus_ring_centred(&ui.painter_at(slot), ring, &t);
        }
        if let (Some(placed), Some(placement)) = (&placed, &placement)
            && open
        {
            let overflows = zoom::overflows(placement);
            // The system's reduce-motion preference, read only while the marks can show.
            let still = overflows && self.platform.reduce_motion();
            let zoom = self.shell.zoom.zoomed;
            let opacity =
                marks_opacity(ui.ctx(), &mut self.shell.zoom.marks, zoom, overflows, still);
            let [across, down] = zoom::spans(placement);
            // No language is right to left yet (`crates/ui/locales/README.md`).
            ViewMarks::new(placed.photo, block.margin())
                .caption(placed.caption.bottom() - placed.photo.bottom())
                .across(across)
                .down(down)
                .opacity(opacity)
                .paint(&ui.painter_at(slot), &theme(ui.ctx()), false);
        }
        let left = self.mirror.saving.left.as_ref().map(|(edit, why)| {
            let mut args = apertrust_ui::i18n::Args::new();
            // The edit's file is the photo's name with `.apxmp` after it.
            args.set("name", file_name(&edit.with_extension("")));
            args.set("error", why.clone());
            translator(ui.ctx()).text_with("edit-not-saved", Some(&args))
        });
        // A status message, for its time.
        let time = ui.input(|i| i.time);
        self.status = self.status.take().filter(|(_, at)| time - at < STATUS_FOR);
        if let Some((_, at)) = &self.status {
            ui.ctx()
                .request_repaint_after_secs((at + STATUS_FOR - time) as f32);
        }
        // A batch's notice, with its Undo, for its time (decision 109); none drawn under a
        // task inside the main window, its Undo out of reach there.
        self.batch_notice = (self.batch_notice.take()).filter(|(.., at)| time - at < STATUS_FOR);
        if let Some((said, undo, at)) = self.batch_notice.clone()
            && self.shell.inside.is_none()
        {
            ui.ctx()
                .request_repaint_after_secs((at + STATUS_FOR - time) as f32);
            let words = translator(ui.ctx());
            let shown = (said.as_str(), undo.is_some());
            // Over the photo, above the caption at its foot: clear of the rating.
            let above = (placed.as_ref()).map_or(slot, |p| slot.with_max_y(p.caption.top()));
            if batch_notice::show_batch_notice(ui, above, shown, &words)
                && let Some(batch) = undo
            {
                self.session.send(Command::UndoBatch { batch });
                self.batch_notice = None;
            }
        }
        let said: Vec<&str> = [
            left.as_deref(),
            self.mirror.notice.as_deref(),
            message.as_deref(),
            self.status.as_ref().map(|(said, _)| said.as_str()),
        ]
        .into_iter()
        .flatten()
        .collect();
        viewer_words(ui, slot, &said);
        ui.allocate_rect(slot, egui::Sense::hover());

        // With no photo open the folder says what to do: where to start, what is being
        // read, why it could not be, or to choose a photo.
        let mut asked = Vec::new();
        if matches!(self.mirror.photo, PhotoState::None) {
            let keys = self.shell.open_keys(ui.ctx());
            let what = collections::Empty::of(&self.mirror.folder.folder);
            asked = collections::empty_state(ui, slot, what, &keys);
        }
        if let (PhotoState::Open(photo), Some(placed)) = (&self.mirror.photo, placed) {
            let words = translator(ui.ctx());
            // The shooting data the session read from the raw as it decoded it.
            let values = exposure::Exposure::of(photo).parts(&words);
            // What the tooltip and screen readers say besides the caption's line.
            let mut details = format!(
                "{} · {} × {}",
                photo.camera,
                words.format_number(f64::from(self.mirror.values.extent[0]), 0, false),
                words.format_number(f64::from(self.mirror.values.extent[1]), 0, false),
            );
            if let Some(view_only) = &photo.view_only {
                details.push('\n');
                details.push_str(&view_only_notice(&words, view_only));
            }
            // The active photo's, with a single photo shown: no ring, its name SemiBold; its
            // centre the photo's rating, which a photo open for viewing only shows unset.
            let rating = self.mirror.rateable();
            // With several selected, on all of them (decision 37).
            let batched = selection::batched(&self.mirror);
            let notes = &self.shell.rating_notes;
            let tips = rating::tips(
                &self.shell.keymap,
                ui.ctx().os(),
                &words,
                batched.len(),
                notes,
            );
            let shown = PhotoCaption::new(&file_name(&photo.path))
                .view_only(photo.view_only.is_some())
                .exposure(&values)
                .details(&details)
                .rating(rating.map(rating::cell))
                .tips(&tips)
                .show(ui, placed.caption);
            if let (Some(action), Some(rating)) = (shown.action, rating) {
                let change = rating::Rate::of_cell(action, rating).change(rating);
                self.send_rating(rating::command(change, batched));
            }
        }
        // The picker on takes the photo, whichever door turned it on; Select's drag, and
        // A held's, are the pan's ([`pan_photo`]).
        if self.mirror.pickers.active().is_some()
            && let Some((area, photo, pixels, fitted)) = *picking
        {
            self.picker_on_photo(ui, area, photo, pixels, fitted);
        }
        // The Adjust photo mode on takes the photo and the Viewer round it, its marks drawn
        // over the photo.
        if let (Some(response), Some((area, photo, pixels, _)), Some(adjust)) =
            (adjusting, *picking, self.adjusting())
        {
            if adjust.reads.is_some() {
                self.reading_on_photo(ui, response, area, photo, pixels, scrolled);
            } else {
                self.adjust_on_photo(ui, response, adjust, area, photo, pixels);
            }
        }
        // An action's cursor chosen runs its action on each click on the photo, a press the
        // slot's own, nothing over the photo taking it (decision 161).
        let press = self.shell.cursors.mode.press(self.taking());
        if let (cursors::Press::Action { .. }, Some((area, photo, pixels, _))) = (press, *picking) {
            let down_on = background.is_pointer_button_down_on();
            let hovered = background.hovered();
            self.action_cursor_on_photo(ui, press, (area, photo, pixels), down_on, hovered);
        }
        // The View on named on the photo (decision 107).
        if let (Some((tool, view)), Some((area, photo, ..))) =
            (tool_views::on(&self.mirror.values), *picking)
        {
            let text = tool_views::words(&translator(ui.ctx()), tool, view);
            tool_views::label(&ui.painter_at(area), area, photo, &text);
        }
        if open {
            zoom_live_region(ui, slot.left_top(), &self.shell.zoom.said);
        }
        asked
    }

    /// The scroll a reading Adjust photo mode that takes it has over the photo `placed`, the
    /// whole photo's rectangle where the view `viewed` places it (decision 139): taken from
    /// the input before the photo pans with it. What the mode kept of a photo it is no
    /// longer on goes with it.
    fn scrolled(
        &self,
        ui: &egui::Ui,
        placed: Option<&Placed>,
        viewed: Option<&Placement>,
        ppp: f32,
        open: bool,
    ) -> Vec<PhotoGesture> {
        let reads = self.reading().filter(|adjust| adjust.scroll);
        let (Some(placed), Some(viewed), Some(_), true) = (placed, viewed, reads, open) else {
            reading::let_go(ui.ctx());
            return Vec::new();
        };
        let photo = whole_photo(placed.photo, viewed, ppp);
        reading::take_scroll(ui, placed.photo, photo)
    }

    /// The Adjust photo mode `adjust` on, over the photo area `area` that `response` reads,
    /// the whole photo's rectangle on the screen `photo`, `pixels` of the frame's scale: its
    /// marks and the guides inside its frame, the gestures, keys and nudges it sends, its
    /// giving up and leaving, and its live region (decision 124).
    fn adjust_on_photo(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        adjust: &'static AdjustDef,
        area: egui::Rect,
        photo: egui::Rect,
        pixels: [u32; 2],
    ) {
        let panning = matches!(
            self.shell.cursors.mode.press(self.taking()),
            cursors::Press::Pan
        );
        let marks = crop::shown_marks(&self.mirror, &self.shell.tool_settings);
        let marks = &*marks;
        let painter = ui.painter_at(area);
        let zoom = photo.width() / pixels[0].max(1) as f32;
        let overlay = Overlay::new(&painter, photo, zoom);
        let on = adjust::Adjusting {
            adjust,
            photo,
            marks,
            panning,
            rotates: self.rotating_icon().map(|icon| adjust::Rotates {
                icon,
                overlay: &overlay,
                area,
            }),
        };
        // Esc gives up a drag under way, the photo mode staying on; Enter, or a
        // double-click inside a frame, leaves it.
        let gave_up = adjust::gives_up(ui);
        let left = adjust::leaves(ui, response, &on, self.shell.workspace.enter_kept);
        let gestures = adjust::gestures(ui, response, &on);
        let held = adjust::held(ui.ctx());
        let words = translator(ui.ctx());
        if self.guides_drawn() == Some(GuidesAt::Frame)
            && let Some(frame) = adjust::frame(marks)
        {
            // Inside the frame, as darktable's crop draws them (crop.c 1634-1639).
            let frame = egui::Rect::from_two_pos(
                apertrust_ui::overlay::to_screen(photo, frame.min),
                apertrust_ui::overlay::to_screen(photo, frame.max),
            );
            let guide = self.shell.guide;
            apertrust_ui::guides::draw(&painter, frame, guide.kind, guide.flip);
        }
        adjust::paint(&overlay, marks, held, &words, area);
        adjust::name_marks(ui, area, photo, marks);
        // The arrows on the focused frame, each one gesture.
        let nudged = adjust::nudge(ui, photo, marks).map(|gesture| adjust::Step {
            gesture,
            first: true,
            done: true,
            framed: true,
        });
        if gave_up && let Some(PhotoModeRef::Tool { tool, .. }) = self.mirror.photo_modes.active() {
            let tool = tool.to_owned();
            self.send_edit(Command::CancelGesture { tool }, ui.ctx());
        }
        if left {
            self.photo_mode_off(cursors::Ended::Asked, ui.ctx());
        }
        let steps = (!left).then_some(gestures.into_iter().chain(nudged));
        self.send_steps(steps.into_iter().flatten());
        self.say_adjusted(ui, area.left_bottom());
    }

    /// The active colour picker over the photo area `area`, the whole photo's rectangle on
    /// the screen `photo`, `pixels` of the frame's scale, `fitted` its size in points at Fit
    /// (`docs/pickers.md`, On the photo):
    /// its marks, what the pointer and the keys send, the view moved by a drag past the
    /// area's edge, and the live region reading a pick out once it has rested.
    fn picker_on_photo(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        photo: egui::Rect,
        pixels: [u32; 2],
        fitted: egui::Vec2,
    ) {
        let mirror = &self.mirror.pickers;
        let (Some(picker), Some(region)) = (mirror.active(), mirror.region()) else {
            return;
        };
        let words = translator(ui.ctx());
        let declared = match picker {
            PhotoModeRef::Tool { tool, mode: picker } => (self.mirror.tools().iter())
                .find(|m| m.definition().tool.id == tool)
                .map(|m| (m.definition(), picker)),
            PhotoModeRef::ColourPicker => None,
        };
        let name = (declared.map(|(definition, picker)| pickers::name(&words, definition, picker)))
            .unwrap_or_default();
        // The Colour picker's label comes with its tool.
        let label = (declared
            .map(|(definition, picker)| pickers::label(&words, definition, picker)))
        .unwrap_or_default();
        let badge = declared.map_or(apertrust_ui::Icon::Pick, |(definition, picker)| {
            pickers::badge(definition, picker)
        });
        // The Colour picker's takes both kinds.
        let kind = (declared.and_then(|(definition, picker)| definition.picker(picker)))
            .map_or(PickerKind::PointArea, |declared| declared.kind);
        let on = pickers::OnPhoto {
            picker,
            kind,
            area,
            photo,
            fitted,
            pixels,
            region,
            switched: mirror.switched(region),
            colour: pickers::sampled(mirror.reading()),
            name: &name,
            label: &label,
            badge,
            // A held pans over the picker, which has the photo again on release.
            panning: matches!(
                self.shell.cursors.mode.press(Some(PhotoModeKind::Pick)),
                cursors::Press::Pan
            ),
        };
        let picked = pickers::on_photo(ui, &on);
        for command in picked.commands {
            self.send_picker(command, ui.ctx());
        }
        // Past the area's edge, the view follows the pointer each frame, as darktable's.
        // It stops at the photo's edge, and so do the frames it asks for.
        if let (Some(overshoot), Some(room)) = (picked.pan, self.shell.zoom.room) {
            let moved = -overshoot * ui.pixels_per_point();
            let panned = self.shell.zoom.zoomed.panned(moved, &room);
            if panned != self.shell.zoom.zoomed {
                self.shell.zoom.zoomed = panned;
                ui.ctx().request_repaint();
            }
        }
        // A key that moved the focused mark out of the part shown moves the view just
        // enough to show it again, as a focused control is scrolled into view.
        if let (Some(mark), Some(room)) = (picked.reveal, self.shell.zoom.room) {
            let revealed = self.shell.zoom.zoomed.revealing(mark, &room);
            if revealed != self.shell.zoom.zoomed {
                self.shell.zoom.zoomed = revealed;
                ui.ctx().request_repaint();
            }
        }
        let wait = self.picker_said.update(
            Instant::now(),
            self.mirror.pickers.reading(),
            &self.mirror.values,
            self.mirror.tools(),
            &words,
        );
        if let Some(wait) = wait {
            ui.ctx().request_repaint_after(wait);
        }
        pickers::live_region(ui, area.left_bottom(), self.picker_said.text());
    }

    /// The Viewer's right-click menus, hung from the pointer where `slot` was
    /// right-clicked ([`viewer_menu`]): the photo's on `photo`, the photo's rectangle while
    /// one is shown, unless a picker is on, and the surround's, View › Background's items,
    /// round it (`docs/gui.md`, The background, Context menus). Returns the action of the
    /// item chosen.
    fn background_menu(
        &self,
        ctx: &egui::Context,
        slot: &egui::Response,
        photo: Option<(egui::Rect, egui::Rect)>,
    ) -> Option<ActionId> {
        let picking = self.mirror.pickers.active().is_some();
        let state = self.state(ctx);
        let asked = self.mirror.photo.asked();
        viewer_menu(ctx, slot, photo, picking, self.shell.bound(), &state, asked)
    }

    /// Draws `frame` in the photo area `area` as the view `placement` shows it, the
    /// overview under it where it has one, with the guides over the whole photo's
    /// rectangle `whole`, all cut to the area (`docs/gui.md`, While the view renders);
    /// what clips marked as the Scopes' toggles ask while the photo is live and no tool's
    /// view is on, whose frame is not the edit's (decision 107).
    fn photo_at(
        &self,
        ui: &egui::Ui,
        slot: egui::Rect,
        area: egui::Rect,
        whole: egui::Rect,
        frame: &Frame,
        placement: &Placement,
    ) {
        // Cut to the area, and to the slot should a frame still be larger than it.
        let painter = ui.painter_at(area.intersect(slot));
        let colors = &apertrust_ui::theme(ui.ctx()).colors;
        // A view's frame shows what its tool acts on, not the edit: nothing marked on it,
        // the toggles kept for the edit once it ends.
        let edit = self.mirror.live() && tool_views::on(&self.mirror.values).is_none();
        let clipping = viewport::Clipping::of(self.shell.scopes, colors, edit);
        let overview = (frame.overview.as_ref()).map(|o| [o.width, o.height]);
        // Where a geometry drag's placement moves the frame, it is drawn there (decision 181).
        let (under, shown) = moved::layers(frame, placement)
            .unwrap_or_else(|| photo_layers(&frame.place, overview, placement));
        if let (Some(overview), Some(under)) = (&frame.overview, under) {
            let size = [overview.width, overview.height];
            viewport::paint(&painter, area, &overview.buffer, size, under, clipping);
        }
        let size = [frame.width, frame.height];
        viewport::paint(&painter, area, &frame.buffer, size, shown, clipping);
        // The frame before it fading out over it while a slow drag blends (decision 177).
        let now = ui.input(|input| input.time);
        self.blend.paint(&painter, area, placement, clipping, now);
        if self.level_grid() {
            // The level grid alone, level with the screen over the photo area (decision 182).
            apertrust_ui::level_grid::draw(&painter, area);
        } else if self.guides_drawn() == Some(GuidesAt::Photo) {
            // darktable's guides over the whole photo, in the overlay's line, but where an
            // Adjust photo mode draws them inside its frame.
            let guide = self.shell.guide;
            apertrust_ui::guides::draw(&painter, whole, guide.kind, guide.flip);
        }
    }
}

/// The photo's slot under the viewer bar this frame, and what the Viewer's parts share of
/// it: the `block` the photo and its caption take in it, the room the engine renders for,
/// `bounds` physical pixels at `ppp`, the photo's `room` for the zoom, and whether the
/// photo is `live`, and `open` and live.
#[derive(Clone, Copy)]
struct PhotoSlot {
    slot: egui::Rect,
    block: PhotoFrame,
    bounds: (u32, u32),
    ppp: f32,
    room: Option<zoom::Room>,
    live: bool,
    open: bool,
}

/// What [`App::viewer_photo`] leaves its overlays and the right-click menus.
struct Drawn {
    /// The photo's focus stop while it overflows its area, and that area.
    stop: Option<egui::Response>,
    stop_area: Option<egui::Rect>,
    /// The slot's own response, which the surround's right-click menu opens from.
    background: egui::Response,
    /// Where the photo and its caption were placed, and where the view places the photo.
    placed: Option<Placed>,
    placement: Option<Placement>,
    /// What the Viewer says of the photo over it: why it is not shown, or what failed.
    message: Option<String>,
    /// The photo area, the whole photo's rectangle, the frame's pixels and the photo's
    /// size at Fit, for the active picker, while the photo is live.
    picking: Option<(egui::Rect, egui::Rect, [u32; 2], egui::Vec2)>,
    /// The area that takes the Adjust photo mode's presses, while one that takes them is
    /// on and the photo is live ([`adjust::press_area`]).
    adjusting: Option<egui::Response>,
    /// The scroll a reading photo mode on took from the input, a gesture for each run of
    /// notches ([`reading::take_scroll`]).
    scrolled: Vec<PhotoGesture>,
}

/// What the Viewer draws of a frame at `place`, with an overview of `overview` pixels
/// where it has one, in the view `placement` shows: the overview under the whole area,
/// enlarged smoothly, then the frame, each where it falls in the view, so the last frame
/// and the overview stand in for the next while it renders (decision 99).
pub fn photo_layers(
    place: &FramePlace,
    overview: Option<[u32; 2]>,
    placement: &Placement,
) -> (Option<viewport::Shown>, viewport::Shown) {
    let under = overview.map(|size| viewport::overview_shown(size, placement));
    (under, viewport::frame_shown(place, placement))
}

/// The photo area's size, in physical pixels, where `placement` puts the photo in `bounds`:
/// on each axis the photo at the scale shown, or the room where the photo overflows it; at
/// Small half the fitted frame, an odd side rounded up.
pub fn area_size(placement: &Placement, bounds: (u32, u32)) -> egui::Vec2 {
    let enlarged = placement.shown / placement.render;
    let side = |axis: usize, bound: u32| {
        (placement.visible[axis + 2] * enlarged)
            .round()
            .min(f64::from(bound)) as f32
    };
    egui::vec2(side(0, bounds.0), side(1, bounds.1))
}

/// The whole photo's rectangle on the screen where `placement` shows it through the photo
/// area `area` at `ppp`, larger than the area where the photo overflows it: what marks and
/// guides are placed on. Its corner is the visible rectangle's rounded, as the frame is
/// drawn ([`viewport::frame_shown`]).
pub fn whole_photo(area: egui::Rect, placement: &Placement, ppp: f32) -> egui::Rect {
    let enlarged = placement.shown / placement.render;
    let points = |pixels: f64| (pixels * enlarged) as f32 / ppp;
    let corner = egui::vec2(
        points(viewport::corner(placement, 0)),
        points(viewport::corner(placement, 1)),
    );
    let size = egui::vec2(
        points(f64::from(placement.size[0])),
        points(f64::from(placement.size[1])),
    );
    egui::Rect::from_min_size(area.min - corner, size)
}

/// The pointer's moves of the photo over the photo area `area` (`docs/gui.md`, Panning):
/// a scroll up and down and, with Shift or a trackpad, sideways, egui turning Shift's wheel
/// into its horizontal scroll; and where `drags`, no picker taking the drag, a drag with
/// the primary button moves it with the pointer, the open hand over a photo that can move
/// and the closed one while dragging. Returns the zoom after them in `room`; at Fit nothing
/// moves.
pub fn pan_photo(
    ui: &mut egui::Ui,
    area: egui::Rect,
    zoomed: zoom::Zoomed,
    room: &zoom::Room,
    drags: bool,
) -> zoom::Zoomed {
    if !zoom::overflows(&room.place(&zoomed)) {
        return zoomed;
    }
    let mut moved = egui::Vec2::ZERO;
    // A touch screen's pinch moves the pointer with its first finger: the pinch zooms, and
    // the finger's drag moves nothing.
    if drags && ui.input(|i| i.multi_touch().is_none()) {
        // No focus stop: the photo's own is ([`photo_stop`]).
        let response = ui.interact(area, ui.scope_id().with("photo"), egui::Sense::DRAG);
        if response.dragged_by(egui::PointerButton::Primary) {
            moved += response.drag_delta();
            pointer::request(ui.ctx(), Pointer::Hand { closed: true });
        } else if response.contains_pointer()
            && !components::dragging_other(ui.ctx(), Some(response.id))
        {
            pointer::request(ui.ctx(), Pointer::Hand { closed: false });
        }
    }
    if ui.rect_contains_pointer(area) {
        moved += ui.input(|i| i.smooth_scroll_delta);
    }
    if moved == egui::Vec2::ZERO {
        return zoomed;
    }
    zoomed.panned(moved * ui.pixels_per_point(), room)
}

/// The pointer's zooms of the photo, shown in the photo area `area` of the slot `slot`
/// (`docs/gui.md`, Zooming), each keeping the photo's point under the pointer still:
/// Ctrl+scroll (Cmd+scroll on the Mac) anywhere in the slot, a mouse wheel's notch by
/// [`zoom::notch`] and a smooth scroll or a pinch through `gesture` at `now`, a touch
/// screen's pinch where its centre is in the slot, its fingers' move panning the photo
/// with them (decision 94); and middle-click on the photo,
/// darktable's cycle ([`zoom::middle_click`]), a colour picker on or not, since it takes
/// the primary button alone, and where `double_taps`, in Touch mode with the Select
/// cursor, a double-tap, the same cycle at the tap (decision 94). Otherwise a click or a
/// double-click zooms nothing, and while a popup is open the wheel is the popup's, the
/// slider popup's among them. Returns the zoom after them in `room`.
#[expect(
    clippy::too_many_arguments,
    reason = "the photo's place, its zoom and the gestures that zoom it, each its own"
)]
pub fn zoom_photo(
    ui: &mut egui::Ui,
    slot: egui::Rect,
    area: egui::Rect,
    zoomed: zoom::Zoomed,
    room: &zoom::Room,
    gesture: &mut zoom::Gesture,
    now: Instant,
    double_taps: bool,
) -> zoom::Zoomed {
    let (fit, _) = room.modes();
    let shown = room.place(&zoomed).shown as f32;
    let about = |at: egui::Pos2| (at - area.center()) * ui.pixels_per_point();
    // Where the finger lifts, which egui keeps as the pointer for the frame it is gone in.
    let cycled = ui.input(|i| {
        let middle = i.pointer.button_clicked(egui::PointerButton::Middle);
        let tapped = double_taps
            && i.pointer
                .button_double_clicked(egui::PointerButton::Primary);
        (middle || tapped)
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if let Some(at) = cycled.filter(|at| area.contains(*at))
        && ui.rect_contains_pointer(area)
    {
        gesture.end();
        return zoomed.about(zoom::middle_click(shown), about(at), room);
    }
    // A touch screen's pinch by its centre, which its first finger, the pointer, may leave.
    let pinch = ui.input(|i| i.multi_touch().map(|touch| touch.center_pos));
    let inside = pinch.map_or_else(|| ui.rect_contains_pointer(slot), |at| slot.contains(at));
    if popup::any_open(ui.ctx()) || !inside {
        return zoomed;
    }
    let wheel = PointerZoom::take(ui);
    let Some(at) = pinch.or_else(|| ui.input(|i| i.pointer.hover_pos())) else {
        return zoomed;
    };
    // Two fingers move a zoomed photo with them, whatever the cursor: first, so the zoom
    // about their centre keeps the point between them under them.
    let moved = ui.input(|i| i.multi_touch().map(|touch| touch.translation_delta));
    let zoomed = match moved {
        Some(moved) if moved != egui::Vec2::ZERO => {
            zoomed.panned(moved * ui.pixels_per_point(), room)
        }
        _ => zoomed,
    };
    let mut value = shown;
    for up in wheel.notches {
        value = zoom::notch(value, up, fit);
        gesture.end();
    }
    if wheel.factor != 1.0 {
        value = gesture.zoom(value, wheel.factor, fit, now);
    }
    if wheel.ended {
        gesture.end();
    }
    if (value - shown).abs() <= shown * 1e-6 {
        return zoomed;
    }
    zoomed.about(zoom::scale_at(value, fit), about(at), room)
}

/// What the pointer zooms the photo by in a frame: Ctrl+scroll's, Cmd+scroll's on the Mac,
/// and a pinch's (`docs/gui.md`, Zooming).
struct PointerZoom {
    /// A mouse wheel's notches in the order they came, true up: lines of the wheel, each one
    /// notch.
    notches: Vec<bool>,
    /// A smooth scroll's and a pinch's factor, as egui's `zoom_delta` folds them but
    /// unsmoothed, since it would fold the notches in too: a trackpad's scroll in points, a
    /// part of a line, as Windows' precision touchpad sends its pinch, and a pinch's own.
    factor: f32,
    /// Whether a trackpad's gesture ended.
    ended: bool,
}

impl PointerZoom {
    /// The frame's zoom, its events taken from the input so nothing behind the photo sees
    /// them.
    fn take(ui: &egui::Ui) -> PointerZoom {
        let (speed, line) = ui.ctx().options(|o| {
            let input = &o.input_options;
            (input.scroll_zoom_speed, input.line_scroll_speed)
        });
        let page = ui.ctx().content_rect().height();
        let mut zoom = PointerZoom {
            notches: Vec::new(),
            factor: 1.0,
            ended: false,
        };
        ui.ctx().input_mut(|i| {
            if let Some(touch) = i.multi_touch() {
                zoom.factor *= touch.zoom_delta;
            }
            i.events.retain(|event| match *event {
                egui::Event::Zoom(factor) => {
                    zoom.factor *= factor;
                    false
                }
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase,
                    modifiers,
                    ..
                } if modifiers.command => {
                    let along = delta.x + delta.y;
                    match unit {
                        egui::MouseWheelUnit::Line if along.fract() == 0.0 => {
                            let notches = std::iter::repeat_n(along > 0.0, along.abs() as usize);
                            zoom.notches.extend(notches);
                        }
                        egui::MouseWheelUnit::Line => zoom.factor *= (speed * along * line).exp(),
                        egui::MouseWheelUnit::Page => zoom.factor *= (speed * along * page).exp(),
                        egui::MouseWheelUnit::Point => zoom.factor *= (speed * along).exp(),
                    }
                    zoom.ended |= matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel);
                    false
                }
                _ => true,
            });
        });
        zoom
    }
}

/// Whether the view sent as the command `pending` names, at the time it holds, is still on
/// its way at `now` a second after it was sent, and how long until a second has passed
/// (`docs/gui.md`, While the view renders). `pending` is let go once the session tells a
/// view through it, its frame with it, or tells a placement that is already the view's in
/// `room`, which a batch that ends where it began, or a view the session clamps to the one
/// it shows, answers with no event: `told`, the last view fact, its `through` and its
/// placement.
pub fn view_rendering(
    pending: &mut Option<(u64, Instant, apertrust_engine::view::View)>,
    told: Option<(u64, Option<Placement>)>,
    room: Option<&zoom::Room>,
    now: Instant,
) -> (bool, Option<Duration>) {
    if let (Some((number, _, view)), Some((through, shown))) = (*pending, told) {
        let wanted =
            room.map(|room| apertrust_engine::view::place(room.extent, room.bounds, &view));
        let placed = shown
            .zip(wanted)
            .is_some_and(|(shown, wanted)| same_place(&shown, &wanted));
        if through >= number || placed {
            *pending = None;
        }
    }
    let Some((_, sent, _)) = *pending else {
        return (false, None);
    };
    let due = sent + mirror::RENDERING_AFTER;
    (now >= due, (now < due).then(|| due - now))
}

/// Where the photo goes in `block`, for a room of `bounds` physical pixels at `ppp` (the
/// photo frame's layout, which its caption follows): where its `extent` is known, from its
/// values or [`photo_room`], the photo area at `zoomed` ([`area_size`]): at Fit the size
/// the engine renders the edit at, so a frame rendered for it is shown pixel for pixel and
/// one rendered for another size, as while the window resizes, scaled to the size its
/// successor will have; at Small half of it, centred as at Fit; zoomed past Fit
/// the photo at its scale, or the room where it overflows it. Else an opening photo's
/// `picture` in its own shape, scaled to fit `bounds` as the live frame will be (decision
/// 77). `None` with neither.
pub fn place_photo(
    block: &PhotoFrame,
    bounds: (u32, u32),
    ppp: f32,
    zoomed: &zoom::Zoomed,
    extent: Option<[u32; 2]>,
    picture: Option<&Picture>,
) -> Option<Placed> {
    let size = match (extent, picture) {
        _ if bounds.0 == 0 || bounds.1 == 0 => egui::Vec2::ZERO,
        (Some(extent), _) => area_size(&zoom::Room { extent, bounds }.place(zoomed), bounds),
        (None, Some(picture)) => {
            let (width, height) = fit_scaled((picture.image.width, picture.image.height), bounds);
            egui::vec2(width as f32, height as f32)
        }
        (None, None) => return None,
    };
    Some(block.place(size / ppp, ppp))
}

/// The room the photo shown is placed in: its own, `room`, once its values have come.
/// Before them, at a zoom `zoomed` carried past Fit (`docs/gui.md`, The Viewer's states),
/// an opening photo's `picture`'s shape at the size of the photo `before`, whose longer
/// side it takes, as a burst's photos share it, so the picture shows at the carried scale
/// and centre from the click on; it steps by up to a pixel of the picture as the values
/// come. None at Fit, where the picture is fitted in its own shape ([`place_photo`]), and
/// with no photo before.
pub fn photo_room(
    room: Option<zoom::Room>,
    picture: Option<&Picture>,
    before: Option<[u32; 2]>,
    zoomed: &zoom::Zoomed,
    bounds: (u32, u32),
) -> Option<zoom::Room> {
    if room.is_some() {
        return room;
    }
    let (picture, before) = (picture?, before?);
    if zoomed.scale == zoom::Scale::Fit {
        return None;
    }
    let (width, height) = (picture.image.width.max(1), picture.image.height.max(1));
    let long = before[0].max(before[1]);
    let side = |short: u32, of: u32| {
        let side = f64::from(long) * f64::from(short) / f64::from(of);
        (side.round() as u32).max(1)
    };
    let extent = if width >= height {
        [long, side(height, width)]
    } else {
        [side(width, height), long]
    };
    Some(zoom::Room { extent, bounds })
}

/// The whole photo's rectangle where `placement` shows it through the place `placed` takes
/// at `ppp`, where it overflows the photo area ([`whole_photo`]): what an opening photo's
/// picture covers, cut to the area, as the live frame will be. None where the photo shows
/// whole, or its placement is not known.
pub fn zoomed_whole(
    placed: &Placed,
    placement: Option<&Placement>,
    ppp: f32,
) -> Option<egui::Rect> {
    placement
        .filter(|placement| zoom::overflows(placement))
        .map(|placement| whole_photo(placed.photo, placement, ppp))
}

/// The largest size with `size`'s shape that fits `bounds`, larger than `size` too, each
/// side rounded and at least a pixel, as the engine fits the viewport (`pipeline::fit`) but
/// for its cap: an opening photo's picture takes the place its live frame will.
fn fit_scaled((width, height): (u32, u32), (room_width, room_height): (u32, u32)) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (0, 0);
    }
    let scale =
        (f64::from(room_width) / f64::from(width)).min(f64::from(room_height) / f64::from(height));
    let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// Whether `size` has `place`'s shape but for each side's rounding to whole pixels, as a
/// picture smaller or larger than the photo has the shape of the place fitted to the photo:
/// sides within half a pixel of the four make one ratio, the cross terms' extra half pixel
/// included.
fn same_shape((width, height): (u32, u32), (place_width, place_height): (u32, u32)) -> bool {
    let [width, height, place_width, place_height] =
        [width, height, place_width, place_height].map(u64::from);
    let apart = (width * place_height).abs_diff(height * place_width);
    2 * apart <= width + height + place_width + place_height + 1
}

/// Where a picture of `image`'s size is drawn in the place the photo takes, `placed`, at
/// `ppp`: in the whole photo's rectangle, `zoomed`, where the zoom overflows the area, else
/// in the area; the whole of it where it has the picture's shape, letterboxed in it where
/// not, never stretched.
pub fn picture_rect(
    placed: &Placed,
    zoomed: Option<egui::Rect>,
    image: (u32, u32),
    ppp: f32,
) -> egui::Rect {
    let place = zoomed.unwrap_or(placed.photo);
    let room = place.size() * ppp;
    let room = (room.x.round() as u32, room.y.round() as u32);
    if same_shape(image, room) {
        return place;
    }
    let (width, height) = fit_scaled(image, room);
    let size = egui::vec2(width as f32, height as f32) / ppp;
    let corner = egui::Rect::from_center_size(place.center(), size).min;
    egui::Rect::from_min_size(egui::emath::GuiRounding::round_to_pixels(corner, ppp), size)
}

/// Draws an opening photo's `picture` of `generation` unmarked, scaled to the place the
/// photo takes, `placed`: from the photo's extent on, the place its live frame covers, so
/// the live frame swaps in with nothing moving (decision 77): where the zoom overflows the
/// photo area, the whole photo's rectangle `zoomed`, cut to the area, else the area; all
/// of it where it has the picture's shape, letterboxed in it where not ([`picture_rect`]).
/// Its texture, made once for each picture and kept in `kept`, filters linearly. Returns
/// where it was drawn, before the cut.
pub fn paint_picture(
    painter: &egui::Painter,
    placed: &Placed,
    zoomed: Option<egui::Rect>,
    picture: &Picture,
    generation: u64,
    kept: &mut KeptPicture,
) -> egui::Rect {
    let image = (picture.image.width, picture.image.height);
    let rect = picture_rect(placed, zoomed, image, painter.pixels_per_point());
    let texture = picture_texture(painter.ctx(), kept, picture, generation);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let cut = painter.with_clip_rect(painter.clip_rect().intersect(placed.photo));
    cut.image(texture.id(), rect, uv, egui::Color32::WHITE);
    rect
}

/// Whether the photo area of `placed` at `ppp` shows any of an opening photo's `picture`,
/// drawn where [`paint_picture`] draws it at `placement`: none where it is letterboxed off
/// the area at a zoom carried past it.
pub fn picture_shows(
    placed: &Placed,
    placement: Option<&Placement>,
    picture: &Picture,
    ppp: f32,
) -> bool {
    let whole = zoomed_whole(placed, placement, ppp);
    let image = (picture.image.width, picture.image.height);
    let drawn = picture_rect(placed, whole, image, ppp);
    drawn.intersect(placed.photo).is_positive()
}

/// The texture of the mirror's picture of a photo opening, kept with the picture's
/// generation and the display transform's it was made at (decisions 77 and 26).
pub type KeptPicture = Option<(u64, u64, egui::TextureHandle)>;

/// The texture of the mirror's picture of a photo opening, `picture` of `generation`, made
/// once for each, and again once the display's transform changes, and kept in `kept`
/// (decision 77).
fn picture_texture(
    ctx: &egui::Context,
    kept: &mut KeptPicture,
    picture: &Picture,
    generation: u64,
) -> egui::TextureHandle {
    let display = apertrust_ui::display_generation(ctx);
    if let Some((made, made_for, texture)) = kept
        && (*made, *made_for) == (generation, display)
    {
        return texture.clone();
    }
    let image = &picture.image;
    let size = [image.width as usize, image.height as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.pixels);
    let texture = ctx.load_texture("opening picture", pixels, egui::TextureOptions::LINEAR);
    *kept = Some((generation, display, texture.clone()));
    texture
}

/// The point `at` in the coordinates of the photo drawn at `photo`, as pickers take them: 0
/// to 1 across it, (0, 0) its top left (`apertrust_tools::pick::Region`).
pub fn photo_point(photo: egui::Rect, at: egui::Pos2) -> [f32; 2] {
    let point = (at - photo.min) / photo.size();
    [point.x, point.y]
}

/// Opens the context menu at the pointer when `slot` is right-clicked, or Control-clicked
/// on the Mac, built from `bound`'s actions and keys and `state` for the photo `asked`
/// for ([`context_popup`]), and returns the action of the item chosen in it: the photo's on
/// `photo`'s photo area while one is shown, the point in the coordinates of the whole
/// photo's rectangle beside it as pickers take them, unless `picking`, a picker on, takes
/// the right-click there (decision 91); the surround's outside it. Asked for otherwise, by AccessKit's
/// ShowContextMenu, the photo's opens at its centre with no point, or the surround's at the
/// slot's with no photo.
pub fn viewer_menu(
    ctx: &egui::Context,
    slot: &egui::Response,
    photo: Option<(egui::Rect, egui::Rect)>,
    picking: bool,
    bound: Bound<'_>,
    state: &State,
    asked: Option<&Path>,
) -> Option<ActionId> {
    let id = slot.id.with("menu");
    let keys = components::menu_asked(ctx, slot);
    let clicked = components::context_click(ctx, slot);
    let at = slot.interact_pointer_pos().filter(|_| clicked);
    let centre = photo.map_or(slot.rect.center(), |(area, _)| area.center());
    let at = at.or_else(|| keys.then_some(centre));
    let opened = at.and_then(|at| {
        let (place, target) = match photo.filter(|(area, _)| area.contains(at)) {
            Some(_) if picking => return None,
            Some((_, photo)) => {
                let target = menus::Target::Photo {
                    point: (!keys).then(|| photo_point(photo, at)),
                };
                (menus::Place::Open(apertrust_tools::Place::Photo), target)
            }
            None => (menus::Place::Surround, menus::Target::App),
        };
        let anchor = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        Some(Opened {
            place,
            target,
            anchor,
            opener: None,
        })
    });
    context_popup(ctx, id, opened, bound, state, asked)
}

/// The zoomed photo's name and value to screen readers, the photo `file` shown at the scale
/// `scale` where `placement` places it: "Photo, IMG_2041.ARW", and "100%, 31 to 58%
/// across, 20 to 45% down", the part shown in whole percentages in the language's numbers.
pub fn photo_view_words(
    words: &Translator,
    file: &str,
    scale: &str,
    placement: &Placement,
) -> (String, String) {
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("name", file);
    let name = words.text_with("photo-view", Some(&args));
    let percent = |share: f32| words.format_number(f64::from((share * 100.0).round()), 0, false);
    let [across, down] = zoom::visible(placement);
    let mut args = apertrust_ui::i18n::Args::new();
    args.set("scale", scale);
    args.set("left", percent(across.min));
    args.set("right", percent(across.max));
    args.set("top", percent(down.min));
    args.set("bottom", percent(down.max));
    (name, words.text_with("photo-view-value", Some(&args)))
}

/// The zoom's polite live region at `at`, taking no room (`docs/gui.md`, The zoom by
/// keyboard and to screen readers): screen readers hear `said`, the new scale, as it
/// changes.
pub fn zoom_live_region(ui: &egui::Ui, at: egui::Pos2, said: &str) {
    components::announce(ui, ui.scope_id().with("zoom said"), at, said);
}

/// How strongly the position marks show this frame (`docs/gui.md`, Where the view is), the
/// zoom `zoom` taken into `marks`: from a zoom or a move, while the photo `overflows` the
/// room, until a second after the last, a repaint asked for then; fading in and out over
/// the theme's `motion.open_ms`, or at once where `still`, the system asking for reduced
/// motion.
pub fn marks_opacity(
    ctx: &egui::Context,
    marks: &mut zoom::Marks,
    zoom: zoom::Zoomed,
    overflows: bool,
    still: bool,
) -> f32 {
    let now = ctx.input(|i| i.time);
    let left = marks.update(zoom, now);
    if let Some(left) = left {
        ctx.request_repaint_after(Duration::from_secs_f64(left));
    }
    let fade = if still {
        0.0
    } else {
        theme(ctx).motion.open_ms / 1000.0
    };
    let id = egui::Id::unique("view marks");
    ctx.animate_bool_with_time(id, overflows && left.is_some(), fade)
}

/// What the Viewer says over the photo, `said`, each apart: on a raised plate at its
/// centre, and to screen readers as a polite status, which they hear as it changes, as a
/// failed save's words or another program's change to the history.
pub fn viewer_words(ui: &mut egui::Ui, slot: egui::Rect, said: &[&str]) {
    if said.is_empty() {
        return;
    }
    let t = theme(ui.ctx());
    let words = said.join("\n\n");
    let painter = ui.painter_at(slot);
    let galley = painter.layout(
        words.clone(),
        egui::FontId::proportional(t.text.body),
        t.colors.text,
        (slot.width() - 2.0 * t.spacing.xl).max(t.spacing.xl),
    );
    let text = egui::Rect::from_center_size(slot.center(), galley.size());
    painter.rect_filled(text.expand(t.spacing.m), t.shape.radius, t.colors.raised);
    painter.galley(text.min, galley, t.colors.text);
    let status = ui.interact(
        text,
        ui.scope_id().with("viewer words"),
        egui::Sense::hover(),
    );
    status.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, &words));
    (ui.ctx()).accesskit_node_builder(status.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}
