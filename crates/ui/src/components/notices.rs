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

//! The notices over the photo (`docs/gui.md`, Notices and states; decision 118):
//! [`NoticeLanes`] draws the plates its caller words, over the photo area, and reports what
//! the person did with them. It keeps no queue: which plates there are, in what order, how
//! many and for how long is the caller's.
//!
//! The bottom lane is built: its plates one above another, centred on the photo area, the
//! last of them `notice_inset` above its bottom edge. The top lane, the echoes', is not: it
//! comes as a `top` builder beside [`NoticeLanes::bottom`] (step 118.3).
//!
//! A plate fades in over `notice_in_ms` as it first comes and out over `notice_out_ms` once
//! it is no longer given, where it stood and under the plates that stay, no longer a widget
//! nor in the accessibility tree; with reduced motion, or a theme with no motion, both are
//! cuts. Two live regions, polite for results and assertive for problems, say the words of
//! the plates as they come, so the caller shows the lanes every frame, empty ones too.

use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

use egui::accesskit::Live;
use egui::emath::GuiRounding as _;
use egui::{
    Align, Align2, Color32, FontId, Galley, Id, Layout, Painter, Rect, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::plate::{Plate, Touch, paint_plate};
use super::{Button, IconButton, live_status, truncated};
use crate::i18n::Args;
use crate::{Icon, Theme, Tip as _, theme, translator};

/// What a plate's notice is: a problem has the warning sign and is said assertively, a
/// result politely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoticeKind {
    Result,
    Problem,
}

/// One notice's plate, worded by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticePlate<'a, I> {
    /// The caller's name for the notice, which [`NoticeOutput`] gives back. A plate given
    /// under the same id as the frame before is the same plate, whatever its words.
    pub id: I,
    pub kind: NoticeKind,
    /// Its words, translated: on one line, cut at their end where they do not fit, whole in
    /// its tooltip and as its name for screen readers.
    pub words: &'a str,
    /// Its action's words, translated: a text button after the words.
    pub action_words: Option<&'a str>,
    /// Whether it has a ✕.
    pub closable: bool,
    /// The count of notices waiting behind the lane. The upper plate, the bottom lane's
    /// first, draws it where it is over 0 as "+N more", whole after its words, and adds it
    /// to its name; the other plates' is not looked at. No live region says it.
    pub more: usize,
}

/// What the person did with the plate of the notice it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeOutput<I> {
    /// Its ✕ was pressed.
    Close(I),
    /// Its action was pressed.
    Action(I),
    /// The pointer is over it, or a key's focus is on its action or its ✕: said every frame
    /// it is so, so that its time can stand still.
    Hovered(I),
}

/// The lanes of notices over the photo area.
#[derive(Debug)]
pub struct NoticeLanes<'a, I> {
    area: Rect,
    bottom: &'a [NoticePlate<'a, I>],
    still: bool,
}

impl<'a, I> NoticeLanes<'a, I>
where
    I: Copy + Eq + Hash + Debug + Send + Sync + 'static,
{
    /// Lanes over the photo area `area`, with no plates.
    pub fn new(area: Rect) -> Self {
        NoticeLanes {
            area,
            bottom: &[],
            still: false,
        }
    }

    /// The bottom lane's plates, from the top down: the last is the nearest the photo area's
    /// bottom edge.
    pub fn bottom(mut self, plates: &'a [NoticePlate<'a, I>]) -> Self {
        self.bottom = plates;
        self
    }

    /// Whether the system asks for reduced motion: plates then come and go in a cut.
    pub fn still(mut self, still: bool) -> Self {
        self.still = still;
        self
    }

    /// Draws the lanes over what `ui` has drawn, so call it after the photo, and gives what
    /// the person did. The plates take the pointer from what lies under them.
    pub fn show(self, ui: &mut Ui) -> Vec<NoticeOutput<I>> {
        let t = theme(ui.ctx());
        let base = ui.scope_id().with("notice lanes");
        let now = ui.input(|i| i.time);
        let fade = Fade::of(&t, self.still);
        let mut lane: Lane<I> = ui.data(|d| d.get_temp(base)).unwrap_or_default();
        lane.follow(self.bottom, now, fade);

        let foot = self.area.center_bottom();
        // Never wider than the photo area less a spacing step, 16 points, each side.
        let widest = t
            .sizes
            .notice_width
            .min(self.area.width() - 2.0 * t.spacing.xl);

        // Those going, under those that stay.
        for leaving in &lane.leaving {
            let look = &leaving.plate.look;
            let laid = Laid::out(ui, &t, look, widest);
            let rect = leaving.plate.at.translate(foot.to_vec2());
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(leaving.opacity(now, fade));
            laid.paint_plate(&painter, &t, look, rect);
            laid.paint_controls_at_rest(&painter, &t, rect);
        }

        // From the foot up, then drawn from the top down, so Tab runs down the lane.
        let mut bottom = foot.y - t.sizes.notice_inset;
        let mut places: Vec<(Laid, Rect)> = lane
            .shown
            .iter()
            .rev()
            .map(|shown| {
                let laid = Laid::out(ui, &t, &shown.look, widest);
                let rect = Align2::CENTER_BOTTOM
                    .anchor_size(pos2(foot.x, bottom), laid.size)
                    .round_to_pixels(ui.pixels_per_point());
                bottom = rect.top() - t.spacing.s;
                (laid, rect)
            })
            .collect();
        places.reverse();

        let mut outputs = Vec::new();
        for (shown, (laid, rect)) in lane.shown.iter_mut().zip(places) {
            shown.at = rect.translate(-foot.to_vec2());
            let opacity = fade.in_opacity(shown.since, now);
            show_plate(ui, &t, base, shown, &laid, rect, opacity, &mut outputs);
        }

        // A live region hears the words alone, never the count of those waiting: a count
        // that changes is no notice to say again.
        for (said, kind, live) in [
            (&mut lane.results, NoticeKind::Result, Live::Polite),
            (&mut lane.problems, NoticeKind::Problem, Live::Assertive),
        ] {
            let plates = self.bottom.iter().filter(|plate| plate.kind == kind);
            let words = said.hear(plates.map(|plate| (plate.id, plate.words.to_owned())));
            live_status(ui, base.with(("said", kind)), foot, &words, live);
        }

        if lane.fading(now, fade) {
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(base, lane));
        outputs
    }
}

/// A plate that stays: its group, named by its words, its tooltip and its controls.
#[expect(
    clippy::too_many_arguments,
    reason = "one plate's place and what it reports into"
)]
fn show_plate<I: Copy + Hash + Debug>(
    ui: &mut Ui,
    t: &Theme,
    base: Id,
    shown: &Shown<I>,
    laid: &Laid,
    rect: Rect,
    opacity: f32,
    outputs: &mut Vec<NoticeOutput<I>>,
) {
    let look = &shown.look;
    let id = base.with(("plate", shown.id));
    // It takes presses and drags, so none reaches the photo under it, but never the focus.
    let plate = ui.interact(rect, id, Sense::CLICK | Sense::DRAG);
    plate.widget_info(|| {
        let name = match &laid.more {
            Some(more) => format!("{} {}", look.words, more.job.text),
            None => look.words.clone(),
        };
        WidgetInfo::labeled(Role::Group, true, name)
    });

    // A scope of the plate's own id, so its controls keep theirs, and the focus, as plates
    // above it come and go.
    let mut controls = ui.new_child(
        UiBuilder::new()
            .scope_id(id.with("controls"))
            .max_rect(laid.controls(t, rect))
            .layout(Layout::left_to_right(Align::Center))
            .accessibility_parent(id),
    );
    controls.multiply_opacity(opacity);
    laid.paint_plate(controls.painter(), t, look, rect);
    controls.spacing_mut().item_spacing.x = t.spacing.m;
    // Whether one of its controls has the focus, and whether the pointer is over one.
    let (mut focused, mut on_control) = (false, false);
    if let Some(words) = &look.action {
        // Its tooltip is the plate's, so that cut words are read over it too.
        let button = Button::new(words)
            .height(laid.control)
            .show(&mut controls)
            .tip(look.words.as_str());
        focused |= button.has_focus();
        on_control |= button.contains_pointer();
        if button.clicked() {
            outputs.push(NoticeOutput::Action(shown.id));
        }
    }
    if look.closable {
        let close = translator(controls.ctx()).text("window-close");
        let button = IconButton::new(Icon::Close, &close)
            .size(laid.control)
            .show(&mut controls);
        focused |= button.has_focus();
        on_control |= button.contains_pointer();
        if button.clicked() {
            outputs.push(NoticeOutput::Close(shown.id));
        }
    }
    // Over a control, the control's tooltip is the one to show: the ✕'s own name, and the
    // action's the words, given above.
    if !on_control {
        let _ = plate.tip(look.words.as_str());
    }
    if focused || ui.rect_contains_pointer(rect) {
        outputs.push(NoticeOutput::Hovered(shown.id));
    }
}

/// What a plate draws, kept while it is shown, so that it can be drawn as it fades out.
#[derive(Clone, Debug)]
struct Look {
    kind: NoticeKind,
    words: String,
    action: Option<String>,
    closable: bool,
    /// The count it draws: the upper plate's alone, else 0.
    more: usize,
}

/// A plate's parts measured: its size, and where each stands from its start.
struct Laid {
    size: Vec2,
    /// Its words, cut to the room the rest leaves them.
    words: Arc<Galley>,
    words_at: f32,
    /// "+N more", where notices wait.
    more: Option<Arc<Galley>>,
    /// The action's button, where it has one.
    action: Option<(Arc<Galley>, f32)>,
    /// The side of the ✕ and the height of the action.
    control: f32,
    closable: bool,
    /// The room after the last part.
    end: f32,
}

impl Laid {
    fn out(ui: &Ui, t: &Theme, look: &Look, widest: f32) -> Laid {
        let body = FontId::proportional(t.text.body);
        let control = t.sizes.target_of(t.sizes.control);
        let action = look.action.as_ref().map(|words| {
            let galley =
                ui.painter()
                    .layout_no_wrap(words.clone(), body.clone(), Color32::PLACEHOLDER);
            let width = Button::new(words).natural_width(ui);
            (galley, width)
        });
        let sign = match look.kind {
            NoticeKind::Problem => t.sizes.icon + t.spacing.m,
            NoticeKind::Result => 0.0,
        };
        let words_at = t.spacing.l + sign;
        let more = (look.more > 0).then(|| {
            let mut args = Args::new();
            args.set("count", look.more);
            let words = translator(ui.ctx()).text_with("notice-more", Some(&args));
            ui.painter()
                .layout_no_wrap(words, body.clone(), t.colors.text)
        });
        // A button or the ✕ at the end has room of its own inside.
        let end = if action.is_some() || look.closable {
            t.spacing.xs
        } else {
            t.spacing.l
        };
        // Room for the count and the controls comes first, so only the words are cut.
        let mut after = end;
        if let Some(more) = &more {
            after += t.spacing.m + more.size().x;
        }
        if let Some((_, width)) = &action {
            after += t.spacing.m + width;
        }
        if look.closable {
            after += t.spacing.m + control;
        }
        let room = (widest - words_at - after).max(0.0);
        // One line, whatever the words hold.
        let line = look.words.replace(['\r', '\n'], " ");
        let words = ui
            .painter()
            .layout_job(truncated(&line, body, room, t.colors.text));
        let height = (words.size().y + 2.0 * t.spacing.m)
            .max(control + 2.0 * t.spacing.xs)
            .ceil();
        Laid {
            size: vec2(words_at + words.size().x + after, height),
            words,
            words_at,
            more,
            action,
            control,
            closable: look.closable,
            end,
        }
    }

    /// Where the action and the ✕ go in the plate at `rect`.
    fn controls(&self, t: &Theme, rect: Rect) -> Rect {
        let more = self
            .more
            .as_ref()
            .map_or(0.0, |more| t.spacing.m + more.size().x);
        let from = rect.left() + self.words_at + self.words.size().x + more + t.spacing.m;
        let to = rect.right() - self.end;
        Rect::from_x_y_ranges(from.min(to)..=to, rect.y_range())
    }

    /// The plate itself, its sign, its words and the count of those waiting.
    fn paint_plate(&self, painter: &Painter, t: &Theme, look: &Look, rect: Rect) {
        let radius = t.shape.popup_radius;
        let shadow = egui::Shadow {
            offset: t.elevation.shadow_offset,
            blur: t.elevation.shadow_blur,
            spread: t.elevation.shadow_spread,
            color: t.colors.menu_shadow,
        };
        painter.add(shadow.as_shape(rect, radius));
        painter.rect(
            rect,
            radius,
            t.colors.raised,
            Stroke::new(t.shape.popup_hairline, t.colors.menu_edge),
            StrokeKind::Inside,
        );
        if look.kind == NoticeKind::Problem {
            let sign = Rect::from_center_size(
                pos2(
                    rect.left() + t.spacing.l + t.sizes.icon / 2.0,
                    rect.center().y,
                ),
                Vec2::splat(t.sizes.icon),
            );
            Icon::Warning.paint(painter, sign, t.colors.warning);
        }
        let at = pos2(
            rect.left() + self.words_at,
            rect.center().y - self.words.size().y / 2.0,
        );
        painter.galley(at, self.words.clone(), t.colors.text);
        if let Some(more) = &self.more {
            let after = at + vec2(self.words.size().x + t.spacing.m, 0.0);
            painter.galley(after, more.clone(), t.colors.text);
        }
    }

    /// The action and the ✕ as they look at rest, painted alone: a plate fading out has no
    /// widgets.
    fn paint_controls_at_rest(&self, painter: &Painter, t: &Theme, rect: Rect) {
        let mut x = self.controls(t, rect).left();
        if let Some((words, width)) = &self.action {
            let button = Rect::from_min_size(
                pos2(x, rect.center().y - self.control / 2.0),
                vec2(*width, self.control),
            );
            let rest = Touch {
                enabled: true,
                hovered: false,
                pressed: false,
                focused: false,
            };
            paint_plate(painter, button, Plate::Default, rest, t);
            painter.galley(
                button.center() - words.size() / 2.0,
                words.clone(),
                t.colors.text,
            );
            x += width + t.spacing.m;
        }
        if self.closable {
            let icon = Rect::from_center_size(
                pos2(x + self.control / 2.0, rect.center().y),
                Vec2::splat(Icon::Close.size()),
            );
            Icon::Close.paint(painter, icon, t.colors.text_secondary);
        }
    }
}

/// The two fades' lengths in seconds, 0 for a cut.
#[derive(Clone, Copy)]
struct Fade {
    enter: f64,
    leave: f64,
}

impl Fade {
    fn of(t: &Theme, still: bool) -> Fade {
        let cut = still || t.motion.open_ms <= 0.0;
        let seconds = |ms: f32| if cut { 0.0 } else { f64::from(ms) / 1000.0 };
        Fade {
            enter: seconds(t.motion.notice_in_ms),
            leave: seconds(t.motion.notice_out_ms),
        }
    }

    /// How opaque a plate that came at `since` is at `now`.
    fn in_opacity(self, since: f64, now: f64) -> f32 {
        if self.enter <= 0.0 {
            1.0
        } else {
            ((now - since) / self.enter).clamp(0.0, 1.0) as f32
        }
    }
}

/// A plate as it was last drawn.
#[derive(Clone, Debug)]
struct Shown<I> {
    id: I,
    look: Look,
    /// When it began to fade in.
    since: f64,
    /// Where it stood, from the photo area's bottom centre.
    at: Rect,
}

/// A plate no longer given, fading out.
#[derive(Clone, Debug)]
struct Leaving<I> {
    plate: Shown<I>,
    /// How opaque it was as it went, and when.
    from: f32,
    gone: f64,
}

impl<I> Leaving<I> {
    fn opacity(&self, now: f64, fade: Fade) -> f32 {
        if fade.leave <= 0.0 {
            0.0
        } else {
            self.from * (1.0 - (now - self.gone) / fade.leave).clamp(0.0, 1.0) as f32
        }
    }
}

/// What a live region holds: the words of the plates that came last, while they are all
/// still there.
#[derive(Clone, Debug)]
struct Said<I> {
    /// The plates of its kind the frame before.
    heard: Vec<(I, String)>,
    /// Those whose words it holds.
    of: Vec<(I, String)>,
}

impl<I: Clone + PartialEq> Said<I> {
    /// Its words now that `plates` are its kind's: those new or reworded, else what it held,
    /// empty once any of those is gone, which nothing says.
    fn hear(&mut self, plates: impl Iterator<Item = (I, String)>) -> String {
        let plates: Vec<_> = plates.collect();
        let new: Vec<_> = plates
            .iter()
            .filter(|plate| !self.heard.contains(plate))
            .cloned()
            .collect();
        if !new.is_empty() {
            self.of = new;
        } else if !self.of.iter().all(|plate| plates.contains(plate)) {
            self.of.clear();
        }
        self.heard = plates;
        let words: Vec<&str> = self.of.iter().map(|(_, words)| words.as_str()).collect();
        words.join("\n")
    }
}

impl<I> Default for Said<I> {
    fn default() -> Self {
        Said {
            heard: Vec::new(),
            of: Vec::new(),
        }
    }
}

/// The bottom lane as it was last drawn, kept in egui's memory.
#[derive(Clone, Debug)]
struct Lane<I> {
    shown: Vec<Shown<I>>,
    leaving: Vec<Leaving<I>>,
    results: Said<I>,
    problems: Said<I>,
}

impl<I> Default for Lane<I> {
    fn default() -> Self {
        Lane {
            shown: Vec::new(),
            leaving: Vec::new(),
            results: Said::default(),
            problems: Said::default(),
        }
    }
}

impl<I: Copy + Eq> Lane<I> {
    /// Takes `plates` as the ones shown at `now`: each keeps its fade, a new one starts one,
    /// one back while fading out goes on from where it was, and those no longer given start
    /// to fade out.
    fn follow(&mut self, plates: &[NoticePlate<'_, I>], now: f64, fade: Fade) {
        let mut shown = Vec::with_capacity(plates.len());
        for (i, plate) in plates.iter().enumerate() {
            let look = Look {
                kind: plate.kind,
                words: plate.words.to_owned(),
                action: plate.action_words.map(str::to_owned),
                closable: plate.closable,
                more: if i == 0 { plate.more } else { 0 },
            };
            let before = self.shown.iter().position(|s| s.id == plate.id);
            shown.push(match before {
                Some(i) => Shown {
                    look,
                    ..self.shown.remove(i)
                },
                None => {
                    let back = self.leaving.iter().position(|l| l.plate.id == plate.id);
                    let opacity = back.map_or(0.0, |i| self.leaving.remove(i).opacity(now, fade));
                    Shown {
                        id: plate.id,
                        look,
                        since: now - f64::from(opacity) * fade.enter,
                        at: Rect::ZERO,
                    }
                }
            });
        }
        for gone in std::mem::replace(&mut self.shown, shown) {
            let from = fade.in_opacity(gone.since, now);
            self.leaving.push(Leaving {
                plate: gone,
                from,
                gone: now,
            });
        }
        self.leaving.retain(|l| l.opacity(now, fade) > 0.0);
    }

    /// Whether any plate is still fading at `now`.
    fn fading(&self, now: f64, fade: Fade) -> bool {
        !self.leaving.is_empty()
            || self
                .shown
                .iter()
                .any(|s| fade.in_opacity(s.since, now) < 1.0)
    }
}
